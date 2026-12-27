# Event and IPC contract

Names are proposed contracts. Rust and TypeScript must agree on serialization (camelCase in IPC; snake_case SQLite). Keep schema changes in versioned migrations and document them.

## Event
```ts
type Category = 'devices' | 'performance' | 'applications' | 'network' | 'audio' | 'system';
type Severity = 'info' | 'warning' | 'error' | 'critical' | 'unknown';
type Source = 'windows_event_log' | 'device_notification' | 'audio_endpoint' |
  'process_lifecycle' | 'network_state' | 'performance_sample' | 'recorder';
interface SystemEvent {
  id: string;                 // SQLite integer ID serialized as decimal text
  occurredAt: string;         // original event UTC ISO 8601
  ingestedAt: string;         // UTC ISO 8601
  category: Category;
  severity: Severity;
  kind: string;               // stable machine key, e.g. windows.event
  source: Source;
  title: string;              // factual, safe, short; never a fabricated diagnosis
  description: string | null;
  provider: string | null;
  channel: string | null;
  sourceEventId: number | null;
  sourceRecordId: string | null; // Windows uint64; decimal string, no JS float loss
  processName: string | null;
  processId: number | null;   // affected process only when supported by evidence
  deviceId: string | null;
  metadata: Record<string, unknown>; // allowlisted, capped, no raw XML
}
```

Known Windows source levels: Critical (1), Error (2), Warning (3), Informational (4), Verbose (5). Map 4/5 to info if intentionally ingested, preserve source level in metadata. Unknown, zero, or missing levels -> unknown unless a verified provider-specific mapping justifies another level.

Distinguish publisher PID and affected process PID. Use missing/null values instead of invented labels. Generic fallback title e.g. "Windows event · ProviderName · Event 123" (actual source values).

## Suggested initial migrations
- events: id INTEGER PRIMARY KEY AUTOINCREMENT; occurred_at_ms INTEGER NOT NULL; ingested_at_ms INTEGER NOT NULL; category, severity, kind, source, title TEXT NOT NULL; description, provider, channel, source_record_id, process_name, device_id nullable TEXT; source_event_id, process_id nullable INTEGER; metadata_json TEXT NOT NULL; dedup_key TEXT NOT NULL UNIQUE.
- indexes: (occurred_at_ms DESC, id DESC), (category, occurred_at_ms DESC, id DESC), (severity, occurred_at_ms DESC, id DESC), and source/channel if measurements justify it.
- collector_checkpoints: source_key TEXT PRIMARY KEY, filter_version TEXT, bookmark_xml TEXT nullable, updated_at_ms INTEGER, last_success_ms INTEGER nullable. Store app-owned state only.
- collection_gaps: id INTEGER PRIMARY KEY, source_key TEXT, start_at_ms nullable INTEGER, end_at_ms nullable INTEGER, detected_at_ms INTEGER, reason_code TEXT, detail TEXT nullable; expose incomplete source coverage with honest unknown bounds.
- schema version tracked by migrations / PRAGMA user_version.

SQLite stores UTC epoch milliseconds and returns RFC 3339 UTC strings. Stable descending pagination cursor is (occurred_at_ms, id), using a strict tuple predicate; don't paginate by time alone. Source timestamps may repeat or arrive late. Reload after change notification rather than mutating an unbounded React event array.

## Deduplication / durability
For Windows Event Log, construct a canonical length-safe dedup key from channel, provider, sourceEventId, sourceRecordId and the original source timestamp (preserving available precision). Include source namespace. Record IDs can reset when logs are cleared; record ID alone is unsafe. For other sources use their stable identity plus timestamp and type; do not merge unrelated records merely because they are close in time. Preserve facts before enrichment.
Use INSERT ... ON CONFLICT(dedup_key) DO NOTHING; update bookmark only in the transaction containing all accepted events covered by it. A duplicate can still advance collection progress. Do not advance on failed commits. If parsing fails for one record, record a visible recoverable error/gap and apply a documented policy; never silently skip.

## Limits (initial policy, tune using measurements)
- 30 days retention and 100,000 main event rows, whichever applies first. Retention uses event time; out-of-order older records can be removed. Clean periodically in bounded batches. Keep coverage gap retention aligned. Never delete unrelated files.
- DB row caps and per-field caps are not a strict disk byte quota. Measure DB + WAL size, checkpoint periodically, monitor storage health and report write/space errors. No frequent VACUUM in the hot path.
- Description up to 4 KiB UTF-8, metadata up to 4 KiB (encoded). Trim/cap with clear truncation indication; validate native XML size before allocating an unbounded buffer (e.g. 256 KiB limit, handle larger records explicitly).
- Typical UI page 50, maximum 200; search text max 200 characters, time range validated, text treated as literal (escape SQL LIKE wildcards). Optimize only if necessary; SQLite FTS can wait until measured.
- Bounded ingestion queue (initial 1,024 items); batch transaction max 100 events or ~200 ms. Backpressure and checkpoint resume, not silent data loss.
- Fixture DB is separate from real data, never normal user history.

