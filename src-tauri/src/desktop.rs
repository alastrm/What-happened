use crate::{
    db::{self, ApiResult},
    domain::*,
    event_log::{Failure, Subscription},
    wait::Wake,
};
use chrono::{DateTime, Utc};
use rusqlite::Connection;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};

#[path = "webview.rs"]
mod webview;

struct Recorder {
    path: PathBuf,
    status: Mutex<Status>,
    stop: AtomicBool,
    wake: Wake,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Recorder {
    fn start(app: Option<AppHandle>, path: PathBuf) -> windows::core::Result<Arc<Self>> {
        let sources = ["System", "Application"].map(|source_key| Health {
            source_key,
            state: "starting",
            last_success_at: None,
            last_error_code: None,
        });
        let recorder = Arc::new(Self {
            path,
            status: Mutex::new(Status {
                state: "starting",
                mode: "live",
                sources: sources.to_vec(),
                started_at: iso(now()),
                storage_error: false,
            }),
            stop: AtomicBool::new(false),
            wake: Wake::new()?,
            worker: Mutex::new(None),
        });
        let r = recorder.clone();
        let handle = thread::spawn(move || {
            while !r.stop.load(Ordering::Acquire) {
                match db::open(&r.path) {
                    Ok(mut db) => {
                        r.collect(app.as_ref(), &mut db);
                        break;
                    }
                    Err(_) => {
                        let mut status = r.status.lock().unwrap();
                        status.storage_error = true;
                        status.update();
                        drop(status);
                        thread::park_timeout(Duration::from_secs(5));
                    }
                }
            }
        });
        *recorder.worker.lock().unwrap() = Some(handle);
        Ok(recorder)
    }
    fn collect(&self, app: Option<&AppHandle>, db: &mut Connection) {
        let mut channels = [Channel::new("System"), Channel::new("Application")];
        let mut cleanup = Instant::now();
        let mut dirty = false;
        let mut notify = Instant::now();
        let mut storage_error = false;
        let mut previous = None;
        while !self.stop.load(Ordering::Acquire) {
            let mut busy = false;
            if Instant::now() >= cleanup {
                match db::prune(db, now(), 100000) {
                    Ok(count) => {
                        storage_error = false;
                        dirty |= count > 0;
                        cleanup =
                            Instant::now() + Duration::from_secs(if count >= 1000 { 0 } else { 60 })
                    }
                    Err(_) => {
                        storage_error = true;
                        cleanup = Instant::now() + Duration::from_secs(5)
                    }
                }
            }
            for (i, channel) in channels.iter_mut().enumerate() {
                if self.stop.load(Ordering::Acquire) {
                    break;
                }
                if Instant::now() < channel.retry {
                    continue;
                }
                let result = channel.tick(db);
                let mut status = self.status.lock().unwrap();
                let health = &mut status.sources[i];
                match result {
                    Ok(changed) => {
                        busy |= changed;
                        dirty |= changed;
                        if changed || health.state != "recording" {
                            health.last_success_at = Some(iso(now()))
                        }
                        if !changed || health.state == "recording" {
                            health.state = "recording";
                        } else {
                            health.state = "starting";
                        }
                        health.last_error_code = None;
                    }
                    Err(e) => {
                        channel.sub = None;
                        channel.retry = Instant::now() + Duration::from_secs(channel.delay);
                        channel.delay = (channel.delay * 2).min(60);
                        health.state = if matches!(e, Failure::Native(5 | 15007)) {
                            "unavailable"
                        } else {
                            "degraded"
                        };
                        health.last_error_code = Some(e.code());
                        dirty = true;
                    }
                }
            }
            {
                let mut status = self.status.lock().unwrap();
                status.storage_error = storage_error;
                status.update();
                if previous.as_ref() != Some(&*status) {
                    previous = Some(status.clone());
                    drop(status);
                    if let Some(app) = app {
                        let _ = app.emit("recorder-status-changed", ());
                    }
                }
            }
            if dirty && Instant::now() >= notify {
                if let Some(app) = app {
                    let _ = app.emit("events-changed", ());
                }
                notify = Instant::now() + Duration::from_millis(400);
                dirty = false;
            }
            if !busy {
                let mut deadline = cleanup;
                if dirty {
                    deadline = deadline.min(notify);
                }
                for c in &channels {
                    if c.sub.is_none() {
                        deadline = deadline.min(c.retry)
                    }
                }
                let active = channels.iter_mut().filter_map(|c| c.sub.as_mut());
                if let Err(e) = self
                    .wake
                    .wait(active, deadline.saturating_duration_since(Instant::now()))
                {
                    let mut status = self.status.lock().unwrap();
                    for (channel, health) in channels.iter_mut().zip(&mut status.sources) {
                        channel.sub = None;
                        health.state = "degraded";
                        health.last_error_code = Some(e.code());
                    }
                    status.update();
                    drop(status);
                    thread::park_timeout(Duration::from_secs(2));
                }
            }
        }
    }
    fn shutdown(&self) {
        self.stop.store(true, Ordering::Release);
        self.wake.shutdown();
        if let Some(worker) = self.worker.lock().unwrap().take() {
            worker.thread().unpark();
            let until = Instant::now() + Duration::from_secs(4);
            while !worker.is_finished() && Instant::now() < until {
                thread::sleep(Duration::from_millis(20))
            }
            if worker.is_finished() {
                let _ = worker.join();
            }
        }
    }
}
struct Channel {
    key: &'static str,
    sub: Option<Subscription>,
    retry: Instant,
    delay: u64,
}
impl Channel {
    fn new(key: &'static str) -> Self {
        Self {
            key,
            sub: None,
            retry: Instant::now(),
            delay: 1,
        }
    }
    fn tick(&mut self, db: &mut Connection) -> Result<bool, Failure> {
        let result = (|| {
            if self.sub.is_none() {
                self.sub = Some(Subscription::open(db, self.key)?)
            }
            self.sub.as_mut().unwrap().step(db)
        })();
        match result {
            Err(Failure::Stale) => {
                db::commit(db, self.key, &[], None, &["stale_or_changed_bookmark"])?
            }
            Ok(_) => self.delay = 1,
            _ => (),
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changed_filter_resets_with_visible_gap() {
        let mut db = db::open(std::path::Path::new(":memory:")).unwrap();
        let mark = db::Checkpoint {
            version: 0,
            xml: String::new(),
            anchor: None,
            remaining: None,
        };
        db::commit(&mut db, "System", &[], Some(&mark), &[]).unwrap();
        assert!(matches!(
            Channel::new("System").tick(&mut db),
            Err(Failure::Stale)
        ));
        assert!(db::checkpoint(&db, "System").unwrap().is_none());
        assert_eq!(
            db.query_row("SELECT count(*) FROM collection_gaps", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(Failure::Native(5).code(), "access_denied");
    }
}

type Managed<'a> = State<'a, Arc<Recorder>>;
async fn read<T: Send + 'static>(
    state: Managed<'_>,
    f: impl FnOnce(&Connection) -> ApiResult<T> + Send + 'static,
) -> ApiResult<T> {
    let path = state.path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = db::reader(&path).map_err(|_| "storage")?;
        f(&db)
    })
    .await
    .map_err(|_| "worker")?
}
#[tauri::command]
fn get_recorder_status(state: Managed<'_>) -> Status {
    let mut status = state.status.lock().unwrap().clone();
    if state
        .worker
        .lock()
        .unwrap()
        .as_ref()
        .is_none_or(|h| h.is_finished())
    {
        status.state = "stopped";
        for s in &mut status.sources {
            s.state = "stopped"
        }
    }
    status
}
#[tauri::command]
async fn list_events(state: Managed<'_>, filter: Filter) -> ApiResult<Page> {
    read(state, move |db| db::list(db, filter)).await
}
#[tauri::command]
async fn get_event(state: Managed<'_>, id: String) -> ApiResult<Event> {
    read(state, move |db| db::detail(db, &id)).await
}
#[tauri::command]
async fn get_summary(
    state: Managed<'_>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> ApiResult<Summary> {
    read(state, move |db| db::summary(db, from, to)).await
}
#[tauri::command]
async fn get_collection_gaps(
    state: Managed<'_>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> ApiResult<Vec<Gap>> {
    read(state, move |db| db::gaps(db, from, to)).await
}

pub fn run() {
    tauri::Builder::default()
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(focused) = event
                && let Some(view) = window.get_webview_window(window.label())
            {
                webview::memory_target(&view, *focused);
            }
        })
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let recorder =
                Recorder::start(Some(app.handle().clone()), dir.join("history.sqlite3"))?;
            app.manage(recorder.clone());
            if let Err(e) = webview::open(app) {
                recorder.shutdown();
                return Err(e.into());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_recorder_status,
            get_summary,
            get_event,
            list_events,
            get_collection_gaps
        ])
        .build(tauri::generate_context!())
        .expect("Cannot start desktop runtime")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<Arc<Recorder>>().shutdown()
            }
        })
}

#[cfg(test)]
#[path = "desktop_tests.rs"]
mod reliability;
