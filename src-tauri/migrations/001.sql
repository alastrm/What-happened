CREATE TABLE events (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 occurred_at_ms INTEGER NOT NULL, occurred_at TEXT NOT NULL, ingested_at_ms INTEGER NOT NULL,
 category TEXT NOT NULL, severity TEXT NOT NULL, title TEXT NOT NULL,
 provider TEXT NOT NULL, channel TEXT NOT NULL, source_event_id INTEGER NOT NULL,
 source_record_id TEXT NOT NULL, metadata_json TEXT NOT NULL, dedup_key TEXT NOT NULL UNIQUE
);
CREATE INDEX timeline ON events(occurred_at_ms DESC,id DESC);
CREATE INDEX categories ON events(category,occurred_at_ms DESC,id DESC);
CREATE INDEX severities ON events(severity,occurred_at_ms DESC,id DESC);
CREATE TABLE collector_checkpoints (
 source_key TEXT PRIMARY KEY, filter_version INTEGER NOT NULL,
 bookmark_xml TEXT NOT NULL, initial_remaining INTEGER, anchor TEXT, updated_at_ms INTEGER NOT NULL
);
CREATE TABLE collection_gaps (
 id INTEGER PRIMARY KEY, source_key TEXT NOT NULL, detected_at_ms INTEGER NOT NULL,
 reason_code TEXT NOT NULL
);
CREATE INDEX detected ON collection_gaps(detected_at_ms);
PRAGMA user_version=1;
