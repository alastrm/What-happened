ALTER TABLE events ADD COLUMN source TEXT NOT NULL DEFAULT 'windows_event_log';
ALTER TABLE events ADD COLUMN kind TEXT NOT NULL DEFAULT 'windows.event';
ALTER TABLE collection_gaps ADD COLUMN started_at_ms INTEGER;
CREATE TABLE recorder_state (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    paused_at_ms INTEGER,
    resumed_at_ms INTEGER
);
INSERT INTO recorder_state VALUES(1,NULL,NULL);
PRAGMA user_version=2;
