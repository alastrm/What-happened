# Milestones

Complete in sequence; do not implement future milestones automatically. A checked box means implemented and verified with evidence, not merely scaffolded.

## M1 — Real, searchable event history (first Codex task)
- [x] Inspect environment and initialize or adapt Tauri 2 + React + TypeScript scaffold; configure app ID, local assets, strict types, dev/build commands.
- [x] Domain types, versioned migrations, SQLite repository, bounded queries, retention and dedup tests.
- [x] Windows Event Log System/Application native collector, bounded first catch-up, live ingestion, checkpoints, source-level errors and gaps.
- [x] Normalize event metadata conservatively; provider-aware mapping where verified, truthful generic fallback otherwise.
- [x] Rust IPC + typed UI adapter, summary, timeline, event detail, filters, pagination, health indicators.
- [x] Separate explicit fixture mode for frontend/portable tests; no silent fallback in native mode.
- [x] Add testing documentation, run available checks; perform real Windows smoke and restart/resume tests or mark them still required.
- [x] Record development commands, known limitations and actual tested platforms in README.

2026-12-24 · Native imports, a live Application warning compared against Windows, strict resume, limit gaps, app restart, event details and nearby filtering verified on Windows build 26300. See [validation notes](TESTING.md) and [performance results](PERFORMANCE.md). Reliability follow-up remains open for WebView2 network activity, total working set, real restricted-permission testing and MSVC validation. M2 verification is tracked below.

Exit condition: on Windows, normal user can run the app, see actual selected Windows log entries, observe a new matching entry after start, filter/select it, close/reopen and see retained, nonduplicated records. Prove source health, permissions and retention behavior. If current runner is not Windows, complete portable implementation/tests but leave Windows acceptance unchecked.

## M2 — Background + devices/audio
- [x] Tray, single-instance behavior, close-to-background and explicit recording state. Same-PID reopening and explicit Quit verified. Shell tray menu clicks remain in the Windows checklist.
- [x] User opt-in autostart, durable pause/resume and visible intentional gaps. Registry round trip and background launch verified.
- [ ] Native device attach/remove with bounded identity metadata.
- [ ] Audio endpoint and default route changes.
- [ ] Validate identity matching and standard-user operation on physical Windows hardware.

Exit: plug/unplug a harmless USB device and change output endpoint; events persist with real IDs where available. Closing to tray records; Quit stops; second launch doesn't double collectors.

M2 implements USB and Core Audio notifications. Real default output changes were captured in the background and the USB instance ID/name lookup passed. Full hardware acceptance remains open for USB hotplug, default input changes and audio availability/removal. See [M2 Windows smoke](TESTING.md#m2-windows-smoke) and [resource measurements](PERFORMANCE.md).

## M3 — Processes, network, performance
- [ ] Choose and validate standard-user process lifecycle approach; distinguish exit from crash.
- [ ] Interface/connectivity transitions.
- [ ] Low-overhead anomaly sampler, hysteresis/cooldown and configurable thresholds later; don't persist each sample.
- [ ] Controlled test cases and resource measurements; identify unobservable signals and gaps.

Exit: controlled native events show accurate timestamps, no false claims, bounded storage/CPU/memory.

## M4 — Evidence-backed incidents
- [ ] Versioned rule engine; immutable input facts and deterministic incident fingerprints.
- [ ] Incident schema with evidence links, confidence labels, contradictory/missing-evidence handling.
- [ ] Timeline incident view and recurrence counts for documented fingerprints.
- [ ] Tests for genuine match, mere coincidence, out-of-order events, missing identity and gaps.

Exit: events can be linked to transparent possible explanations; uncertain cases are left uncertain.

## M5 — Export, polish and release
- [x] Reference-driven [event explorer](UI.md) and English/Russian settings brought forward at owner request. M3 scope unchanged.
- [ ] Local settings: retention, pause, clear history confirmation, redacted export preview and explicit destination.
- [ ] JSON/CSV diagnostic export for selected interval; no raw/secrets by default; inspect before sharing.
- [ ] Windows 10/11 build matrix/manual checks as available; package installer, verify updater/ signing requirements separately. No remote update check by default.
- [ ] Performance profiling, release README/screenshots, privacy statement; choose license with owner.
- [ ] Prepare GitHub release only when asked.

## Development priorities
Working end-to-end software beats a broad prototype. Prefer fixing collection integrity before adding sources. No speculative infra (HTTP server, account system, service, message bus, cloud).
