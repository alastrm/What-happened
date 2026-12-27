use super::{db::*, domain::*, normalize::*};
use std::path::Path;
const XML: &str = r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event"><System>
<Provider Name="Example%_"/><EventID>12</EventID><Level>3</Level>
<TimeCreated SystemTime="2026-10-01T00:00:00.1234567Z"/><EventRecordID>18446744073709551615</EventRecordID>
<Execution ProcessID="45"/><Channel>System</Channel></System><EventData><Data>private</Data></EventData></Event>"#;
fn event() -> Event {
    normalize(XML, "System", 0).unwrap()
}
fn memory() -> rusqlite::Connection {
    open(Path::new(":memory:")).unwrap()
}
fn mark() -> Checkpoint {
    Checkpoint {
        version: VERSION,
        xml: "one".into(),
        anchor: None,
        remaining: Some(42),
    }
}
#[test]
fn evidence_is_allowlisted() {
    let e = event();
    assert_eq!(e.metadata["publisherPid"], 45);
    assert_eq!(e.severity, "warning");
    assert!(e.occurred_at.ends_with("123456700Z"));
    assert_eq!(e.source_record_id, u64::MAX.to_string());
    let payload = serde_json::to_string(&e).unwrap();
    for field in ["private", "processId", "started"] {
        assert!(!payload.contains(field))
    }
    assert!(
        normalize(
            &XML.replace("Example%_", "Microsoft-Windows-Kernel-General"),
            "System",
            0
        )
        .unwrap()
        .title
        .contains("started")
    );
    let unknown = normalize(
        &XML.replace("<Level>3</Level>", "")
            .replace("<Execution ProcessID=\"45\"/>", ""),
        "System",
        0,
    )
    .unwrap();
    assert_eq!(unknown.severity, "unknown");
    assert!(unknown.metadata["publisherPid"].is_null())
}
#[test]
fn bad_xml_rejected() {
    for xml in [
        "oops".into(),
        " ".repeat(XML_LIMIT + 1),
        format!("<!DOCTYPE Event [<!ENTITY x 'x'>]>{XML}"),
        XML.replace("System>", "Broken>"),
        XML.replace("System</Channel>", "Other</Channel>"),
    ] {
        assert!(normalize(&xml, "System", 0).is_none())
    }
}
#[test]
fn stable_pages_replay_and_reused_ids() {
    let mut db = memory();
    let a = event();
    let b = normalize(&XML.replace("4567Z", "4568Z"), "System", 0).unwrap();
    let c = normalize(&XML.replace("Example%_", "Another"), "System", 0).unwrap();
    let d = normalize(
        &XML.replace("System</Channel>", "Application</Channel>"),
        "Application",
        0,
    )
    .unwrap();
    let batch = [a, b, c, d];
    for _ in 0..2 {
        commit(&mut db, "System", &batch, Some(&mark()), &[]).unwrap()
    }
    let first = list(
        &db,
        Filter {
            limit: Some(2),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(first.items[0].category, "applications");
    let second = list(
        &db,
        Filter {
            limit: Some(2),
            cursor: first.next_cursor,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(second.items.len(), 2);
    assert!(second.next_cursor.is_none());
    assert_eq!(second.items[0].id, "2");
    assert_eq!(detail(&db, "1").unwrap().identity(), batch[0].identity());
    assert_eq!(detail(&db, "100").unwrap_err(), "not_found")
}
#[test]
fn searches_and_half_open_intervals() {
    let mut db = memory();
    commit(&mut db, "System", &[event()], Some(&mark()), &[]).unwrap();
    let start = "2026-10-01T00:00:00.123Z".parse().unwrap();
    let end = "2026-10-01T00:00:00.124Z".parse().unwrap();
    assert_eq!(summary(&db, start, end).unwrap().warnings, 1);
    assert!(summary(&db, end, start).is_err());
    for (search, n) in [("%_", 1), ("Example_", 0), ("' OR 1=1 --", 0), ("12", 1)] {
        assert_eq!(
            list(
                &db,
                Filter {
                    from: Some(start),
                    to: Some(end),
                    search: Some(search.into()),
                    ..Default::default()
                }
            )
            .unwrap()
            .items
            .len(),
            n
        )
    }
    for f in [
        Filter {
            to: Some(start),
            ..Default::default()
        },
        Filter {
            category: Some("applications".into()),
            ..Default::default()
        },
        Filter {
            severity: Some("info".into()),
            ..Default::default()
        },
    ] {
        assert!(list(&db, f).unwrap().items.is_empty())
    }
    for f in [
        Filter {
            limit: Some(201),
            ..Default::default()
        },
        Filter {
            search: Some("a".repeat(201)),
            ..Default::default()
        },
    ] {
        assert!(list(&db, f).is_err())
    }
}
#[test]
fn rollback_does_not_advance() {
    let mut db = memory();
    commit(&mut db, "System", &[], Some(&mark()), &[]).unwrap();
    db.execute_batch("CREATE TRIGGER fail BEFORE INSERT ON collector_checkpoints BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    let mut m = mark();
    m.xml = "two".into();
    assert!(commit(&mut db, "System", &[event()], Some(&m), &["invalid"]).is_err());
    assert_eq!(checkpoint(&db, "System").unwrap().unwrap().xml, "one");
    assert!(list(&db, Filter::default()).unwrap().items.is_empty());
    commit(&mut db, "System", &[], None, &["stale"]).unwrap();
    assert!(checkpoint(&db, "System").unwrap().is_none());
    assert_eq!(
        gaps(
            &db,
            chrono::DateTime::UNIX_EPOCH,
            chrono::Utc::now() + chrono::Duration::seconds(1)
        )
        .unwrap()
        .len(),
        1
    )
}
#[test]
fn reopen_and_retention() {
    let path = std::env::temp_dir().join(format!("wh-{}-{}.sqlite3", std::process::id(), now()));
    let mut db = open(&path).unwrap();
    let mut old = event();
    old.occurred_at = iso(0);
    let mut newer = event();
    newer.occurred_at = iso(100_000_000_001);
    let mut recent = event();
    recent.occurred_at = iso(100_000_000_000);
    commit(&mut db, "System", &[old, newer, recent], Some(&mark()), &[]).unwrap();
    drop(db);
    let mut db = open(&path).unwrap();
    assert_eq!(
        checkpoint(&db, "System").unwrap().unwrap().remaining,
        Some(42)
    );
    caught_up(&db, "System").unwrap();
    assert_eq!(checkpoint(&db, "System").unwrap().unwrap().remaining, None);
    assert_eq!(prune(&mut db, 100_000_000_002, 100000).unwrap(), 1);
    assert_eq!(prune(&mut db, 100_000_000_002, 1).unwrap(), 1);
    assert_eq!(list(&db, Default::default()).unwrap().items[0].id, "2");
    drop(db);
    std::fs::remove_file(path).unwrap();
}
#[test]
fn partial_coverage() {
    let source = Health {
        source_key: "System",
        state: "recording",
        last_success_at: None,
        last_error_code: None,
    };
    let mut s = Status {
        state: "starting",
        mode: "live",
        sources: vec![
            source.clone(),
            Health {
                source_key: "Application",
                state: "unavailable",
                ..source
            },
        ],
        started_at: iso(0),
        storage_error: false,
    };
    s.update();
    assert_eq!(s.state, "degraded");
    s.storage_error = true;
    s.update();
    assert_eq!(s.state, "unavailable")
}

// Only the dedicated child exits with a transaction open. The parent owns the directory.
#[test]
fn recover_interrupted_transaction() {
    use crate::performance::Scratch;
    const CHILD: &str = "WH_TEST_CRASH_DIRECTORY";
    if let Some(path) = std::env::var_os(CHILD) {
        let mut db = open(Path::new(&path)).unwrap();
        let tx = db.transaction().unwrap();
        tx.execute(
            "UPDATE collector_checkpoints SET bookmark_xml='uncommitted'",
            [],
        )
        .unwrap();
        tx.execute("DELETE FROM events", []).unwrap();
        std::process::exit(42);
    }
    let scratch = Scratch::new();
    let mut db = open(scratch.path()).unwrap();
    commit(&mut db, "System", &[event()], Some(&mark()), &[]).unwrap();
    drop(db);
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tests::recover_interrupted_transaction"])
        .env(CHILD, scratch.path())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(42));
    let db = open(scratch.path()).unwrap();
    assert_eq!(checkpoint(&db, "System").unwrap().unwrap().xml, "one");
    assert_eq!(list(&db, Default::default()).unwrap().items.len(), 1);
    assert_eq!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
}

#[test]
fn pause_is_durable_and_writes_bounded_gaps_on_resume() {
    let scratch = crate::performance::Scratch::new();
    let mut db = open(scratch.path()).unwrap();
    commit(&mut db, "System", &[event()], Some(&mark()), &[]).unwrap();
    assert!(toggle_pause(&mut db, 1000, [None, None]).unwrap());
    drop(db);
    let mut db = open(scratch.path()).unwrap();
    assert_eq!(recording_state(&db).unwrap(), (Some(1000), None));
    assert!(!toggle_pause(&mut db, 2000, [Some(mark()), None]).unwrap());
    assert_eq!(recording_state(&db).unwrap(), (None, Some(2000)));
    assert!(checkpoint(&db, "System").unwrap().is_some());
    assert!(checkpoint(&db, "Application").unwrap().is_none());
    assert_eq!(list(&db, Default::default()).unwrap().items.len(), 1);
    let from = chrono::DateTime::from_timestamp_millis(1200).unwrap();
    let to = chrono::DateTime::from_timestamp_millis(1800).unwrap();
    let rows = gaps(&db, from, to).unwrap();
    assert_eq!(rows.len(), 4);
    assert!(
        rows.iter()
            .all(|row| row.reason_code == "intentional_pause" && row.started_at == Some(iso(1000)))
    );
}

#[test]
fn migration_preserves_existing_m1_source_identity() {
    let scratch = crate::performance::Scratch::new();
    let db = rusqlite::Connection::open(scratch.path()).unwrap();
    db.execute_batch(include_str!("../migrations/001.sql"))
        .unwrap();
    db.execute_batch("INSERT INTO events VALUES(1,1000,'1970-01-01T00:00:01.000Z',1001,'system','info','Example','Publisher','System',12,'32','{}','legacy')").unwrap();
    drop(db);
    let mut db = open(scratch.path()).unwrap();
    let before = detail(&db, "1").unwrap();
    assert_eq!(before.source, "windows_event_log");
    let mut device = event();
    device.source = "device_notification".into();
    device.kind = "usb.connected".into();
    device.category = "devices".into();
    commit_notifications(&mut db, &[device], 1).unwrap();
    let filter = Filter {
        category: Some("devices".into()),
        ..Default::default()
    };
    assert_eq!(list(&db, filter).unwrap().items[0].kind, "usb.connected");
}

#[test]
fn histogram_ignores_page_and_respects_filters() {
    let mut db = memory();
    let batch = [
        event(),
        normalize(&XML.replace("4567Z", "4568Z"), "System", 0).unwrap(),
    ];
    commit(&mut db, "System", &batch, Some(&mark()), &[]).unwrap();
    let at = chrono::DateTime::parse_from_rfc3339(&batch[0].occurred_at)
        .unwrap()
        .timestamp_millis();
    let mut f = Filter {
        from: chrono::DateTime::from_timestamp_millis(at - 95),
        to: chrono::DateTime::from_timestamp_millis(at + 1),
        limit: Some(1),
        search: Some("%_".into()),
        ..Default::default()
    };
    assert_eq!(
        histogram(
            &db,
            serde_json::from_str(&format!(
                r#"{{"from":"{}","to":"{}"}}"#,
                iso(at),
                iso(at + 1)
            ))
            .unwrap()
        )
        .unwrap(),
        [(0, "warning".into(), 2)]
    );
    assert_eq!(
        histogram(
            &db,
            Filter {
                from: f.from,
                to: chrono::DateTime::from_timestamp_millis(at),
                ..Default::default()
            }
        )
        .unwrap()
        .len(),
        0
    );
    assert_eq!(
        histogram(
            &db,
            Filter {
                from: f.from,
                to: f.to,
                severity: Some("error".into()),
                ..Default::default()
            }
        )
        .unwrap()
        .len(),
        0
    );
    f.category = Some("system".into());
    assert_eq!(histogram(&db, f).unwrap(), [(95, "warning".into(), 2)]);
}
