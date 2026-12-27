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

#[path = "tray.rs"]
mod tray;

#[path = "webview.rs"]
mod webview;

struct Recorder {
    path: PathBuf,
    status: Mutex<Status>,
    stop: AtomicBool,
    wake: Arc<Wake>,
    toggle_requested: AtomicBool,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Recorder {
    fn start(app: Option<AppHandle>, path: PathBuf) -> windows::core::Result<Arc<Self>> {
        let sources = [
            "System",
            "Application",
            crate::native::USB,
            crate::native::AUDIO,
        ]
        .map(|source_key| Health {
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
            wake: Arc::new(Wake::new()?),
            toggle_requested: AtomicBool::new(false),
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
        let Ok((paused_at, _)) = db::recording_state(db) else {
            let mut status = self.status.lock().unwrap();
            status.storage_error = true;
            status.update();
            return;
        };
        let mut paused = paused_at.is_some();
        let mut live = None;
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
            if self.toggle_requested.swap(false, Ordering::AcqRel) {
                match db::toggle_pause(
                    db,
                    now(),
                    if paused {
                        [
                            Subscription::boundary("System"),
                            Subscription::boundary("Application"),
                        ]
                    } else {
                        [None, None]
                    },
                ) {
                    Ok(state) => {
                        paused = state;
                        live = None;
                        for c in &mut channels {
                            *c = Channel::new(c.key);
                        }
                        let mut status = self.status.lock().unwrap();
                        for source in &mut status.sources {
                            source.state = if paused { "paused" } else { "starting" };
                            source.last_error_code = None;
                        }
                        dirty = true;
                    }
                    Err(_) => {
                        storage_error = true;
                        cleanup = Instant::now() + Duration::from_secs(5);
                    }
                }
            }
            if paused {
                for source in &mut self.status.lock().unwrap().sources {
                    source.state = "paused";
                }
            } else {
                let collector =
                    live.get_or_insert_with(|| crate::native::Live::new(self.wake.clone()));
                let mut health = self.status.lock().unwrap().sources[2..].to_vec();
                let changed = collector.tick(db, &mut health);
                self.status.lock().unwrap().sources[2..].clone_from_slice(&health);
                busy |= changed;
                dirty |= changed;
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
            }
            {
                let mut status = self.status.lock().unwrap();
                status.storage_error = storage_error;
                status.update();
                if previous.as_ref() != Some(&*status) {
                    previous = Some(status.clone());
                    drop(status);
                    if let Some(app) = app {
                        let handle = app.clone();
                        let _ = app.run_on_main_thread(move || {
                            tray::status(&handle, paused, storage_error)
                        });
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
                    if !paused && c.sub.is_none() {
                        deadline = deadline.min(c.retry)
                    }
                }
                if let Some(live) = &live {
                    deadline = live.deadline(deadline);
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
        if let Some(mut active) = live {
            let mut health = self.status.lock().unwrap().sources[2..].to_vec();
            active.finish(db, &mut health);
        }
    }
    fn toggle(&self) {
        self.toggle_requested.store(true, Ordering::Release);
        self.wake.shutdown();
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
fn toggle_recording(state: Managed<'_>) -> ApiResult<()> {
    if state.status.lock().unwrap().storage_error {
        return Err("storage");
    }
    state.toggle();
    Ok(())
}
#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}
#[tauri::command]
async fn histogram(state: Managed<'_>, filter: Filter) -> ApiResult<Vec<(u32, String, u32)>> {
    read(state, move |db| db::histogram(db, filter)).await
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
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().skip(1).any(|arg| arg == "--background") {
                tray::show(app);
            }
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--background"])
                .build(),
        )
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
            tray::install(app.handle())?;
            let recorder =
                Recorder::start(Some(app.handle().clone()), dir.join("history.sqlite3"))?;
            app.manage(recorder.clone());
            let result = if std::env::args_os().skip(1).any(|arg| arg == "--background") {
                Ok(())
            } else {
                webview::open(app.handle())
            };
            if let Err(e) = result {
                recorder.shutdown();
                return Err(e.into());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tray::get_language,
            tray::set_language,
            histogram,
            get_recorder_status,
            toggle_recording,
            quit_app,
            get_summary,
            get_event,
            list_events,
            get_collection_gaps
        ])
        .build(tauri::generate_context!())
        .expect("Cannot start desktop runtime")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            tauri::RunEvent::Exit => app.state::<Arc<Recorder>>().shutdown(),
            _ => (),
        })
}

#[cfg(test)]
#[path = "desktop_tests.rs"]
mod reliability;
