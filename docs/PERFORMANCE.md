# M1 reliability and performance

## Explorer queries · 2026-12-27

Windows x64 build 26300, GNU release with custom-protocol. The isolated 100,000-event WAL file occupied 60,436,480 bytes after checkpointing. The harness below checks every ID over 2,000 pages and verifies a histogram total of 100,000. Each standalone case has 50 reads. Results exclude IPC, layout and concurrent UI reads.

| Read | Median ms | P95 ms |
|---|---:|---:|
| All pages | 2.490 | 3.506 |
| Last 100 pages | 2.394 | 2.837 |
| First page | 2.304 | 3.598 |
| Rare severity | 2.571 | 2.846 |
| Category | 2.234 | 2.522 |
| Provider | 5.286 | 5.608 |
| No text match | 127.160 | 146.822 |
| Summary | 24.272 | 29.792 |
| Histogram | 20.121 | 22.677 |

The original full-range GROUP BY histogram reached 869.826 ms P95 during concurrent compilation. A separate run without compilation measured 173.728 ms. The final default path reuses one prepared count statement over at most 480 disjoint severity/time ranges on the existing covering index. No new writes or indexes. Category and text histogram filters still use grouped reads, with no separate latency claim. The no-match search remains near 150 ms. A concurrent write can affect individual counts before manual refresh. No new idle CPU or memory sample was taken for this UI change.

## M2 background monitoring · 2026-12-26

Windows build 26300 x64, Intel i5-13450HX with 16 logical processors, WebView2 159.0.4402.78, standard-user GNU release. The sampler followed the same desktop PID before and after closing the window. CPU values below use percentage of total machine capacity and sampled process CPU deltas. RSS is the summed working set. Unique is resident memory not shared with other processes.

In the 60.08-second window-open interval, ending with the window minimized, CPU was 0.275% for the whole process tree and 0.023% for the Rust host. Average RSS was 354.17 MiB, including 319.34 MiB across six WebView2 processes. Total unique resident memory averaged 81.82 MiB. Database and WAL sizes stayed fixed at 176,128 and 20,632 bytes. The Rust host had no observed external connection. WebView2 retained external port 443 connections in all 13 snapshots. The minutes sampled here do not characterize peak memory under sustained event load.

