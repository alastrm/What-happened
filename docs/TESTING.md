# Validation and acceptance

## WebView2 verification · 2026-12-24

The standard tests now check that development and packaged document origins cannot be interchanged, reject non-local destinations and unexpected paths, and verify the packaged window configuration. Run the separate blank control and full application sequentially, with no other What Happened? instance. See [measurements](PERFORMANCE.md) for the sampler, workload and limitations.

The approved live test was completed on 2026-12-20 after the initial smoke test. One clearly labeled Windows Application warning from What Happened M1 TEST, event 47101, record 274736, was emitted with ReportEventW. No persistent source registration or audit change was made. Windows reported 2026-12-19T23:26:38.0924511Z. The already running desktop offered Refresh and showed the same identity and instant, with ingested time 23:26:38.093Z. The independent collector observed exactly one such row after reaching recording. This single observation does not establish a latency distribution. No further test events are needed to replay the automated checks.

## Reliability pass · 2026-12-20

See [performance measurements and reproduction steps](PERFORMANCE.md). The original validation below describes the first M1 build. To repeat all release tests except the 365-second sampler, build the frontend and run the following from the repository root.

```powershell
npm.cmd run build
cargo test --manifest-path src-tauri/Cargo.toml --bin what-happened --release --features custom-protocol -- --include-ignored --skip profile_collector --nocapture
```

The default suite skips all real-log reads, the 100k benchmark and the long-running sampler. The crash test uses a subprocess with its own temporary SQLite database. The tests never write Windows log entries.

## Original M1 validation · 2026-12-20

Windows x64 build 26300, WebView2 159.0.4402.55, Node 22.20.0, npm 10.9.3, Rust 1.100.1 GNU and WinLibs GCC 16.2.0. No elevation or channel settings changes. npm 10 failed to resolve the initial dependency tree (edgesOut). npm 11 generated the lockfile, then npm 10 ci succeeded.

- npm ci, npm run typecheck, npm run lint, npm run test and npm run build passed. Five frontend tests passed under local time and with TZ=America/New_York. Includes explicit fixtures, filtering, selection, load failure, startup refresh, paging and calendar boundaries.
- cargo fmt -- --check and cargo clippy --all-targets -- -D warnings passed from src-tauri. Run the full Windows suite from the root with `cargo test --manifest-path src-tauri/Cargo.toml -- --include-ignored --nocapture`. Ten tests passed including two opt-in tests that read local logs into memory. The opt-in tests expect at least two selected System records and one Application record in 24 hours. An empty channel is legitimate. No test creates or deletes a Windows event.
- Native subscription test read 36 System and 2 Application entries. Opening again from bookmarks showed 36 and 2. A separate one-record test budget forced initial_limit after restart and verified strict reseeding. Filter-version reset, rollback and retention use temporary or in-memory databases. Access-denied code mapping and partial status are tested synthetically.
- npm run tauri -- build --debug --no-bundle passed with a GNU duplicate manifest linker warning. Removing Tauri's manifest caused STATUS_ENTRYPOINT_NOT_FOUND during an experiment. The standard manifest was restored and the suite and desktop were rerun successfully.
- Desktop WebView showed recording, 25 records for today, detail and correct timestamp, provider and event ID compared with Get-WinEvent. After close and relaunch it showed 25 records and the same ingestion time for the inspected record. Nearby events narrowed the view to two. Initial empty-read race found in the first run was addressed and covered in the UI tests.
- Pending acceptance includes observing a new live matching event and one written during downtime, checking both against Event Viewer, access denial under actual restricted permissions, interrupted shutdown under load, performance and disk measurements, MSVC and Windows 10. No event was injected into the user's logs.

## Portable checks
Scripts are in package.json. Use project-supported commands and record actual results:
- npm ci (after lockfile exists; npm install for initial scaffold)
- npm run typecheck
- npm run lint
- npm run test (noninteractive)
- npm run build
- cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
- cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings (where platform dependencies permit)
- cargo test --manifest-path src-tauri/Cargo.toml

If Tauri cannot compile on the host, isolate portable Rust core tests or run them on an appropriate target; don't claim the desktop app compiled. Run native Rust checks on Windows as soon as possible. Don't bypass lint/typecheck by weakening rules or blanket suppression. A frontend build alone is not a native app test.

## Automated cases
Use sanitized fixture XML or constructed inputs, temporary SQLite databases, deterministic clocks and explicitly synthetic data. Never copy private logs into repo.
- Parse valid event XML, namespaces, missing optional fields, malformed/oversize payload; unknown level/provider; affected process vs publisher PID; source timestamp with fractional seconds.
- Same numeric event ID under different providers/channels -> not treated as identical or same meaning.
- Idempotent migrations; reopen database; event remains after restart.
- Duplicate replay does not add rows, two records with same millisecond paginate stably, log reset/record-ID reuse with different source time does not dedup incorrectly.
- Parameterized filters, escaped wildcard search, from/to boundary, empty results, limit validation, local day calculation (include timezone change cases).
- Commit failure must not persist/advance checkpoint; transaction rollback; checkpoint resume logic and stale checkpoint gap behavior.
- Queue/backpressure/cancel paths; source failure reports degraded/unavailable state; no silently fabricated data.
- Retention by both age and maximum count; no external files touched.
- Frontend fixture contract, loading/empty/error/coverage states, filters and selection; persistent demo label.
- Later incident tests: positive corroborated matches vs unrelated events in same window, unknown identities, contradictory signals, late events, stale evidence.

## M1 Windows manual smoke (non-admin)
Run in a clean dedicated test account or test machine when practical. First follow README prerequisites.
1. Start app from clean app-owned database; ensure source state is factual and startup does not prompt for elevation. Compare selected records from System/Application with Event Viewer using channel/provider/record ID/source time; note omitted records due to filtering.
2. Generate a harmless matching event in a test environment (e.g. Windows-supported Application test event creation if permitted), or wait for a known benign matching entry; no forced crashes, disabling protection, physical damage, or OS-setting changes needed. Record expected source ID/time; confirm it appears live and details match. If creating an event needs elevation, skip creation or use an existing event; do not elevate the app.
3. Filter by range/severity/category/search; verify ordering and count with actual stored interval. Check date boundaries and same-time ordering.
4. Close app; let Windows run; reopen; check existing events retained and new available matching events caught up subject to limits. Compare duplicates by source identity and original timestamp.
5. Simulate collector access denial/stale checkpoint in a test fixture or controlled test harness; no log clearing or policy edits on a user's workstation. Ensure visible coverage degradation/gap.
6. Exercise app shutdown with queued items; re-open after clean exit and controlled app termination in test environment. Verify no corrupt DB/false claims.
7. Check idle resource usage with app open. Document Windows version, hardware, window state, duration, app working set (including WebView2 processes), CPU average and DB/WAL growth. Don't hardcode claimed performance.

## Initial performance targets (unmeasured engineering goals)
- After initial catch-up, low idle CPU (aim below 1% averaged across 5 minutes on a representative PC, measuring recorder and UI separately where possible).
- Bounded queues and retained data; no high-frequency UI refresh, no full database transfer.
- Search/filter on 100k seeded records should feel responsive (aim P95 backend page query <150 ms on a representative SSD machine; report observed values).
- No strict RAM claim: WebView2 cost depends on runtime/hardware. Measure and compare baseline rather than inventing a number.

## Acceptance report format
- Platform + versions tested.
- Automated commands: actual pass/fail/blocked, reason.
- Native tests: evidence + skipped checks.
- Known gaps: source coverage, permissions, performance targets not measured, UI refs pending.
- Next milestone: only after M1 acceptance is adequately verified.
