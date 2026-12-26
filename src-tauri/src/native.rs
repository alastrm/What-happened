//! Native callbacks copy bounded evidence, then wake the SQLite writer.
mod audio;
mod usb;

use crate::{
    db,
    domain::{Event, iso, now},
    wait::Wake,
};
use rusqlite::Connection;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    time::{Duration, Instant},
};

pub const USB: &str = "USB";
pub const AUDIO: &str = "Core Audio";
const USB_LOSS: u8 = 1;
const AUDIO_LOSS: u8 = 2;

enum Change {
    Usb { path: String, present: bool },
    Endpoint { id: String, state: &'static str },
    Default { slot: usize, id: Option<String> },
}

struct Notice {
    time: chrono::DateTime<chrono::Utc>,
    change: Change,
}

#[derive(Clone)]
struct Sink {
    queue: SyncSender<Notice>,
    dropped: Arc<AtomicU8>,
    wake: Arc<Wake>,
}
impl Sink {
    fn send(&self, bit: u8, change: Change) {
        if self
            .queue
            .try_send(Notice {
                time: chrono::Utc::now(),
                change,
            })
            .is_err()
        {
            self.dropped.fetch_or(bit, Ordering::Relaxed);
        }
        self.wake.shutdown();
    }
    fn lost(&self, bit: u8) {
        self.dropped.fetch_or(bit, Ordering::Relaxed);
        self.wake.shutdown();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Identity {
    id: String,
    name: Option<String>,
    class: Option<String>,
}

fn cache_put<V>(map: &mut HashMap<String, V>, key: String, value: V) -> Option<V> {
    if map.len() >= 512
        && !map.contains_key(&key)
        && let Some(first) = map.keys().next().cloned()
    {
        map.remove(&first);
    }
    map.insert(key, value)
}

fn notification(
    time: chrono::DateTime<chrono::Utc>,
    category: &str,
    kind: &str,
    provider: &str,
    title: String,
    id: String,
    metadata: Value,
) -> Event {
    Event {
        id: String::new(),
        occurred_at: time.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true),
        ingested_at: iso(time.timestamp_millis()),
        category: category.into(),
        severity: "info".into(),
        title,
        provider: provider.into(),
        channel: provider.into(),
        source_event_id: 0,
        source_record_id: id,
        metadata,
        kind: kind.into(),
        source: if category == "devices" {
            "device_notification"
        } else {
            "audio_endpoint"
        }
        .into(),
    }
}

pub struct Live {
    usb: Option<usb::Registration>,
    audio: Option<audio::Registration>,
    receiver: Receiver<Notice>,
    sink: Sink,
    retry: [Instant; 2],
    usb_cache: HashMap<String, Option<Identity>>,
    endpoint_states: HashMap<String, &'static str>,
    endpoint_names: HashMap<String, Option<String>>,
    // None means no trustworthy baseline. Some(None) means no default.
    defaults: [Option<Option<String>>; 6],
    pending: Vec<Event>,
    gaps: u8,
    uncertain: u8,
    next_write: Instant,
}

impl Live {
    pub fn new(wake: Arc<Wake>) -> Self {
        let (queue, receiver) = mpsc::sync_channel(256);
        Self {
            usb: None,
            audio: None,
            receiver,
            sink: Sink {
                queue,
                dropped: Arc::new(AtomicU8::new(0)),
                wake,
            },
            retry: [Instant::now(); 2],
            usb_cache: HashMap::new(),
            endpoint_states: HashMap::new(),
            endpoint_names: HashMap::new(),
            defaults: Default::default(),
            pending: Vec::new(),
            gaps: 0,
            uncertain: 0,
            next_write: Instant::now(),
        }
    }

    pub fn tick(&mut self, db: &mut Connection, health: &mut [crate::domain::Health]) -> bool {
        let instant = Instant::now();
        if self.usb.is_none() && instant >= self.retry[0] {
            match usb::Registration::new(self.sink.clone()) {
                Ok(value) => {
                    self.usb = Some(value);
                    success(&mut health[0]);
                }
                Err(error) => {
                    unavailable(&mut health[0], error);
                    self.retry[0] = instant + Duration::from_secs(60);
                }
            }
        }
        if self.audio.is_none() && instant >= self.retry[1] {
            match audio::Registration::new(self.sink.clone()) {
                Ok(value) => {
                    self.defaults = value.defaults();
                    self.audio = Some(value);
                    success(&mut health[1]);
                }
                Err(error) => {
                    unavailable(&mut health[1], error);
                    self.retry[1] = instant + Duration::from_secs(60);
                }
            }
        }
        self.flush(db, health, instant)
    }

    fn flush(
        &mut self,
        db: &mut Connection,
        health: &mut [crate::domain::Health],
        instant: Instant,
    ) -> bool {
        if instant < self.next_write {
            return false;
        }
        let lost = self.sink.dropped.swap(0, Ordering::Relaxed);
        self.gaps |= lost;
        self.uncertain |= lost;
        let mut more = false;
        if self.pending.is_empty() {
            for i in 0..64 {
                match self.receiver.try_recv() {
                    Ok(notice) => {
                        if let Some(event) = self.normalize(notice) {
                            self.pending.push(event)
                        }
                    }
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => {
                        if self.uncertain & USB_LOSS != 0 {
                            self.usb_cache.clear();
                        }
                        if self.uncertain & AUDIO_LOSS != 0 {
                            self.defaults = Default::default();
                            self.endpoint_states.clear();
                        }
                        self.uncertain = 0;
                        break;
                    }
                }
                more = i == 63;
            }
        } else {
            more = true;
        }
        let changed = !self.pending.is_empty() || self.gaps != 0;
        if changed && db::commit_notifications(db, &self.pending, self.gaps).is_err() {
            self.next_write = instant + Duration::from_secs(2);
            for h in health {
                h.state = "degraded";
                h.last_error_code = Some("storage".into());
            }
            return false;
        }
        if changed {
            for (i, key) in [USB, AUDIO].into_iter().enumerate() {
                if self.pending.iter().any(|e| e.channel == key) {
                    success(&mut health[i]);
                }
                if self.gaps & (1 << i) != 0 {
                    health[i].state = "degraded";
                    health[i].last_error_code = Some("notification_queue_overflow".into());
                }
            }
            self.pending.clear();
            self.gaps = 0;
        }
        if more {
            self.sink.wake.shutdown();
        }
        changed
    }

