# Architecture

## Stack and boundaries

- Desktop: Tauri 2, Rust stable (Windows target uses MSVC). Node LTS + npm for frontend.
- UI: React + TypeScript strict + Vite; native HTML/CSS and lightweight utilities. No mandatory component kit, state framework or UI reference implementation yet.
- Windows: Microsoft Win32 bindings via the Rust `windows` crate; choose verified feature flags for needed APIs.
- DB: SQLite via `rusqlite` (bundled SQLite if appropriate); Rust owns all reads/writes, parameterized queries, migrations and retention.
- Serialization: serde/serde_json. Date handling: one suitable UTC-aware library. Use a small existing XML parser configured to prevent unsafe external resolution; avoid regex parsing XML.
- Logging: local structured diagnostic logs with bounded/no sensitive data; no remote logger.

Dependencies are recommendations, not locked version numbers; select current compatible stable releases during scaffolding and record locks.

## Data flow

```
native sources (Event Log first)
    -> bounded collector queue [source-specific state]
    -> normalizer [pure/testable]
    -> SQLite transaction [event rows + checkpoint]
    -> repository / query API
    -> Tauri commands / change notification
    -> React timeline and event detail
```

Later: persisted normalized events -> deterministic incident rules -> incident records + evidence links. No generic LLM inference.

## Proposed structure after scaffolding

```
src/
  app/                     app shell and entry
  features/timeline/       timeline, filters, event details
  features/status/         recording health / summary
  lib/ipc.ts               typed invocation adapter
  lib/types.ts             IPC DTOs
  styles/                  theme tokens + base styles
src-tauri/
  capabilities/            narrow capabilities for local desktop
  migrations/              numbered, forward-only SQL scripts
  src/
    main.rs / lib.rs       minimal Tauri startup
    commands.rs            validated IPC boundary
    domain/                event / source / status types
    collectors/
      mod.rs               bounded event delivery + lifecycle
      event_log.rs         Windows-only native subscription adapter
    normalize/             pure source mapping
    db/                    SQLite open, migrations, repository
    app_state.rs           long-lived worker / query coordination
    platform/              platform-specific system integration as needed
  tests/                   portable integration tests + fixtures
docs/                      product and engineering context
```

Adapt to the actual Tauri scaffold rather than introducing empty directories and excessive boilerplate.

## Lifecycle / concurrency
- Start collectors once during desktop application setup, not when React mounts.
- Prefer one dedicated blocking collector worker per active source/channel or a carefully managed event loop; don't block the UI/runtime executor. Native handles are owned and released on their worker/thread as required.
- For SQLite, dedicate a writer worker with bounded queue, small batched transactions; reads may use a separate connection, WAL mode and busy timeout. Start as simply as possible; never hold a database mutex through native waits or frontend calls.
- Acknowledge source checkpoints only after the relevant records were durably committed. Backpressure: stop draining or use bounded backoff; if events cannot be recovered, mark a collection gap with reason. Never silently drop and advance a checkpoint.
- Graceful shutdown cancels/unblocks native waits, drains accepted batches within a documented timeout, updates checkpoints and closes handles. On crash, resume with deduplication.
- M1 records only while process runs, optionally catches up from Windows logs after an absence. Closing window exits unless later tray support is implemented. Do not suggest recording after exit.
- M2: one application instance, tray Open/Pause or Resume/Quit, explicit close-to-tray behavior and optional user-enabled autostart. No privileged service yet. Pause semantics: stop collection; on resume, do not silently import the user's deliberate pause interval; record a visible gap and advance with explicit reset policy.
- Expose per-source health: starting, recording, paused, degraded, unavailable, stopped. A source can fail without crashing or blocking unrelated sources. Global status derives from these states, never a cosmetic indicator.

## M1 Windows Event Log strategy
Use local channels System and Application. Prefer `EvtSubscribe` pull mode with signal event, finite wait/cancellation, `EvtNext`, `EvtRender` (XML) and RAII handles. Microsoft supports subscribing to past/future records and resuming after a bookmark. Use one subscription and bookmark per channel.

