//! Opt-in release benchmarks. Never open the user's application database.
use crate::{db, domain::*};
use chrono::DateTime;

use std::{path::PathBuf, time::Instant};

pub struct Scratch(PathBuf);
impl Scratch {
    pub fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "wh-{}-{}-{}",
            std::process::id(),
            now(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        Self(dir.join("scratch.db"))
    }
    pub fn path(&self) -> &std::path::Path {
        &self.0
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        for name in ["scratch.db", "scratch.db-wal", "scratch.db-shm"] {
            let _ = std::fs::remove_file(self.0.with_file_name(name));
        }
        let _ = std::fs::remove_dir(self.0.parent().unwrap());
    }
}

fn report(name: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    let n = times.len();
    println!(
        "{name}: n={n} median={:.3} p95={:.3} max={:.3} ms",
        times[n / 2],
        times[(95 * n).div_ceil(100) - 1],
        times[n - 1]
    );
}

#[test]
#[ignore = "isolated 100k SQLite release benchmark"]
fn benchmark_history() {
    let scratch = Scratch::new();
    let mut writer = db::open(scratch.path()).unwrap();
    let start = now() - 20 * 86400000;
    for chunk in 0..1000 {
        let batch = (0..100)
            .map(|j| {
                let i = chunk * 100 + j;
                let system = i % 3 != 0;
                let provider = format!("Synthetic Provider {}", i % 53);
                Event {
                    id: String::new(),
                    occurred_at: iso(start + i64::from(i / 4) * 60000),
                    ingested_at: iso(start),
                    category: if system { "system" } else { "applications" }.into(),
                    severity: match i % 1000 {
                        0 => "critical",
                        1..=199 => "error",
                        _ => "warning",
                    }
                    .into(),
                    title: format!("Windows event · {provider} · Event {}", i % 1000),
                    provider,
                    channel: if system { "System" } else { "Application" }.into(),
                    source_event_id: i % 1000,
                    source_record_id: i.to_string(),
                    metadata: serde_json::json!({"publisherPid":42,"level":3,"activityId":null}),
                    kind: "windows.event".into(),
                    source: "windows_event_log".into(),
                }
            })
            .collect::<Vec<_>>();
        db::commit(&mut writer, "synthetic", &batch, None, &[]).unwrap();
    }
    writer
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    println!("DB bytes {}", scratch.path().metadata().unwrap().len());
    let read = || db::reader(scratch.path()).unwrap();
    let from = DateTime::from_timestamp_millis(start).unwrap();
    let to = DateTime::from_timestamp_millis(start + 20 * 86400000).unwrap();
    let mut cursor = None;
    let mut expected = 100000;
    let mut pages = vec![];
    loop {
        let t = Instant::now();
        let page = db::list(
            &read(),
            Filter {
                from: Some(from),
                to: Some(to),
                cursor,
                ..Default::default()
            },
        )
        .unwrap();
        pages.push(t.elapsed().as_secs_f64() * 1000.);
        for row in page.items {
            assert_eq!(row.id, expected.to_string());
            expected -= 1
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(expected, 0);
    assert_eq!(pages.len(), 2000);
    report("last 100 pages", pages[1900..].to_vec());
    report("all pages", pages);
    for kind in [
        "first",
        "rare severity",
        "category",
        "provider",
        "no match",
        "summary",
        "histogram",
    ] {
        let mut times = vec![];
        for _ in 0..50 {
            let t = Instant::now();
            let db = read();
            if kind == "histogram" {
                let cells = db::histogram(
                    &db,
                    Filter {
                        from: Some(from),
                        to: Some(to),
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!(cells.iter().map(|cell| cell.2).sum::<u32>(), 100000);
            } else if kind == "summary" {
                assert_eq!(db::summary(&db, from, to).unwrap().count, 100000)
            } else {
                let mut f = Filter {
                    from: Some(from),
                    to: Some(to),
                    ..Default::default()
                };
                match kind {
                    "rare severity" => f.severity = Some("critical".into()),
                    "category" => f.category = Some("applications".into()),
                    "provider" => f.search = Some("Provider 28".into()),
                    "no match" => f.search = Some("not-present".into()),
                    _ => (),
                }
                let page = db::list(&db, f).unwrap();
                assert_eq!(page.items.len(), if kind == "no match" { 0 } else { 50 });
            }
            times.push(t.elapsed().as_secs_f64() * 1000.);
        }
        report(kind, times)
    }
}
