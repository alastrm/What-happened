# Validation and acceptance

## M2 Windows smoke

1. Build the release from README and open the window. Verify four source states in Source coverage, including USB and Core Audio. A source marked recording has registered successfully. Verify delivery separately.
2. Close the window. Measure the existing PID and its WebView2 children after settling. Use the tray's Open action and confirm that the PID and history remain. Launch the executable again and confirm only one recorder. Quit using the tray and verify exit.
3. Plug in and unplug a harmless USB peripheral with the window closed. Open history and filter Devices. Compare the two transitions and the reported names and identifiers. An interface may be the only identifier on removal.
4. Change the default playback and recording endpoints where alternatives exist. Restore the originals. Filter Audio and compare the direction, role and previous/current endpoints. Availability and removal are separate from route changes.
5. Pause and repeat an available physical change. Resume and verify a timed gap and no corresponding paused notification. Quit while paused and restart to verify the durable pause state. Normal startup can backfill Windows logs outside an intentional pause.
6. Confirm Start with Windows is unchecked on a fresh user profile. Enable and disable it in the tray and check the What Happened entry in HKCU\Software\Microsoft\Windows\CurrentVersion\Run. Leave the original preference in place. Starting the release with --background exercises the exact configured arguments without signing out.
7. Run the sampler in tools/measure_idle.py against the release PID for both window states. Record duration, working set and unique memory, CPU denominator, and WebView2 process count. Report Resource Monitor or OS sampling limitations.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --bin what-happened windows_native_registration -- --ignored --nocapture
```

This opt-in test registers actual PnP and Core Audio subscriptions. Automated migration, persistence and deduplication tests use isolated databases or constructed notifications. Hardware transitions are verified independently.

### M2 results on Windows build 26300

Standard-user token, Rust GNU 1.100.1 and WebView2 159.0.4402.78. Formatting, Clippy with warnings denied, TypeScript check, ESLint, six Vitest tests and the desktop release build passed. The default Rust suite passed 16 tests. The six opt-in `windows_` tests passed, including the temporary autostart registry round trip, native USB and audio registration, a USB instance ID and name lookup on an existing interface, Event Log high-water resume and preserved M1 replay without duplicates (17 System and 2 Application rows). The USB callback's physical arrival and removal still require a free peripheral. No USB device or Windows log entry was fabricated.

- A release launch with --background had no WebView2 children. Two real Windows playback changes (headphones to speakers and back) produced six rows with one change per Windows role and named previous/current endpoints. The original output was restored. Input changes and physical audio removal remain to be exercised.
- A second launch exited successfully and opened the history in the original PID. The release UI displayed the persisted audio details and recording status. Pause survived explicit Quit and relaunch. Resume returned to recording and persisted four bounded gap rows. The eight-cycle worker restart test also passed, with clean SQLite integrity checks.
- Closing the visible window left recording active in the same process and released all six WebView2 processes. A subsequent launch rebuilt the window on that same PID and showed the recorded audio events and pause gaps. The window's Quit action stopped the process. See [idle samples](PERFORMANCE.md#m2-background-monitoring--2026-12-26).
- The existing user's autostart remained disabled. The registry test uses a temporary entry and removes it. The release --background launch exercises the startup argument. A real sign-out/sign-in cycle and the shell notification-area menu clicks remain manual checks.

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

## Explorer and language checks

1. Start the fixture and check the permanent demo label. Open an event and confirm its highlighted interval. Change language in Settings, close the dialog, reload and confirm the preference. Check category and severity, empty results, invalid local time ranges, clear and cursor navigation.
2. Test both languages at 1440, 1140 and 720 logical pixels wide. Focus the inspector divider and use Left and Right, then test dragging. Escape dismisses details. Unknown source fields should have a localized fallback. Check technical names and UTC text against the source.
3. On Windows verify that the first desktop start follows the current Windows display language (English fallback). Switch language, inspect the tray, close and reopen the window and restart the process. Check that pause and resume labels follow actual recording state. Verify the read-only history and the absence of demo rows.
4. Run the 100k benchmark in PERFORMANCE.md separately from compilation. It verifies that the histogram sums to 100,000 across pages. Check the filtered aggregate separately with the Rust histogram test.

Browser verification used Chrome with the labeled fixture. Captures at 1440 × 900 are in [the UI guide](UI.md). The browser exercise switched languages, resized the inspector by keyboard, reloaded with Russian selected, filtered System and rejected a reversed interval. Frontend typecheck, lint, build and eight Vitest cases passed. No screenshot uses personal history.

On Windows build 26300 the expanded Rust test run passed 24 cases, including native USB and audio registration, Event Log resume, worker restart and recovery. The 100k release test passed separately. The long sampler and autostart registry round trip were skipped for this UI pass. Rust formatting and Clippy with warnings denied passed. Windows release smoke checks before and after the final histogram optimization showed Russian from the Windows preference, the recording state, event distribution, stored timeline and Settings. Quit stopped the process. Desktop language switching and native tray translations still need interactive confirmation. No physical device transitions were generated.
