# First Codex task

You are the implementation engineer for What Happened?, a local-first Windows diagnostic history application.

Read AGENTS.md first, then README.md and all files under docs/. Inspect the repository, git status, platform and installed toolchain before editing. Treat the documents as the source of product requirements unless my current instructions override them.

Implement only **M1 — Real, searchable event history**, as an end-to-end vertical slice. Use Tauri 2 + Rust + React/TypeScript/Vite + SQLite. Build the real native Windows Event Log collector for System and Application, bounded recent-history collection and live recording, normalized events with provenance, resumable checkpoints, explicit collection gaps, migrations/retention, typed IPC, and a functional searchable, filterable timeline with event/source details and recording status. Use verified APIs and minimal dependencies.

Do not implement ETW, USB/audio notification collectors, continuous performance sampling, incident inference, cloud, accounts, Windows services, or final visual design in this task. UI references will be supplied later. Make the UI clean and neutral, accessible, functional and easy to restyle. Never invent live events or hide a broken collector behind a demo dashboard.

If the current environment is not Windows, implement the Windows-specific code behind appropriate target guards and the portable logic with tests. An explicitly labeled, separate fixture mode may support frontend development. Keep native verification marked pending until actually tested on Windows. Do not fake success, elevate privileges, modify audit policy or publish anywhere.

Work in small verifiable steps:
1. Inspect existing files and environment; give a concise implementation plan.
2. Scaffold/adapt the application without deleting existing work.
3. Implement the domain, storage, collector and reliable checkpoint/error behavior.
4. Implement typed IPC, timeline/filter/detail and real status. Use fixture mode only explicitly.
5. Add tests, run available format/lint/typecheck/test/build checks; fix failures.
6. Update README with exact run commands and platform prerequisites, docs/ROADMAP.md/checklist and docs/DECISIONS.md as needed.

Continue through implementation rather than stopping with another proposal. If blocked by the environment, finish safe independent pieces and list the exact Windows checks needed. Ask before making materially different scope/design decisions, elevating privileges or changing external system state.

Finish with a concise report in Russian: what works, files changed, real vs fixture functionality, exact verification commands/results, native Windows smoke tests still pending, limitations and the next step.
