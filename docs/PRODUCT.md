# Product specification

## Problem / value proposition
After an unexpected freeze, disappearing sound, crash, USB disconnect or network outage, users rarely have a coherent record of surrounding Windows activity. Event Viewer is useful but technical and fragmented. What Happened? makes notable events searchable, chronological and understandable.

It is a diagnostic history, not Task Manager, live profiling, antivirus, EDR, remote administration or an automatic repair tool. It should not promise to identify every cause or record everything.

## Target
Windows 10/11 desktop x64, per-user local application. Standard-user operation is the default. First validate on an available supported Windows configuration; Windows 10 editions and legacy compatibility must be tested rather than assumed.
Audience: curious PC users, developers, gamers, support technicians.

## Core questions
- What happened, when, and how severe was it?
- Which source, process or device was involved, if known?
- What happened shortly before and afterward?
- Has the same issue occurred before?
- What explanations are supported by evidence, and what remains unknown?

## MVP M1 (first implementation)
- Collect selected Windows Event Log entries from System and Application using native Windows APIs.
- Persist normalized records, provenance, ingestion time and resumable collector state in SQLite.
- Read recent events with deterministic pagination, date/time range, category/severity and text filters.
- Show a timeline with event details, source/provider/channel/event ID, actual recording state, and explicit missing/unavailable data.
- Import up to the previous 24 hours on first start, subject to documented bounds; then watch for live events while the app is running.
- Render a usable neutral desktop shell, with explicitly marked fixture preview on non-Windows if necessary.
- No incident inference, native device/audio performance monitoring or installer requirement in M1. The architecture permits them later.

## Categories and staged capabilities

| Category | Events / signal | Stage |
|---|---|---|
| System | Windows errors/warnings, critical records, selected restart/sleep/wake evidence | M1 |
| Applications | Windows-reported crash/hang records; later process start/exit | M1 (selected logs), M3 (lifecycle) |
| Devices | Native attach/remove and errors, identity if available | M2 |
| Audio | Endpoint add/remove, default device changes | M2 |
| Network | Connectivity/interface state changes, not traffic contents | M3 |
| Performance | Sustained CPU/memory/disk anomalies, not all samples | M3 |

Unimplemented categories are not reported as successfully monitored. A log record may fall back to System or Applications when its semantics are unknown. Category is not evidence that a specialized collector exists.

## User flows
1. Open the app and inspect recorder health and recent events.
2. Find a time interval when a symptom occurred.
3. Select an event and inspect source facts and nearby timeline.
4. Filter by severity/category or search a known process/provider.
5. Later: inspect an incident and see the specific evidence and uncertainty.
6. Later: export a selected, redacted diagnostic interval after preview and consent.

## Product invariants
- Real records are never mixed with demo fixtures; fixtures have their own DB/preview mode.
- No events is different from not recording, unavailable source, a gap or an unsupported feature.
- If an event was written after the actual symptom, display the source timestamp accurately and don't invent an earlier timestamp.
- Severity refers to the source event's reported level or a documented rule; it does not by itself imply risk to the computer.
- Explain uncertainty explicitly. Simultaneous events aren't necessarily related.
- Do not identify unknown process/device or label arbitrary event IDs as reliable cause.
- All UI content works offline; stored history is local. No mandatory AI.

## Non-goals for v0
Continuous high-frequency performance graphs; screen/input monitoring; network packet sniffing; remote agents; privileged Windows service; driver installation; custom event tracing infrastructure; automated fixes; public dashboards; user accounts or cloud synchronization.