1. First activation: subscribe with bounded recent-history XPath (24 hours, selected records) starting at oldest matching record. Confirm filter syntax and API flags against real Windows. Do not scan all events, enable channels, run elevated, or use ongoing PowerShell as the collector.
2. Scope: critical/error/warning source levels (1/2/3) on System/Application, plus a small reviewed allowlist of informational provider + event-ID pairs for meaningful lifecycle signals. Don't claim all boots/USB/process events are covered. Identify records by channel + provider + ID, not numeric ID alone. Verify provider mappings with actual Windows fixtures before assigning specialized labels; use a truthful generic fallback.
3. Parse XML System fields (provider, EventID, Level, TimeCreated SystemTime, EventRecordID, Channel, optional correlation/process fields); EventData is untrusted and may be missing. Execution ProcessID identifies the event publisher context, not necessarily the crashed application. Do not attribute it to an affected process unless event-specific data confirms it.
4. Maintain bookmark XML (EvtCreateBookmark/EvtUpdateBookmark/EvtRender with EvtRenderBookmark); store per-channel checkpoint in the same committed transaction as events. Resume after that bookmark, using the same versioned filter identity and strict stale-result handling where applicable. Handle stale/deleted/reset logs and filter changes by recording a gap and doing a bounded fresh subscription, deduplicating overlap.
5. Enforce bounded initial catch-up: max 5,000 matched records across channels, max 24h lookback; if limited or unrecoverable, disclose incomplete history rather than pretending full coverage. Implement a safe recovery/reseed strategy that avoids replaying the same 5,000 indefinitely; record omitted range if known, otherwise mark unknown.
6. For publisher message formatting use EvtFormatMessage if available and useful; missing metadata/localization is normal. A fallback must retain actual provider/event ID/level and factual detail. Do not parse localized message strings as a causal inference source.
7. Avoid combining a historical query and a future-only subscription that leaves an unhandled race. If choosing another implementation, document its atomic boundary and tests. Treat permission denied, malformed events, provider not found, stale bookmark and late events as routine errors.
8. Retry transient failures with capped exponential backoff; errors are visible in source status. Never claim channel coverage while disconnected.

Use official references (SOURCES.md), test actual API calls on Windows. The M1 implementation is in event_log.rs, desktop.rs, normalize.rs and db.rs. The following details supersede illustrative layouts and defaults above.

- One writer thread alternates two pull subscriptions. Each owns its auto-reset signal. Block in WaitForMultipleObjects on the two channel signals and a shutdown event until the next retry, maintenance or notification deadline. Mark the signaled subscription ready because the wait consumes its auto-reset signal. At most one batch of 100 records is in flight. Windows retains the backlog while SQLite is busy. No second application queue. A slow synchronous native or storage call can delay the other channel. Each channel retries independently after 1–60 seconds. Shutdown allows four seconds to finish the current transaction. Uncommitted work replays next launch.
- Each channel gets a first-import allowance of 2,500. Read forward with the 24-hour XPath and persist remaining allowance in every batch. After exhausting it, if another match exists, atomically save an initial_limit gap and a bookmark at the latest match, then subscribe strictly after that position. The skipped interval is unknown. After normal catch-up, resume without the time filter when a bookmark exists. With zero matches there is no position yet, so the initial time filter remains until a matching record is processed and the subscription is reopened. Before the first bookmark, an absence longer than a day can leave earlier history unavailable.
- Check saved identities against the channel before strict resume. Reset a stale position or changed filter together with a gap. A malformed or oversized event can advance only with an explicit gap. Native read or write failure discards the current in-memory position, then retries from SQLite. A failed connection appears in status, without asserting records were lost.
- Readers run on blocking threads using independent read-only connections. WAL with FULL synchronous commits, SQLite default automatic WAL checkpointing, bounded cleanup every minute. Health changes emit recorder-status-changed. The UI keeps a one-minute status watchdog and reuses unchanged state. Writes emit coalesced change hints at most once per 400 ms. The UI refreshes an initially empty database and offers manual refresh while investigating.
- No application diagnostic files. Status exposes bounded categories and Windows error numbers. No localized publisher message is requested. Only allowlisted System metadata is kept. If the exact native implementation is blocked in the current environment, make the failure explicit and implement/test independent components.

