use super::*;
use crate::performance::Scratch;

fn until_ready(recorder: &Recorder) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let status = recorder.status.lock().unwrap().clone();
        if status.state == "recording" {
            return;
        }
        assert!(Instant::now() < deadline, "sources {:?}", status.sources);
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "reads Windows logs, exercises repeated graceful shutdown"]
fn restart_worker() {
    let scratch = Scratch::new();
    let mut previous = 0;
    for _ in 0..8 {
        let r = Recorder::start(None, scratch.path().into()).unwrap();
        until_ready(&r);
        let start = Instant::now();
        r.shutdown();
        println!("shutdown {:?}", start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(3));
        let db = db::open(scratch.path()).unwrap();
        let (count, unique): (i64, i64) = db
            .query_row(
                "SELECT count(*),count(DISTINCT dedup_key) FROM events",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert!(count >= previous && count > 0);
        assert_eq!(count, unique);
        previous = count;
        assert_eq!(
            db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
    }
}

#[test]
#[ignore = "real collector, temporary database, 365 seconds for external sampling"]
fn profile_collector() {
    let scratch = Scratch::new();
    let recorder = Recorder::start(None, scratch.path().into()).unwrap();
    until_ready(&recorder);
    let start = now();
    println!("ready pid={} start={}", std::process::id(), iso(start));
    thread::sleep(Duration::from_secs(365));
    until_ready(&recorder);
    recorder.shutdown();
    let db = db::open(scratch.path()).unwrap();
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM events WHERE ingested_at_ms>?",
            [start],
            |r| r.get(0),
        )
        .unwrap();
    println!("committed after idle start {count}");
    let tested:i64=db.query_row("SELECT count(*) FROM events WHERE ingested_at_ms>? AND provider='What Happened M1 TEST' AND source_event_id=47101",[start],|r|r.get(0)).unwrap();
    println!("live test records {tested}");
}

#[test]
fn startup_failure_and_shutdown() {
    let scratch = Scratch::new();
    let r = Recorder::start(None, scratch.path().join("missing/history.db")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while !r.status.lock().unwrap().storage_error {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10))
    }
    assert_eq!(r.status.lock().unwrap().state, "unavailable");
    let start = Instant::now();
    r.shutdown();
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
#[ignore = "reads local System log into a scratch database"]
fn recover_write_failure() {
    let scratch = Scratch::new();
    let mut db = db::open(scratch.path()).unwrap();
    db.execute_batch("CREATE TRIGGER refuse BEFORE INSERT ON collector_checkpoints BEGIN SELECT RAISE(ABORT,'test write failure'); END;").unwrap();
    let mut channel = Channel::new("System");
    assert!(matches!(channel.tick(&mut db), Err(Failure::Storage)));
    assert!(db::checkpoint(&db, "System").unwrap().is_none());
    assert!(db::list(&db, Default::default()).unwrap().items.is_empty());
    db.execute_batch("DROP TRIGGER refuse").unwrap();
    drop(channel);
    drop(db);
    let r = Recorder::start(None, scratch.path().into()).unwrap();
    until_ready(&r);
    r.shutdown();
    let db = db::open(scratch.path()).unwrap();
    assert!(db::checkpoint(&db, "System").unwrap().is_some());
    assert!(!db::list(&db, Default::default()).unwrap().items.is_empty());
}
