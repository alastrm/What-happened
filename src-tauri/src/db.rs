use crate::domain::*;
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Result, Row, params};
use std::{path::Path, time::Duration};

pub const VERSION: i64 = 1;
pub struct Checkpoint {
    pub version: i64,
    pub xml: String,
    pub anchor: Option<String>,
    pub remaining: Option<usize>,
}

pub fn open(path: &Path) -> Result<Connection> {
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_millis(1000))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "synchronous", "FULL")?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    match tx.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? {
        0 => {
            tx.execute_batch(include_str!("../migrations/001.sql"))?;
            tx.execute_batch(include_str!("../migrations/002.sql"))?;
        }
        1 => tx.execute_batch(include_str!("../migrations/002.sql"))?,
        2 => (),
        _ => return Err(rusqlite::Error::InvalidQuery),
    }
    tx.commit()?;
    Ok(db)
}

pub fn reader(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    // Bound mapping to this short-lived reader. SQLite falls back to ordinary
    // reads past the limit or when mapping is unavailable.
    db.pragma_update(None, "mmap_size", 64 * 1024 * 1024)?;
    Ok(db)
}

pub fn checkpoint(db: &Connection, key: &str) -> Result<Option<Checkpoint>> {
    db.query_row(
        "SELECT filter_version,bookmark_xml,anchor,initial_remaining FROM collector_checkpoints WHERE source_key=?",
        [key],
        |r| {
            Ok(Checkpoint {
                version: r.get(0)?,
                xml: r.get(1)?,
                anchor: r.get(2)?,
                remaining:r.get(3)?,
            })
        },
    )
    .optional()
}

pub fn commit(
    db: &mut Connection,
    key: &str,
    events: &[Event],
    mark: Option<&Checkpoint>,
    gaps: &[&str],
) -> Result<()> {
    let tx = db.transaction()?;
    let time = now();
    insert_events(&tx, events, time)?;
    for reason in gaps {
        tx.execute(
            "INSERT INTO collection_gaps(source_key,detected_at_ms,reason_code) VALUES(?,?,?)",
            params![key, time, reason],
        )?;
    }
    if let Some(m) = mark {
        tx.execute(
            "INSERT OR REPLACE INTO collector_checkpoints VALUES(?,?,?,?,?,?)",
            params![key, m.version, m.xml, m.remaining, m.anchor, time],
        )?;
    } else {
        tx.execute(
            "DELETE FROM collector_checkpoints WHERE source_key=?",
            [key],
        )?;
    }
    tx.commit()
}