Closing the window retained the recorder PID. All six previously observed WebView2 processes exited and no children remained. Starting with --background also created no WebView2 processes. See [M2 smoke results](TESTING.md#m2-results-on-windows-build-26300) for real audio and pause/resume evidence.

The same process sampled for 60.02 seconds after close used 35.40 MiB average RSS, 4.82 MiB unique resident memory and 6.64 MiB private committed memory. No CPU increment was measurable and none of the 13 samples had a WebView2 process or an external TCP connection. The database, WAL and data directory sizes stayed fixed. The post-close working set exceeded the 30 MiB goal.

A fresh --background launch averaged 21.41 MiB RSS, 2.57 MiB unique resident memory and 3.43 MiB private commit over 30.02 seconds. It met the 10–30 MiB working-set range. Seven samples showed no WebView2 processes or external TCP connections, CPU stayed below the measurement resolution, and the database and empty WAL did not grow.

## WebView2 follow-up · 2026-12-24

The repeat run was shortened on request. A separate 20-second interval after warm-up provided five samples, not a completed five-minute comparison. The collector averaged 12.23 MiB RSS and no measurable CPU. Desktop CPU averaged 0.0243% of the machine. Combined RSS fell from 365.96 to 99.86 MiB (mean 145.22, including 100.70 WebView2). At 60 seconds in the parent run it was still 365.96 MiB. Focus was uncontrolled. This transition is consistent with working-set trimming, not proof of sustained usage under 150 MiB or of leak freedom. Average unique memory was 31.50 MiB and private commit 271.18 MiB. DB/WAL stayed at 69,632/148,352 bytes. Directory size rose by 1,310,720 bytes. No host or collector external connections were observed. WebView2 had established external connections to port 443 in 5/5 samples (peak four). No UDP endpoints or sampling errors were reported.

Same Windows build and CPU, WebView2 159.0.4402.78, psutil 7.2.2. The rebuilt release executable was 24,191,180 bytes. The window displayed seven events and recording status. Six frontend tests and 12 default Rust tests passed, as did lint, type checking, formatting, Clippy and the release build. The release binary suite passed 17 tests with the long sampler excluded. A first Cargo invocation tried to replace the running blank example on Windows. Selecting --bin what-happened avoided this lock.

The repeated 100k benchmark verified all IDs. P95 in ms was 1.796 for all pages, 0.964 for the last 100, 1.224 for the first, 2.117 for rare severity, 0.861 for category, 3.203 for provider, 72.761 for no match and 11.568 for summary. Shutdown in eight worker cycles took 20.1–20.4 ms.

The separate blank control uses the same window settings and about:blank, without React, the application IPC handlers, collection or SQLite. Run `cargo run --release --features custom-protocol --manifest-path src-tauri/Cargo.toml --example blank_webview` separately. Use its printed PID with the sampler and --seconds 55 before automatic exit at 75 seconds. All 12 samples had established external TCP connections on port 443 owned by WebView2, peak three. The Rust host had zero. WebView2 alone averaged 314.65 MiB summed RSS and 61.95 MiB unique. This control overlapped compilation and is for attribution only. Port numbers cannot identify a service, payload or purpose. No packet data was inspected. Runtime connections exist even without application content. Strict zero network activity is unverified and was not achieved across the process tree.

The previous 300-second run on December 20 measured 12.32 MiB collector RSS with CPU below counter resolution. The desktop averaged 393.13 MiB summed RSS, 83.87 MiB unique, 244.98 MiB private commit and 0.054% total machine CPU. WebView2 contributed 360.61 MiB RSS. The database stayed at 69,632 bytes with an empty WAL. The full data directory grew from 4,704,713 to 33,260,054 bytes. Window focus was uncontrolled. Do not attribute differences across runs solely to the code.

## Measured Windows run · 2026-12-20

Windows build 26300 x64, Intel Core i5-13450HX (16 logical processors), 15.7 GiB accessible physical memory, WebView2 159, Rust 1.100.1 GNU, GCC 16.2.0, Node 22.20.0. The release executable was 24,193,153 bytes plus a 160,880-byte WebView2 loader. This is one workstation, with other programs present. The results are observations, not guarantees.

### SQLite latency

The isolated SQLite file was 57,790,464 bytes. All 2,000 pages of 50 events returned exactly the expected IDs. Values are milliseconds. The baseline overlapped the tail of an MSVC compilation attempt. The optimized release suite also ran the recovery tests during setup. Relative changes include machine load and cache effects.

| Query | Initial P95 | Final median | Final P95 |
|---|---:|---:|---:|
| All pages | 28.596 | 2.602 | 3.802 |
| Last 100 pages | 35.248 | 2.599 | 3.195 |
| First page | 4.693 | 2.654 | 4.870 |
| Critical, 1 in 1,000 | 102.373 | 2.773 | 3.190 |
| Applications | 3.853 | 2.536 | 2.875 |
| Matching provider | 12.741 | 4.985 | 5.687 |
| Text with no match | 217.006 | 117.880 | 132.467 |
| Summary, full range | 187.365 | 24.274 | 29.849 |

The first page showed no improvement. The upper time bound now follows the cursor while the strict tuple comparison resolves ties. Category and severity predicates are present only when needed. Summary counts use separate index ranges in one SQLite statement. Read-only connections request up to 64 MiB of file mapping each, released on close. This bounds the mapping per reader, not total process RAM. An unsuccessful substring search still scans the range and is closest to the 150 ms target. Wider rows, cold disks and concurrent searches require separate profiling. No extra indexes, full-text service or schema migration were added.

### Recovery and lifecycle

- Eight release worker cycles on a scratch file completed in 20.2–22.1 ms per shutdown, including the join polling interval. Every reopen checked SQLite integrity, retained count and unique event identities. The regular Windows resume test observed 38 System and 3 Application records on both passes before the live test.
- A trigger rejected a checkpoint write during native import. The transaction left neither rows nor a checkpoint. Reopening without the trigger successfully collected from the source. A missing parent directory exercised unavailable storage and cancellation during backoff.
- A child process exited during an open transaction after changing a bookmark and deleting test rows. Reopening recovered the previous bookmark and event, with integrity_check returning ok. Other tests cover version mismatch, the initial limit, malformed XML, retention and partial coverage. Permission denial remains simulated.
- The Windows worker waits for channel signals, shutdown, retry deadlines, deferred notifications and minute-based maintenance. The UI subscribes before reading, listens for health changes and keeps a 60-second watchdog. A fake-clock React test checks a single history read across a minute and cleanup of listeners. It does not measure renderer CPU.

### Toolchains

GCC 16.2 injected default-manifest.o through its endfile specs. Tauri already supplies a Common Controls v6 manifest. Native GNU builds now copy the driver's endfile rule to the Cargo output directory with only that exact injection removed when present. The default Tauri resource stays enabled. Release and test executables linked without the prior duplicate manifest warning. Other toolchain specs are left alone. See [GCC spec files](https://gcc.gnu.org/onlinedocs/gcc/Spec-Files.html).

The local MSVC Rust standard library was added to the ignored toolchain. A minimal Rust MSVC link failed because link.exe was missing. Project cargo check for x86_64-pc-windows-msvc reached libsqlite3-sys and failed because cl.exe was missing. No MSVC installation or Windows SDK was found. On a provisioned machine, follow the [Windows prerequisites](https://v2.tauri.app/start/prerequisites/), use stable MSVC as the host, then repeat the release build and tests. The GCC adjustment is guarded by target environment.

## Reproducing the checks

Use the toolchain setup in README. Close other instances. Run standard checks in TESTING.md first. The desktop and benchmark must use the release profile. From the repository root in PowerShell run the following.

```powershell
npm.cmd run tauri -- build --no-bundle
cargo test --manifest-path src-tauri/Cargo.toml --release --features custom-protocol benchmark_history -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml --release --features custom-protocol windows_ -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml --release --features custom-protocol restart_worker -- --ignored --nocapture
```

The benchmark creates a new private temporary directory with a file-backed WAL database. It seeds 100,000 synthetic events through the repository in batches of 100. Four rows share each millisecond. The source times span about 17 days. Each read opens a new read-only connection as in desktop IPC. Timings include connection open, statement preparation and row conversion. They exclude IPC serialization, React and disk cache eviction. The full traversal checks every ID in descending order. Each separate filter case runs 50 times. P95 uses the nearest rank.

The optional external sampler uses Python 3 and psutil. It is independent of the application. Run the following in separate consoles after the build finishes.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --release --features custom-protocol profile_collector -- --ignored --nocapture
# Within 60 seconds, supply the PID printed by profile_collector.
python tools/measure_idle.py <collector-test-pid> --seconds 300
```

Run the release executable with its main window open and leave it idle. Sample it from another console.

```powershell
$app = Get-Process -Name what-happened
python tools/measure_idle.py $app.Id --seconds 300 --directory "$env:LOCALAPPDATA\local.whathappened.desktop"
```

The collector test uses the same Recorder and subscriptions, a scratch database and the release test harness without WebView2. It runs for 365 seconds and shuts down automatically. The desktop sample includes its own recorder. Do not add the isolated collector to desktop totals. Each sampler uses process CPU deltas and five-second snapshots. CPU is reported both relative to one logical processor and normalized by logical processor count. Memory arrays give first, average, peak and final MiB. RSS is working set and can count shared pages repeatedly. Unique working set excludes shared pages. Private bytes are committed memory, which can include nonresident pages. I/O counters include process I/O other than physical disk transfers. Directory sizes are logical bytes.

Use only aggregate socket counts. The sampler does not read traffic or command lines. TCP snapshots can miss short-lived connections and UDP endpoint counts do not establish traffic. CPU and I/O deltas for a process group require stable membership. Check the number of distinct observed WebView2 processes and sampling errors. One short run cannot exclude a slow leak.