    pub fn finish(&mut self, db: &mut Connection, health: &mut [crate::domain::Health]) {
        self.usb = None;
        if let Some(audio) = &mut self.audio {
            audio.unregister();
        }
        self.next_write = Instant::now();
        // At most 256 queued notices plus an already prepared batch.
        for _ in 0..5 {
            let _ = self.flush(db, health, Instant::now());
        }
    }

    pub fn deadline(&self, otherwise: Instant) -> Instant {
        let mut deadline = otherwise;
        if self.usb.is_none() {
            deadline = deadline.min(self.retry[0]);
        }
        if self.audio.is_none() {
            deadline = deadline.min(self.retry[1]);
        }
        if !self.pending.is_empty() || self.gaps != 0 {
            deadline = deadline.min(self.next_write);
        }
        deadline
    }

    fn endpoint_name(&mut self, id: &str) -> Option<String> {
        if let Some(name) = self.endpoint_names.get(id) {
            return name.clone();
        }
        let name = self.audio.as_ref().and_then(|audio| audio.name(id));
        if name.is_some() {
            cache_put(&mut self.endpoint_names, id.into(), name.clone());
        }
        name
    }

    fn normalize(&mut self, notice: Notice) -> Option<Event> {
        let time = notice.time;
        match notice.change {
            Change::Usb { path, present } => {
                let key = path.to_ascii_lowercase();
                let previous = self.usb_cache.get(&key);
                if self.uncertain & USB_LOSS == 0
                    && previous.is_some_and(|v| v.is_some() == present)
                {
                    return None;
                }
                let identity = if present {
                    usb::identity(&path)
                } else {
                    previous
                        .cloned()
                        .flatten()
                        .unwrap_or_else(|| usb::identity(&path))
                };
                cache_put(&mut self.usb_cache, key, present.then(|| identity.clone()));
                let title = format!(
                    "USB device {} · {}",
                    if present { "connected" } else { "disconnected" },
                    identity.name.as_deref().unwrap_or("USB device")
                );
                Some(notification(
                    time,
                    "devices",
                    if present {
                        "usb.connected"
                    } else {
                        "usb.disconnected"
                    },
                    USB,
                    title,
                    identity.id,
                    serde_json::json!({"deviceName":identity.name,"deviceClass":identity.class,"interfaceId":path}),
                ))
            }
            Change::Endpoint { id, state } => {
                let state = if state == "added" {
                    self.audio
                        .as_ref()
                        .and_then(|a| a.state(&id))
                        .unwrap_or(state)
                } else {
                    state
                };
                // Arrival followed by ACTIVE represents one availability transition.
                if self.uncertain & AUDIO_LOSS == 0 && self.endpoint_states.get(&id) == Some(&state)
                {
                    return None;
                }
                cache_put(&mut self.endpoint_states, id.clone(), state);
                if state == "available" {
                    self.endpoint_names.remove(&id);
                }
                let name = self.endpoint_name(&id);
                Some(notification(
                    time,
                    "audio",
                    &format!("audio.{state}"),
                    AUDIO,
                    format!(
                        "Audio endpoint {state} · {}",
                        name.as_deref().unwrap_or("Unknown endpoint")
                    ),
                    id,
                    serde_json::json!({"deviceName":name,"endpointState":state}),
                ))
            }
            Change::Default { slot, id } => {
                let mut previous = self.defaults[slot].replace(id.clone());
                if self.uncertain & AUDIO_LOSS != 0 {
                    previous = None;
                }
                if previous.as_ref() == Some(&id) {
                    return None;
                }
                let old_id = previous.clone().flatten();
                let old_name = old_id.as_deref().and_then(|id| self.endpoint_name(id));
                let new_name = id.as_deref().and_then(|id| self.endpoint_name(id));
                let direction = if slot < 3 { "output" } else { "input" };
                let role = ["console", "multimedia", "communications"][slot % 3];
                let display = new_name.as_deref().unwrap_or(if id.is_some() {
                    "Unknown endpoint"
                } else {
                    "None"
                });
                Some(notification(
                    time,
                    "audio",
                    "audio.default_changed",
                    AUDIO,
                    format!("Default {direction} changed ({role}) · {display}"),
                    id.clone().unwrap_or_default(),
                    serde_json::json!({"direction":direction,"role":role,"previousKnown":previous.is_some(),
                        "previousId":old_id,"previousName":old_name,"currentId":id,"deviceName":new_name}),
                ))
            }
        }
    }
}

fn success(health: &mut crate::domain::Health) {
    health.state = "recording";
    health.last_error_code = None;
    health.last_success_at = Some(iso(now()));
}
fn unavailable(health: &mut crate::domain::Health, error: String) {
    health.state = "unavailable";
    health.last_error_code = Some(error);
}

fn utf16(buffer: &[u16]) -> Option<String> {
    let end = buffer.iter().position(|&c| c == 0)?;
    (end > 0).then(|| String::from_utf16_lossy(&buffer[..end]))
}

#[cfg(test)]
mod tests;