fn insert_events(tx: &rusqlite::Transaction<'_>, events: &[Event], time: i64) -> Result<()> {
    for event in events {
        let ms = event
            .occurred_at
            .parse::<DateTime<Utc>>()
            .map_err(|_| rusqlite::Error::InvalidQuery)?
            .timestamp_millis();
        tx.prepare_cached("INSERT INTO events(occurred_at_ms,occurred_at,ingested_at_ms,category,severity,title,provider,channel,source_event_id,source_record_id,metadata_json,dedup_key,source,kind)
 VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(dedup_key) DO NOTHING")?.execute(params![ms,event.occurred_at,time,event.category,event.severity,event.title,event.provider,event.channel,event.source_event_id,event.source_record_id,event.metadata.to_string(),event.identity(),event.source,event.kind])?;
    }
    Ok(())
}

pub fn commit_notifications(db: &mut Connection, events: &[Event], gaps: u8) -> Result<()> {
    let tx = db.transaction()?;
    let time = now();
    insert_events(&tx, events, time)?;
    for (i, key) in ["USB", "Core Audio"].into_iter().enumerate() {
        if gaps & (1 << i) != 0 {
            tx.execute("INSERT INTO collection_gaps(source_key,detected_at_ms,reason_code) VALUES(?,?,'notification_queue_overflow')",params![key,time])?;
        }
    }
    tx.commit()
}

pub fn recording_state(db: &Connection) -> Result<(Option<i64>, Option<i64>)> {
    db.query_row(
        "SELECT paused_at_ms,resumed_at_ms FROM recorder_state",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

pub fn toggle_pause(
    db: &mut Connection,
    time: i64,
    boundaries: [Option<Checkpoint>; 2],
) -> Result<bool> {
    let tx = db.transaction()?;
    let (paused, previous_resume) = recording_state(&tx)?;
    if let Some(start) = paused {
        let end = time.max(start).max(previous_resume.unwrap_or(time));
        tx.execute(
            "UPDATE recorder_state SET paused_at_ms=NULL,resumed_at_ms=?",
            [end],
        )?;
        for (key, mark) in ["System", "Application"].into_iter().zip(boundaries) {
            if let Some(mark) = mark {
                tx.execute(
                    "INSERT OR REPLACE INTO collector_checkpoints VALUES(?,?,?,?,?,?)",
                    params![
                        key,
                        VERSION,
                        mark.xml,
                        Option::<i64>::None,
                        mark.anchor,
                        end
                    ],
                )?;
            } else {
                tx.execute(
                    "DELETE FROM collector_checkpoints WHERE source_key=?",
                    [key],
                )?;
                tx.execute("INSERT INTO collection_gaps(source_key,detected_at_ms,reason_code) VALUES(?,?,'resume_boundary_unavailable')",params![key,end])?;
            }
        }
        for key in ["System", "Application", "USB", "Core Audio"] {
            tx.execute("INSERT INTO collection_gaps(source_key,detected_at_ms,reason_code,started_at_ms) VALUES(?,?,'intentional_pause',?)",params![key,end,start])?;
        }
    } else {
        tx.execute("UPDATE recorder_state SET paused_at_ms=?", [time])?;
    }
    tx.commit()?;
    Ok(paused.is_none())
}

pub fn caught_up(db: &Connection, key: &str) -> Result<()> {
    db.execute(
        "UPDATE collector_checkpoints SET initial_remaining=NULL WHERE source_key=?",
        [key],
    )?;
    Ok(())
}

pub fn prune(db: &mut Connection, time: i64, cap: i64) -> Result<usize> {
    let tx = db.transaction()?;
    let cutoff = time - 30 * 86400000_i64;
    let mut removed = 0;
    for (table, column, max) in [
        ("events", "occurred_at_ms", cap),
        ("collection_gaps", "detected_at_ms", 10000),
    ] {
        // Table and column are constants, never IPC input.
        removed+=tx.execute(&format!("DELETE FROM {table} WHERE id IN (SELECT id FROM {table} WHERE {column}<? ORDER BY {column} LIMIT 1000)"),[cutoff])?;
        removed+=tx.execute(&format!("DELETE FROM {table} WHERE id IN (SELECT id FROM {table} ORDER BY {column} DESC,id DESC LIMIT 1000 OFFSET ?)"),[max])?;
    }
    tx.commit()?;
    Ok(removed)
}

fn row(r: &Row) -> Result<Event> {
    Ok(Event {
        id: r.get::<_, i64>(0)?.to_string(),
        occurred_at: r.get(2)?,
        ingested_at: iso(r.get(3)?),
        category: r.get(4)?,
        severity: r.get(5)?,
        title: r.get(6)?,
        provider: r.get(7)?,
        channel: r.get(8)?,
        source_event_id: r.get(9)?,
        source_record_id: r.get(10)?,
        metadata: serde_json::from_str(&r.get::<_, String>(11)?)
            .map_err(|_| rusqlite::Error::InvalidQuery)?,
        kind: r.get(14)?,
        source: r.get(13)?,
    })
}

pub type ApiResult<T> = std::result::Result<T, &'static str>;
pub fn detail(db: &Connection, id: &str) -> ApiResult<Event> {
    db.query_row("SELECT * FROM events WHERE id=?", [positive(id)?], row)
        .optional()
        .map_err(|_| "storage")?
        .ok_or("not_found")
}
fn positive(s: &str) -> ApiResult<i64> {
    s.parse().ok().filter(|n| *n > 0).ok_or("invalid_id")
}
fn bounds(from: Option<DateTime<Utc>>, to: Option<DateTime<Utc>>) -> ApiResult<(i64, i64)> {
    let a = from.map_or(i64::MIN, |t| t.timestamp_millis());
    let b = to.map_or(i64::MAX, |t| t.timestamp_millis());
    if a >= b {
        Err("invalid_range")
    } else {
        Ok((a, b))
    }
}
fn filtered(f: &Filter) -> ApiResult<(String, String, Option<u32>)> {
    let limit = f.limit.unwrap_or(50);
    let term = f.search.as_deref().unwrap_or_default();
    if !(1..=200).contains(&limit)
        || term.chars().count() > 200
        || term.contains('\0')
        || !matches!(
            f.category.as_deref(),
            None | Some("applications" | "system" | "devices" | "audio")
        )
        || !matches!(
            f.severity.as_deref(),
            None | Some("critical" | "error" | "warning" | "info" | "unknown")
        )
    {
        return Err("invalid_filter");
    }
    let pattern = format!(
        "%{}%",
        term.replace('!', "!!")
            .replace('%', "!%")
            .replace('_', "!_")
    );
    let mut sql = String::from(" FROM events WHERE occurred_at_ms>=?1 AND occurred_at_ms<?2");
    // Only fixed clauses are appended. OR-with-NULL prevents SQLite from seeking
    // directly into the severity and category indexes.
    if f.category.is_some() {
        sql.push_str(" AND category=?5");
    }
    if f.severity.is_some() {
        sql.push_str(" AND severity=?6");
    }
    if !term.is_empty() {
        sql.push_str(" AND (title LIKE ?8 ESCAPE '!' OR (source='windows_event_log' AND source_event_id=?7) OR (source<>'windows_event_log' AND source_record_id LIKE ?8 ESCAPE '!'))");
    }

    let exact_id = term.parse::<u32>().ok().filter(|n| n.to_string() == term);
    Ok((sql, pattern, exact_id))
}

// Same predicates as the timeline, without a cursor. Only populated cells cross IPC.
pub fn histogram(db: &Connection, f: Filter) -> ApiResult<Vec<(u32, String, u32)>> {
    let (clause, pattern, exact_id) = filtered(&f)?;
    let (Some(a), Some(b)) = (f.from, f.to) else {
        return Err("invalid_range");
    };
    let (from, to) = bounds(Some(a), Some(b))?;
    // For the common view, use covering severity/time index ranges instead
    // of sorting every retained record into a temporary GROUP BY tree.
    if f.category.is_none() && f.search.as_deref().unwrap_or_default().is_empty() {
        let mut count=db.prepare("SELECT count(*) FROM events WHERE severity=?1 AND occurred_at_ms>=?2 AND occurred_at_ms<?3").map_err(|_|"storage")?;
        let mut cells = Vec::new();
        // Round up to the first integer timestamp belonging to each bucket.
        let edge = |i: u32| from + ((to - from) * i64::from(i) + 95) / 96;
        for level in ["info", "warning", "error", "critical", "unknown"] {
            if f.severity.as_deref().is_some_and(|s| s != level) {
                continue;
            }
            for i in 0..96 {
                let n: u32 = count
                    .query_row(params![level, edge(i), edge(i + 1)], |r| r.get(0))
                    .map_err(|_| "storage")?;
                if n > 0 {
                    cells.push((i, level.to_owned(), n));
                }
            }
        }
        return Ok(cells);
    }
    let sql = format!(
        "SELECT min(95,CAST((occurred_at_ms-?1)*96.0/(?2-?1) AS INTEGER)),severity,count(*) {clause} GROUP BY 1,2"
    );
    let mut stmt = db.prepare(&sql).map_err(|_| "storage")?;
    let values = params![
        from,
        to,
        None::<i64>,
        None::<i64>,
        f.category,
        f.severity,
        exact_id,
        pattern
    ];
    let n = stmt.parameter_count();
    stmt.query_map(&values[..n], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|_| "storage")?
        .collect::<Result<_>>()
        .map_err(|_| "storage")
}

pub fn list(db: &Connection, f: Filter) -> ApiResult<Page> {
    let (clause, pattern, exact_id) = filtered(&f)?;
    let (from, to) = bounds(f.from, f.to)?;
    let limit = f.limit.unwrap_or(50);
    let (ms, id) = match f.cursor {
        Some(c) => (c.occurred_at_ms, positive(&c.id)?),
        None => (i64::MAX, i64::MAX),
    };
    // Seek directly to the cursor, including ties inside its millisecond.
    let to = to.min(ms.saturating_add(1));
    let sql = format!(
        "SELECT * {clause} AND (occurred_at_ms,id)<(?3,?4) ORDER BY occurred_at_ms DESC,id DESC LIMIT ?9"
    );
    let mut stmt = db.prepare_cached(&sql).map_err(|_| "storage")?;
    let mut items = stmt
        .query_map(
            params![
                from,
                to,
                ms,
                id,
                f.category,
                f.severity,
                exact_id,
                pattern,
                limit + 1
            ],
            |r| Ok((r.get::<_, i64>(1)?, row(r)?)),
        )
        .map_err(|_| "storage")?
        .collect::<Result<Vec<_>>>()
        .map_err(|_| "storage")?;
    let next_cursor = if items.len() > limit as usize {
        items.pop();
        items.last().map(|(ms, e)| Cursor {
            occurred_at_ms: *ms,
            id: e.id.clone(),
        })
    } else {
        None
    };
    Ok(Page {
        items: items.into_iter().map(|(_, e)| e).collect(),
        next_cursor,
    })
}

pub fn summary(db: &Connection, from: DateTime<Utc>, to: DateTime<Utc>) -> ApiResult<Summary> {
    let (a, b) = bounds(Some(from), Some(to))?;
    // Separate ranges let SQLite count directly from timeline and severities.
    db.query_row(
        "SELECT
         (SELECT count(*) FROM events WHERE occurred_at_ms>=?1 AND occurred_at_ms<?2),
         (SELECT count(*) FROM events WHERE severity='warning' AND occurred_at_ms>=?1 AND occurred_at_ms<?2),
         (SELECT count(*) FROM events WHERE severity='error' AND occurred_at_ms>=?1 AND occurred_at_ms<?2),
         (SELECT count(*) FROM events WHERE severity='critical' AND occurred_at_ms>=?1 AND occurred_at_ms<?2),
         EXISTS(SELECT 1 FROM events),EXISTS(SELECT 1 FROM collection_gaps)",
        [a,b],
        |r| Ok(Summary{
            count:r.get(0)?,warnings:r.get(1)?,errors:r.get(2)?,critical:r.get(3)?,
            has_history:r.get(4)?,has_gaps:r.get(5)?
        })
    ).map_err(|_|"storage")
}

pub fn gaps(db: &Connection, from: DateTime<Utc>, to: DateTime<Utc>) -> ApiResult<Vec<Gap>> {
    let (a, b) = bounds(Some(from), Some(to))?;
    let mut stmt=db.prepare("SELECT source_key,detected_at_ms,reason_code,started_at_ms FROM collection_gaps WHERE detected_at_ms>=? AND coalesce(started_at_ms,detected_at_ms)<? ORDER BY detected_at_ms DESC,id DESC LIMIT 50").map_err(|_|"storage")?;
    stmt.query_map([a, b], |r| {
        Ok(Gap {
            source_key: r.get(0)?,
            detected_at: iso(r.get(1)?),
            reason_code: r.get(2)?,
            started_at: r.get::<_, Option<i64>>(3)?.map(iso),
        })
    })
    .map_err(|_| "storage")?
    .collect::<Result<_>>()
    .map_err(|_| "storage")
}