## Tauri IPC (M1)
All commands use typed request/response DTOs and safe error codes; no arbitrary SQL, channel selection or file paths from webview. UI-native contracts:
- `get_recorder_status()` -> global state, mode (live / fixture), source health [{ sourceKey, state, lastSuccessAt, lastErrorCode, safeMessage }], startedAt, gaps summary.
- `get_summary({ from, to })` -> count, warnings, errors, critical, coverage flags. Dates are UTC instants; UI computes local today's [midnight,next midnight) taking timezone transitions into account. Count only requested interval, not all retained records.
- `list_events({ from?, to?, categories?, severities?, search?, limit?, cursor? })` -> { items, nextCursor }; `from` inclusive and `to` exclusive. Descending ordering. Search title, description, provider, processName and exact textual source event ID where applicable.
- `get_event({ id })` -> event or explicit not-found.
- `get_collection_gaps({ from, to })` -> bounded list + coverage indicator.
- A batched Tauri event e.g. `events-changed` after committed writes, with no full database payload. Frontend coalesces updates and resets/reloads first page as needed. Status changes separately (`recorder-status-changed`) or via modest periodic status refresh; don't poll the full history.

Fixture adapter can mimic exactly the same DTO contract for browser/CI; mode is persistent and visually marked. Native command failure is an error, not an automatic switch to fake mode.

## M1 implemented contract

The concrete DTOs in src/ipc.ts and src-tauri/src/domain.rs narrow the proposals above.

- Only system and applications are available. Single category and severity are optional. Pass a filter object to list_events, flat from and to arguments to summary and gaps, and a decimal string id to get_event. Cursor has occurredAtMs and id. List and detail return the same bounded event shape. Missing description, affected process and device fields are omitted. Metadata contains level, publisherPid and activityId. Provider is included in title. Search uses literal SQLite LIKE (ASCII case folding) plus textual ID equality.
- Schema 1 stores occurred_at as canonical UTC text with fractional precision alongside indexed milliseconds. Ingestion time is assigned at batch write. Dedup uses a JSON array of the source, channel, provider, event ID, record ID and precise UTC instant. Constant source and kind are reconstructed. The bookmark stores an optional identity anchor and initial_remaining. No raw event XML is stored.
- Summary includes hasHistory and hasGaps for the whole retained database. Counts use the requested time interval alone. Gap results are the latest 50 detections in that interval. Start and end of missing coverage are unknown. Gaps expire after 30 days or 10,000 rows. Source state includes lastSuccessAt and lastErrorCode. Command failures use short codes such as storage, invalid_filter and not_found.
- The System level 4 allowlist consists of Microsoft-Windows-Kernel-General 12/13 and EventLog 6005/6006. Other selected records use generic titles. Application events receive no inferred crash attribution.

## M2 contract additions

Schema 2 persists source and kind with defaults for existing rows, the recorder's pause/resume state and optional gap start. USB and audio use devices and audio categories. The sourceRecordId field carries the discovered USB instance ID or interface path, or the Core Audio endpoint ID on notification rows. Native rows do not display an Event Log record number. Metadata includes the notified USB interface and resolved name or class when present. Audio defaults include direction, role, previous endpoint if known and current endpoint if present. Notification occurrence time is the UTC callback observation time. No audio content is read.

A pause gap has a start and detectedAt equal to its recorded resume boundary. The list returns intersecting intervals. An active pause is exposed by recorder status before a completed gap exists.

## Incident model (M4 only)
Incident: id, rule_id, rule_version, start/end UTC, title, explanation, confidence enum (possible / supported / uncertain), created_at, status; join table incident_events(incident_id,event_id,role).
- Facts, hypotheses and missing evidence are distinct.
- Each explanation has explicit event links and a versioned deterministic rule.
- A window of time alone is not sufficient for causation. Require corroborating identities/directions when possible.
- Example: USB audio interface detach -> same identified audio endpoint unavailable -> default endpoint changes within a short window. If identities cannot be linked, state only that signals occurred near each other. If data conflicts or coverage is incomplete, reduce certainty or abstain.
- Avoid invented confidence percentages. Do not label unexpected-shutdown records as proof of a specific root cause.
- Re-evaluate bounded windows for late events, deduplicate incident fingerprints, don't delete underlying evidence; retention must remove/mark expired references explicitly.

## Explorer IPC

`histogram({filter})` requires both bounds. It ignores cursor and page size for aggregation and returns sparse triples of zero-based bucket (0–95), severity key and count. The chart and page use separate read snapshots. A concurrent commit may become visible on refresh. `get_language()` and `set_language({language})` accept only the English and Russian language codes en and ru. These changes require no event migration.
