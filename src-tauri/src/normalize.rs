use crate::domain::{Event, iso};
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::json;

pub const XML_LIMIT: usize = 256 * 1024;

pub fn normalize(xml: &str, channel: &str, ingested: i64) -> Option<Event> {
    if xml.len() > XML_LIMIT {
        return None;
    }
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 8192,
            ..Default::default()
        },
    )
    .ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("Event") {
        return None;
    }
    let system = root.children().find(|n| n.has_tag_name("System"))?;
    let field = |tag: &str| system.children().find(|n| n.has_tag_name(tag));
    let value = |tag: &str| field(tag)?.text();
    let provider = field("Provider")?.attribute("Name")?;
    if provider.trim().is_empty() || provider.len() > 512 || value("Channel")? != channel {
        return None;
    }
    let event_id = value("EventID")?.parse::<u16>().ok()?;
    let record = value("EventRecordID")?.parse::<u64>().ok()?;
    let level = value("Level").and_then(|s| s.parse::<u8>().ok());
    let severity = match level {
        Some(1) => "critical",
        Some(2) => "error",
        Some(3) => "warning",
        Some(4 | 5) => "info",
        _ => "unknown",
    };
    let time = field("TimeCreated")?
        .attribute("SystemTime")?
        .parse::<DateTime<Utc>>()
        .ok()?;
    let publisher = field("Execution")
        .and_then(|n| n.attribute("ProcessID"))
        .and_then(|s| s.parse::<u32>().ok());
    let activity = field("Correlation")
        .and_then(|n| n.attribute("ActivityID"))
        .filter(|s| {
            s.len() <= 40
                && s.chars()
                    .all(|c| c.is_ascii_hexdigit() || "{}-".contains(c))
        });
    let label = match (channel, provider, event_id) {
        ("System", "Microsoft-Windows-Kernel-General", 12) => "Operating system started",
        ("System", "Microsoft-Windows-Kernel-General", 13) => "Operating system shutting down",
        ("System", "EventLog", 6005) => "Event log service started",
        ("System", "EventLog", 6006) => "Event log service stopped",
        _ => "Windows event",
    };
    Some(Event {
        id: String::new(),
        occurred_at: time.to_rfc3339_opts(SecondsFormat::AutoSi, true),
        ingested_at: iso(ingested),
        category: if channel == "System" {
            "system"
        } else {
            "applications"
        }
        .into(),
        severity: severity.into(),
        title: format!("{label} · {provider} · Event {event_id}"),
        provider: provider.into(),
        channel: channel.into(),
        source_event_id: event_id.into(),
        source_record_id: record.to_string(),
        kind: "windows.event".into(),
        source: "windows_event_log".into(),
        metadata: json!({"level":level,"publisherPid":publisher,"activityId":activity}),
    })
}
