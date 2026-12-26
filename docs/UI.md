# Functional frontend brief (visual references pending)

This is a desktop utility, not a marketing website or mobile dashboard. The final design will be specified separately after reference selection. M1 needs an uncomplicated, readable, keyboard-accessible interface.

## Screens and flows
Single main investigation window. Avoid implementing elaborate navigation for empty future sections.

- Header / status: What Happened?, actual recording status (Recording / Starting / Paused / Degraded / Unavailable / Stopped), mode, last successful update, and access to details on partial coverage.
- Summary: Events, Warnings, Errors, Critical for the selected or explicitly labeled "Today" range. Optional compact; not mandatory giant cards. Values come from the same backend filter/range semantics as labeled.
- Timeline: default today (local midnight to next midnight), most recent first, stable timestamps, category + factual title, severity and provider/process/detail when useful. Show date separators and local time with seconds. Keep accessible contrast; severity not indicated by color alone.
- Filters: date/time range, category, severity, search, clear filters. Only offer implemented or actually populated categories; explain scope. Debounce search if needed. Fetch pages from Rust, do not download the complete history.
- Event details: selecting a row opens an adjacent panel or inline detail, showing precise local timestamp (optionally UTC), provider, channel, event ID, source, reported severity, process/device when actually known, safe metadata, and nearby records via a time window. Facts first, no fake advice. Missing fields display as unknown or are omitted.
- Source status / coverage: list active collector health and discovered gaps. Distinguish an empty filtered timeline from no stored data, source unavailable, storage error, loading, and demo mode. Offer a real retry where appropriate; do not provide inert controls.
- Future: incidents, settings/tray controls, export. Do not put nonfunctional buttons or fake incident cards in the initial shell.

## Functional states
Loading without flicker; real empty; no filter results; permission/unavailable error; stale bookmark or gap warning; degraded capture; write error; fixture preview. The fixture mode has a persistent visible "Demo / sample events — not your PC" marker. Native live mode never silently falls back to fixture samples.

## Interaction
- Desktop-first and resizable, usable at narrow desktop window sizes; vertical scrolling with keyboard and focus management.
- Selecting a later event shouldn't discard current filters. New events should not unexpectedly yank a user inspecting old history; offer update/refresh indication or preserve scroll.
- Times displayed in local time with date and timezone context when investigating; no guessed actual incident time.
- All control labels and actions documented in English initially; maintain straightforward wording. UI locale can be revisited.
- Inputs and event strings are plain text, never raw HTML. Use accessible labels, visible focus, and sensible error messages.

## Visual direction
Pending owner-provided/selected references. Use neutral temporary theme tokens (surface, border, text, muted, severity, accent, spacing) as changeable CSS variables. No brand imitation, UI copy of another app, excessive decorative gradients or charts. Avoid placeholder content that looks live. Final visual design is not a prerequisite to implement the data flow and test it.