## M2 Windows sources and lifetime

The tray lives for the duration of the app. Closing the window destroys the WebView, and the existing process recreates it on Open. Explicit Quit cancels and joins the recorder. The sign-in flag starts without a window. Per-user autostart is opt-in.

USB registers GUID_DEVINTERFACE_USB_DEVICE with Configuration Manager and resolves display properties only for notified devices. Core Audio uses an MTA on the writer thread with IMMNotificationClient, and reads six initial default endpoints without generating baseline events. Each callback copies bounded data to one sync_channel and signals the existing writer event. Batches retain up to 64 normalized rows, retry storage failures, and record overflow. Successful subscriptions do not poll. Registration failures retry after 60 seconds. No driver management is performed.

One SQLite transaction saves the pause transition or the new resume bookmarks and four gap intervals. Event rows also honor a persistent source-time cutoff at resume. Native callbacks missed during pause or process downtime cannot be recovered. M1 rows retain the original sources and provenance through the forward-only migration.

## Later source choices (validate APIs before implementation)
- Process lifecycle: evaluate ETW vs limited snapshot strategy and standard-user access. No command lines. Prefer ETW if practical; clearly disclose missed short-lived processes if using snapshots.
- Network: interface state notifications (IP Helper); only connectivity/interface changes, no traffic content/SSID unless a clear user-facing need.
- Performance: PDH/native counters at low sampling cadence (e.g. 2s), emit sustained anomalies/cooldowns only; don't persist every sample. Standard-user counters/privileges must be verified.
- ETW/WMI are tools, not requirements to use everywhere. Avoid expensive polling and ambiguous WMI event claims.

## Security and deployment
- The Windows shell creates its one configured window in Rust. The packaged document allowlist is HTTP on the exact virtual host tauri.localhost at the default port, path / or /index.html. Development uses localhost:1420. Both reject new windows and downloads. The production connection policy permits Tauri IPC only. The Vite policy is separate.
- WebView2 runs InPrivate. The explicit empty additionalBrowserArgs overrides Wry's default switches so the app does not request disabling SmartScreen. InPrivate limits profile persistence. It does not isolate the runtime from the network or guarantee an empty user data directory. SQLite retention is independent.
- On focus loss the app requests WebView2's low memory usage target. Focus restores the normal target. The call is best effort on runtimes exposing ICoreWebView2_19. Neither focus nor memory pressure stops the recorder.
- Tauri minimal capabilities and CSP for packaged local content; no remote origins, no generic execution endpoints, no shell plugin unless approved. Dev-only localhost Vite is not a production backend.
- App-owned per-user data directory from Tauri's path resolver; no hardcoded username/drive. Keep database and log paths out of repository.
- Escape text in React, cap message and metadata sizes, use parameterized SQL and validated pagination/payload limits. Do not store raw XML by default; it may contain PII. Keep only allowlisted fields. Show source details without exposing arbitrary file content.
- Logging may include provider/ID and error category but not raw event payload, full user paths, arguments, tokens or sensitive identifiers.
- Windows build prerequisites: Rust MSVC, Microsoft C++ Build Tools with desktop C++, WebView2 runtime, Node LTS/npm. Windows native compilation and manual verification on Windows are required before release; do not claim a Linux/macOS build proves Windows FFI.

## Event explorer

The chart uses a read-only SQLite aggregation, a bounded typed IPC result and a single cached chart for the applied filters. Opening Settings or switching language does not reload history. The native tray and the webview share a Rust-owned per-user language preference. The design adds no background workers or timers. See [UI behavior](UI.md) and [IPC](EVENT_MODEL.md).
