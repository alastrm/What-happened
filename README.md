# What Happened?

Local, searchable history of selected Windows Event Log records, USB connections and Windows audio endpoint changes. Close the window to release the interface and keep recording from the notification area. Use What Happened? in the tray to Open, Pause or Resume, or Quit.

## Run on Windows x64

Use Node 22.12+ with npm, Rust stable with rustfmt and clippy, WebView2 Runtime and Microsoft C++ Build Tools with Desktop development with C++ and Windows SDK. MSVC is the intended build target. See [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

From the repository root in PowerShell, run as a standard user.

```powershell
npm.cmd ci
npm.cmd run tauri -- dev
```

Build a release executable with embedded frontend assets, without an installer. Add --debug for the debug profile and use the debug output directory.

```powershell
npm.cmd run tauri -- build --no-bundle
.\src-tauri\target\release\what-happened.exe
```

Keep WebView2Loader.dll next to the executable if generated. A second launch activates the existing instance. Development and packaged desktop runs share the same per-user history. The executable requires no development server.

For the local GNU validation environment only, if the ignored .tools directory is present, use this process-local setup before the commands above. It makes no persistent PATH changes.

```powershell
$env:RUSTUP_HOME = "$PWD\.tools\rustup"
$env:CARGO_HOME = "$PWD\.tools\cargo"
$env:Path = "$env:CARGO_HOME\bin;$PWD\.tools\mingw64\bin;$env:Path"
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_DEV_INCREMENTAL = 'false'
```

For browser development, `npm run fixture` starts a labeled sample preview on localhost port 1420. It uses only in-memory synthetic rows. Normal browser mode does not read the PC. The desktop never switches to samples on error.

## Background recording

**Start with Windows** in the tray is off by default. Enabling it registers this executable for the current Windows user and starts it in the tray at sign-in. Disable it before moving the executable. Development and release use the same application identity.

Pausing stops all four sources and survives Quit and relaunch. Resume saves a visible gap and establishes a new Event Log boundary. USB and audio changes are collected as Windows reports them while recording. Their history cannot be recovered after a pause or while the app is stopped.

## Investigate

Open **Source coverage** for per-channel status, last successful connection or write, and gaps detected in the selected interval. Timeline defaults to today in local time. Use the date button for a start and exclusive end. Category and severity apply immediately. Press Enter for provider, stored title or event ID search. The histogram follows the applied filters across all pages. Counts cover the entire applied date range. Select an event for UTC and local times, source identity and a nearby time window. **Refresh** loads the newest page after changes.

Select **Settings → Language** or **Настройки → Язык** in the sidebar for English or Russian. The initial desktop language follows Windows, with English fallback. The setting also controls the tray. See the [explorer guide and screenshots](docs/UI.md).

- System and Application levels 1–3, plus four selected System lifecycle entries. USB uses Windows USB device-interface notifications. Core Audio tracks endpoints and default input/output by Windows role. Windows may report separate roles for one switch.
- Device names and identifiers are best effort and stored locally. Disconnects may only have an interface identifier if Windows no longer exposes the device properties.
- First connection or reset reads up to 24 hours, oldest match first, capped at 2,500 per channel. A limit gap means newer entries may have been skipped. Subsequent runs resume from committed bookmarks when available.
- The history lives in `%LOCALAPPDATA%\local.whathappened.desktop\history.sqlite3`, including adjacent SQLite WAL files. Data is local and unencrypted. Treat it as private. Event time retention is 30 days or 100,000 rows, cleaned periodically. No raw event XML, localized message body or command line is retained.
- The UI uses bundled assets and local IPC. WebView2 runs InPrivate and receives a low-memory hint while the window is unfocused. It can still create local runtime files and external connections. These were observed even with a blank page. Do not rely on this build for strict network isolation. See [network and memory evidence](docs/PERFORMANCE.md).
- Tested on Windows build 26300 x64 with Rust GNU 1.100.1, Node 22.20.0 and WebView2 159. The local GNU release build linked without duplicate manifest warnings. MSVC and Windows 10 verification remain pending. See [test evidence](docs/TESTING.md) and [performance measurements](docs/PERFORMANCE.md).

Read [AGENTS.md](AGENTS.md), [product scope](docs/PRODUCT.md), [architecture](docs/ARCHITECTURE.md), [event model](docs/EVENT_MODEL.md), [UI brief](docs/UI.md) and [roadmap](docs/ROADMAP.md) before changes. No project license has been selected.
