//! Pull subscriptions and their handles stay on the writer thread.
use crate::{
    db::{self, Checkpoint, VERSION},
    domain::*,
    normalize::{XML_LIMIT, normalize},
};
use rusqlite::Connection;
use windows::{
    Win32::{
        Foundation::*,
        System::{EventLog::*, Threading::*},
    },
    core::{Error, HSTRING, Owned, PCWSTR},
};

type Handle = Owned<EVT_HANDLE>;
type Result<T> = std::result::Result<T, Failure>;
#[derive(Debug)]
pub enum Failure {
    Native(u32),
    Storage,
    Stale,
    Invalid,
}
impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        let code = e.code().0 as u32 & 0xffff;
        match code {
            15011 | 15012 => Self::Stale,
            _ => Self::Native(code),
        }
    }
}
impl From<rusqlite::Error> for Failure {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}
impl Failure {
    pub fn code(&self) -> String {
        match self {
            Self::Native(5) => "access_denied".into(),
            Self::Native(n) => format!("windows_{n}"),
            Self::Storage => "storage".into(),
            Self::Stale => "stale_bookmark".into(),
            Self::Invalid => "invalid_record".into(),
        }
    }
}

fn xpath(channel: &str, recent: bool) -> String {
    let info = if channel == "System" {
        " or (Level=4 and ((Provider[@Name='EventLog'] and (EventID=6005 or EventID=6006)) or (Provider[@Name='Microsoft-Windows-Kernel-General'] and (EventID=12 or EventID=13))))"
    } else {
        ""
    };
    let time = if recent {
        " and TimeCreated[timediff(@SystemTime) <= 86400000]"
    } else {
        ""
    };
    format!("*[System[(Level=1 or Level=2 or Level=3{info}){time}]]")
}

fn query(channel: &str, filter: &str) -> Result<Handle> {
    // SAFETY: synchronous call borrows both UTF-16 strings. Owned closes the new query.
    unsafe {
        Ok(Owned::new(EvtQuery(
            None,
            &HSTRING::from(channel),
            &HSTRING::from(filter),
            EvtQueryChannelPath.0 | EvtQueryReverseDirection.0,
        )?))
    }
}
fn next(set: EVT_HANDLE, count: usize) -> Result<Vec<Handle>> {
    let mut raw = [0; 100];
    let mut returned = 0;
    // SAFETY: EvtNext writes at most slice.len() owned event handles.
    match unsafe { EvtNext(set, &mut raw[..count], 0, 0, &mut returned) } {
        Ok(()) => Ok(raw[..returned as usize]
            .iter()
            .map(|&h| unsafe { Owned::new(EVT_HANDLE(h)) })
            .collect()),
        Err(e)
            if [ERROR_NO_MORE_ITEMS, ERROR_TIMEOUT]
                .iter()
                .any(|code| code.to_hresult() == e.code()) =>
        {
            Ok(vec![])
        }
        Err(e) => Err(e.into()),
    }
}

fn render(handle: EVT_HANDLE, flag: EVT_RENDER_FLAGS) -> Result<String> {
    let mut used = 0;
    let mut properties = 0;
    // SAFETY: probe in bytes, then pass an aligned buffer of exactly the checked size.
    unsafe {
        if let Err(e) = EvtRender(None, handle, flag.0, 0, None, &mut used, &mut properties)
            && e.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
        {
            return Err(e.into());
        }
        if used < 2 || used as usize > XML_LIMIT || !used.is_multiple_of(2) {
            return Err(Failure::Invalid);
        }
        let mut buf = vec![0u16; used as usize / 2];
        EvtRender(
            None,
            handle,
            flag.0,
            used,
            Some(buf.as_mut_ptr().cast()),
            &mut used,
            &mut properties,
        )?;
        String::from_utf16(&buf[..used as usize / 2])
            .map(|s| s.trim_end_matches('\0').to_owned())
            .map_err(|_| Failure::Invalid)
    }
}

