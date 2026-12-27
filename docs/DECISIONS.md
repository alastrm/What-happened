# Decision log

Record changes below instead of silently drifting from the user request.

| ID | Decision | Rationale / status |
|---|---|---|
| D001 | Tauri 2 + React/TS + Rust + SQLite | Original product stack; Rust owns native integration and storage. |
| D002 | Single desktop process first | Simpler lifecycle; no privileged Windows service in M1. Tray and autostart staged for M2. |
| D003 | Event Log native first | Good initial signal coverage without ETW complexity; provider-aware classification and honest limits. |
| D004 | Start with System/Application warnings, errors, critical; reviewed informational allowlist | Useful signal-to-noise tradeoff; full process/device monitoring deferred. |
| D005 | Per-channel bookmark, atomic event persistence + checkpoint | Durable replay, deduplication and explicit capture gaps. |
| D006 | 24h first catch-up, max 5k entries; 30-day / 100k row retention | Provisional bounds chosen for MVP; tune with tests and actual user requirements. |
| D007 | No external LLM/telemetry/account | Local-first design; incident explanations use deterministic evidence-backed rules. |
| D008 | English UI/coding artifacts, Russian task conversation | Engineering default for possible open-source repo; owner can revise. |
| D009 | Neutral functional UI, references deferred | Explicit owner request to handle frontend references later. |
| D010 | No license selected, no publication | Owner approval required before making commitments or publishing. |
| D011 | SQLite UTC instants + source-native identity, paginated IPC | Correct history and bounded frontend memory. |
| D012 | Native USB/audio and incidents after initial vertical slice | Prevents scope creep and fake functionality. |
| D013 | 2026-12-20 · Alternate bounded native pulls and SQLite writes on one worker | Avoid an extra queue, retain replay at the source. One blocking call can briefly delay either channel. |
| D014 | 2026-12-20 · Fixed 2,500 first-import budget per channel | Fair 5,000 total ceiling. Persist remaining budget across interruptions and explicitly report skipped tail on reseed. |
| D015 | 2026-12-20 · Schema 1 stores full UTC text plus numeric timeline keys | Preserve fractional identity and stable cursor semantics. Keep only System metadata to avoid sensitive message bodies. |
| D016 | 2026-12-20 · GNU used for local Windows validation | MSVC and the SDK were unavailable. The intended MSVC release target stays unchanged. |
| D017 | 2026-12-20 · Wait on native signals and notify UI of health changes | Remove 350 ms idle wakeups and five-second status renders. Retain retry deadlines, shutdown cancellation and a one-minute UI watchdog. |
| D018 | 2026-12-20 · Seek from cursor time, use indexed counts and bounded mapped readers | Measured 100k performance missed the target for empty text results and summaries. Reuse existing indexes and schema. Revisit search only with further workload evidence. |
| D019 | 2026-12-20 · Keep the Tauri manifest and omit redundant native GNU endfile injection | GCC 16.2 emitted two manifests. Keep Common Controls v6 and avoid global compiler modifications. |
| D020 | 2026-12-24 · Restrict web content to the local document and IPC, use InPrivate and pass no extra browser switches | Keep runtime protections. Distinguish app content from WebView2 background connections with a blank control. Avoid global policies or unsupported browser flags. |
| D021 | 2026-12-24 · Use the WebView2 low memory hint while unfocused | Reduce inactive working set without suspending the UI or interrupting recording. Report unique and summed resident memory separately. |
| D022 | M2 destroys its window on close and retains the tray and writer | Open or a second launch creates a fresh WebView. Tauri single-instance and autostart plugins keep process and sign-in behavior within Windows user scope. |
| D023 | SQLite schema 2 persists recorder pause and resume boundaries | Save a timed gap for each source. Resume uses current Event Log high-water bookmarks and a timestamp cutoff. If a boundary is unavailable, start that channel with future events and disclose the gap. |
| D024 | PnP and Core Audio callbacks feed a 256-notice queue | Keep work off callback threads. Resolve only notified identities, batch writes, and show overflow as a coverage gap. Default routes are tracked independently by direction and Windows role. |
| D025 | Owner-selected dark log explorer and English/Russian UI supersede D008–009 | Keep the original source evidence. Persist one language preference in Rust for the tray and temporary WebView. |
| D026 | Aggregate 96 severity buckets with the same predicates as the timeline | Bound IPC payload and avoid loading all events. Keep M1 range totals and skip histogram reads on forward pagination. |

Amend with date, rationale, considered alternatives and user decision if relevant. Defaults above are design choices, not measured implementation facts.
