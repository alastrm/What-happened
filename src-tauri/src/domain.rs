use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub fn now() -> i64 {
    Utc::now().timestamp_millis()
}
pub fn iso(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .unwrap()
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: String,
    pub occurred_at: String,
    pub ingested_at: String,
    pub category: String,
    pub severity: String,
    pub title: String,
    pub provider: String,
    pub channel: String,
    pub source_event_id: u32,
    pub source_record_id: String,
    pub metadata: Value,
    pub kind: String,
    pub source: String,
}
impl Event {
    pub fn identity(&self) -> String {
        if self.source != "windows_event_log" {
            return serde_json::json!([
                self.source,
                self.kind,
                self.source_record_id,
                self.occurred_at,
                self.metadata["role"],
                self.metadata["direction"]
            ])
            .to_string();
        }
        serde_json::json!([
            self.source,
            self.channel,
            self.provider,
            self.source_event_id,
            self.source_record_id,
            self.occurred_at
        ])
        .to_string()
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Cursor {
    pub occurred_at_ms: i64,
    pub id: String,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Filter {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub category: Option<String>,
    pub severity: Option<String>,
    pub search: Option<String>,
    pub cursor: Option<Cursor>,
    pub limit: Option<u32>,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub items: Vec<Event>,
    pub next_cursor: Option<Cursor>,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub count: i64,
    pub warnings: i64,
    pub errors: i64,
    pub critical: i64,
    pub has_history: bool,
    pub has_gaps: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub source_key: String,
    pub detected_at: String,
    pub reason_code: String,
    pub started_at: Option<String>,
}

#[derive(Clone, Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub source_key: &'static str,
    pub state: &'static str,
    pub last_success_at: Option<String>,
    pub last_error_code: Option<String>,
}
#[derive(Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub state: &'static str,
    pub mode: &'static str,
    pub sources: Vec<Health>,
    pub started_at: String,
    pub storage_error: bool,
}
impl Status {
    pub fn update(&mut self) {
        self.state = if self.storage_error || self.sources.iter().all(|s| s.state == "unavailable")
        {
            "unavailable"
        } else if self.sources.iter().all(|s| s.state == "paused") {
            "paused"
        } else if self.sources.iter().all(|s| s.state == "recording") {
            "recording"
        } else if self
            .sources
            .iter()
            .all(|s| matches!(s.state, "starting" | "recording"))
        {
            "starting"
        } else {
            "degraded"
        };
    }
}
