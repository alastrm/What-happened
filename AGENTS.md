# Repository instructions

## Objective
Build What Happened?, a Windows-native, local-first diagnostic event history. Favor correctness, trustworthy evidence, low overhead and simple maintainable code over breadth.

## Required context
Before changing code, read README.md, docs/PRODUCT.md, docs/ARCHITECTURE.md, docs/EVENT_MODEL.md, docs/UI.md, docs/ROADMAP.md and docs/TESTING.md. Use docs/SOURCES.md to validate API details. If the user's current request conflicts with a document, follow the user and update the affected documents.

## Work protocol
- Inspect the existing repository, git status, toolchain and platform first. Do not overwrite files or discard user work. Do not assume this is an empty repo.
- Briefly state a milestone plan; implement the requested milestone end-to-end, not all future roadmap items.
- Keep dependencies minimal, stable and compatible; verify real packages/features and official API signatures. Commit lockfiles, not build outputs or generated local databases.
- Use idiomatic Rust, strict TypeScript, focused modules, descriptive names and structured errors. Avoid unnecessary framework layers or dependency injection machinery.
- Make Tauri Rust the only owner of Windows collectors, SQLite and file operations. React uses a narrow, typed IPC adapter. Never provide a generic shell, SQL or filesystem command to the webview.
- Restrict Windows-specific code to `#[cfg(target_os = "windows")]` or equivalent platform modules. Keep normalization, repository and correlation logic independently testable. Non-Windows / browser preview is an explicitly labeled fixture mode only.
- Do not silently replace native implementation with demo data, polling PowerShell, fabricated events, mocked APIs presented as real, or simulated success.
- No admin elevation by default; do not modify Windows audit policy, enable hidden channels, disable protections, install a service or request extra privileges without user approval.
- No telemetry, cloud, secret collection, screen capture, keylogging, packet content, command line arguments or personal file content. Never add remote scripts, remote fonts, outbound analytics or a network-dependent UI.
- Scope data retention and memory. Parameterize SQL, enforce input and payload limits, handle untrusted Windows event XML safely, never render raw content as HTML. Use safe resource lifetime/RAII for native handles; explain small unsafe FFI blocks.
- Use UTC for storage, local time for display. Preserve source and ingestion timestamps. Do not call a temporal coincidence a cause.
- Preserve reviewability: one coherent change per milestone; add tests for new behavior and bug fixes. Run applicable fmt/lint/typecheck/build/tests, and report exactly what passed, failed or could not run. Do not claim Windows integration works without Windows test evidence.
- Update docs/ROADMAP.md checklist and docs/DECISIONS.md when scope, architecture, schema or behavior changes. Keep README run instructions current once the scaffold exists.
- Do not publish, push, choose a license, initialize unrelated services or sign installers unless asked.

## Frontend
Frontend references are intentionally pending. For now create a neutral, accessible, functional desktop shell supporting the required user flows. No final branding, polished redesign, decorative charts, fake dashboard or pixel-perfect imitation of proprietary software. Keep styles and UI components easy to replace later.

## Completion
Return a concise implementation report: files changed, real functionality vs fixtures, commands run and outcomes, Windows manual checks still needed, limitations and proposed next step. When blocked by missing Windows runtime/toolchain, implement portable pieces and explain exactly how to test the native path; do not pretend a skipped test passed.
