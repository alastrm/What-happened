use super::*;

fn notice(change: Change) -> Notice {
    Notice {
        time: chrono::DateTime::from_timestamp_millis(1_000).unwrap(),
        change,
    }
}
#[test]
fn repeated_callbacks_are_suppressed_per_endpoint_and_role() {
    let mut live = Live::new(Arc::new(Wake::new().unwrap()));
    let endpoint = || {
        notice(Change::Endpoint {
            id: "test-endpoint".into(),
            state: "available",
        })
    };
    assert!(live.normalize(endpoint()).is_some());
    assert!(live.normalize(endpoint()).is_none());
    let default = |slot, id: Option<&str>| {
        notice(Change::Default {
            slot,
            id: id.map(str::to_owned),
        })
    };
    let initial = live.normalize(default(0, Some("test-endpoint"))).unwrap();
    assert_eq!(initial.metadata["previousKnown"], false);
    assert!(live.normalize(default(0, Some("test-endpoint"))).is_none());
    let same_endpoint_other_role = live.normalize(default(1, Some("test-endpoint"))).unwrap();
    assert_ne!(initial.identity(), same_endpoint_other_role.identity());
    let removed = live.normalize(default(0, None)).unwrap();
    assert_eq!(removed.metadata["previousId"], "test-endpoint");
    assert_eq!(removed.metadata["previousKnown"], true);
    assert!(removed.metadata["currentId"].is_null());
}

#[test]
fn queue_overflow_is_explicit_and_bounded() {
    let live = Live::new(Arc::new(Wake::new().unwrap()));
    for _ in 0..257 {
        live.sink.send(
            USB_LOSS,
            Change::Usb {
                path: "fixture".into(),
                present: true,
            },
        );
    }
    assert_eq!(live.receiver.try_iter().count(), 256);
    assert_eq!(live.sink.dropped.load(Ordering::Relaxed), USB_LOSS);
}

#[test]
#[ignore = "registers standard-user Windows USB and audio callbacks"]
fn windows_native_registration() {
    let mut live = Live::new(Arc::new(Wake::new().unwrap()));
    let mut db = db::open(std::path::Path::new(":memory:")).unwrap();
    let mut health = [USB, AUDIO].map(|key| crate::domain::Health {
        source_key: key,
        state: "starting",
        last_success_at: None,
        last_error_code: None,
    });
    live.tick(&mut db, &mut health);
    assert!(
        health.iter().all(|source| source.state == "recording"),
        "{health:?}"
    );
}