fn parse(h: EVT_HANDLE, key: &str) -> Result<Event> {
    normalize(&render(h, EvtRenderEventXml)?, key, now()).ok_or(Failure::Invalid)
}
fn bookmark(h: EVT_HANDLE, anchor: Option<String>) -> Result<Checkpoint> {
    // SAFETY: temporary bookmark and event both remain valid until rendering completes.
    let b = unsafe { Owned::new(EvtCreateBookmark(PCWSTR::null())?) };
    unsafe { EvtUpdateBookmark(*b, h)? };
    Ok(Checkpoint {
        version: VERSION,
        remaining: None,
        xml: render(*b, EvtRenderBookmark)?,
        anchor,
    })
}

fn verify(key: &str, m: &Checkpoint) -> Result<()> {
    if m.version != VERSION || m.xml.len() > XML_LIMIT {
        return Err(Failure::Stale);
    }
    // Strict resume detects missing records. Compare identity too in case a cleared log reused an ID.
    if let Some(expected) = &m.anchor {
        let identity: serde_json::Value =
            serde_json::from_str(expected).map_err(|_| Failure::Stale)?;
        let id = identity[4]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or(Failure::Stale)?;
        let q = query(key, &format!("*[System[EventRecordID={id}]]"))?;
        let found = next(*q, 1)?;
        if found.is_empty() || parse(*found[0], key)?.identity() != *expected {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

pub struct Subscription {
    // Fields drop in declaration order. Close the subscription before its signal.
    set: Handle,
    signal: Owned<HANDLE>,
    key: &'static str,
    remaining: Option<usize>,
    ready: bool,
    resume_cutoff: Option<i64>,
}
impl Subscription {
    pub fn signal(&self) -> HANDLE {
        *self.signal
    }
    pub fn wake(&mut self) {
        self.ready = true
    }

    pub fn boundary(key: &str) -> Option<Checkpoint> {
        let result = query(key, "*").ok()?;
        let batch = next(*result, 1).ok()?;
        let event = **batch.first()?;
        bookmark(event, parse(event, key).ok().map(|e| e.identity())).ok()
    }

    pub fn open(db: &Connection, key: &'static str) -> Result<Self> {
        let (_, resume_cutoff) = db::recording_state(db)?;
        let saved = db::checkpoint(db, key)?;
        let future = resume_cutoff.is_some() && saved.as_ref().is_none_or(|m| m.xml.is_empty());
        let remaining = if future {
            None
        } else {
            saved.as_ref().map_or(Some(2500), |m| m.remaining)
        };
        let b = if let Some(m) = saved.filter(|_| !future) {
            verify(key, &m)?;
            // SAFETY: the XML is borrowed only during creation of this independent handle.
            Some(unsafe {
                Owned::new(EvtCreateBookmark(&HSTRING::from(m.xml)).map_err(|_| Failure::Stale)?)
            })
        } else {
            None
        };
        let flags = if future {
            EvtSubscribeToFutureEvents
        } else if b.is_some() {
            EvtSubscribeStartAfterBookmark
        } else {
            EvtSubscribeStartAtOldestRecord
        };
        // SAFETY: auto-reset signal is retained for the lifetime of the pull subscription.
        let signal = unsafe { Owned::new(CreateEventW(None, false, false, None)?) };
        let set = unsafe {
            Owned::new(
                EvtSubscribe(
                    None,
                    Some(*signal),
                    &HSTRING::from(key),
                    &HSTRING::from(xpath(key, b.is_none())),
                    b.as_deref().copied(),
                    None,
                    None,
                    flags.0 | EvtSubscribeStrict.0,
                )
                .map_err(|e| {
                    if b.is_some() && e.code() == ERROR_NOT_FOUND.to_hresult() {
                        Failure::Stale
                    } else {
                        e.into()
                    }
                })?,
            )
        };
        Ok(Self {
            set,
            signal,
            key,
            remaining,
            ready: true,
            resume_cutoff,
        })
    }

    /// Returns true after a commit. Drain at most one bounded batch per turn.
    pub fn step(&mut self, db: &mut Connection) -> Result<bool> {
        if !self.ready {
            // SAFETY: signal belongs to this subscription, nonblocking wait.
            match unsafe { WaitForSingleObject(*self.signal, 0) } {
                WAIT_TIMEOUT => return Ok(false),
                WAIT_OBJECT_0 => (),
                _ => return Err(Error::from_thread().into()),
            }
        }
        let batch = next(*self.set, self.remaining.unwrap_or(100).clamp(1, 100))?;
        let Some(last) = batch.last() else {
            self.ready = false;
            if self.remaining.take().is_some() {
                db::caught_up(db, self.key)?;
                // Drop the rolling lookback filter once there is a strict durable resume point.
                if db::checkpoint(db, self.key)?.is_some() {
                    *self = Self::open(db, self.key)?;
                    return Ok(true);
                }
            }
            return Ok(false);
        };
        self.ready = true;
        if self.remaining == Some(0) {
            // Skip to a durable boundary. Strict resume covers arrivals during the switch.
            let q = query(self.key, &xpath(self.key, false))?;
            let latest = next(*q, 1)?;
            let h = **latest.first().ok_or(Failure::Stale)?;
            let mark = bookmark(h, parse(h, self.key).ok().map(|e| e.identity()))?;
            db::commit(db, self.key, &[], Some(&mark), &["initial_limit"])?;
            *self = Self::open(db, self.key)?;
            return Ok(true);
        }
        let mut events = Vec::new();
        let mut gaps = Vec::new();
        let mut anchor = None;
        for h in &batch {
            match parse(**h, self.key) {
                Ok(e) => {
                    anchor = Some(e.identity());
                    if self.resume_cutoff.is_none_or(|cutoff| {
                        e.occurred_at
                            .parse::<chrono::DateTime<chrono::Utc>>()
                            .is_ok_and(|t| t.timestamp_millis() > cutoff)
                    }) {
                        events.push(e);
                    }
                }
                Err(Failure::Invalid) => {
                    anchor = None;
                    gaps.push("invalid_or_oversize_record")
                }
                Err(e) => return Err(e),
            }
        }
        let mut mark = bookmark(**last, anchor)?;
        mark.remaining = self.remaining.map(|n| n - batch.len());
        db::commit(db, self.key, &events, Some(&mark), &gaps)?;
        if let Some(n) = &mut self.remaining {
            *n -= batch.len()
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "uses a real Windows System log as a resume boundary"]
    fn windows_pause_boundary_omits_history() {
        let mut db = db::open(std::path::Path::new(":memory:")).unwrap();
        assert!(db::toggle_pause(&mut db, now(), [None, None]).unwrap());
        let boundary = Subscription::boundary("System").expect("read current System boundary");
        let end = now();
        assert!(!db::toggle_pause(&mut db, end, [Some(boundary), None]).unwrap());
        let mut source = Subscription::open(&db, "System").unwrap();
        for _ in 0..10 {
            if !source.step(&mut db).unwrap() {
                break;
            }
        }
        let old: i64 = db
            .query_row(
                "SELECT count(*) FROM events WHERE occurred_at_ms<=?",
                [end],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(old, 0);
    }
    #[test]
    #[ignore = "reads real local logs into an in-memory database"]
    fn windows_limited_restart() {
        let mut db = db::open(std::path::Path::new(":memory:")).unwrap();
        let mut sub = Subscription::open(&db, "System").unwrap();
        sub.remaining = Some(1);
        assert!(sub.step(&mut db).unwrap());
        drop(sub);
        let mut resumed = Subscription::open(&db, "System").unwrap();
        assert_eq!(resumed.remaining, Some(0));
        assert!(resumed.step(&mut db).unwrap());
        assert_eq!(
            db.query_row("SELECT reason_code FROM collection_gaps", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "initial_limit"
        );
        assert!(
            db::checkpoint(&db, "System")
                .unwrap()
                .unwrap()
                .remaining
                .is_none()
        );
        assert!(!resumed.step(&mut db).unwrap());
    }
    #[test]
    #[ignore = "reads real local logs into an in-memory database"]
    fn windows_resume() {
        let mut db = db::open(std::path::Path::new(":memory:")).unwrap();
        for key in ["System", "Application"] {
            for pass in 0..2 {
                let mut sub = Subscription::open(&db, key).unwrap();
                while sub.step(&mut db).unwrap() {}
                let count: i64 = db
                    .query_row("SELECT count(*) FROM events WHERE channel=?", [key], |r| {
                        r.get(0)
                    })
                    .unwrap();
                println!("{key} pass {pass}: {count} rows");
                assert!(count > 0);
                assert!(db::checkpoint(&db, key).unwrap().is_some());
            }
        }
    }
}
