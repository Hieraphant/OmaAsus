# FA617NT build register

[H009](H009/Verification.md) is the current implementation baseline. Hardware execution is disabled. The simulator and mock CLI remain available. Earlier entries preserve their original requirements and results.

## H001 · Application harness · 2026-12-18

**Harness verified in isolation.** Ground-Master owns production source. The common parent is
[FA617NT at 477b39d](https://github.com/Hieraphant/OmaAsus/commit/477b39dc89c9d5180dd8d9cc045343ac0c9f5f09).
[Checklist v3](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html)
and the [hardware documents](../../../Verified-Hardware-and-Checklist/Hardware-Paths)
remain unchanged. The reference `app.rs` is outside the crate.

| Responsibility | Branch | H001 scope |
| --- | --- | --- |
| Source and register | Ground-Master | [Rust crate](../../Latest-Build) and this record |
| Compilation | Building-grounds | Local worktree with the same crate inputs, debug executable and unit test binary |
| Independent checks | Testing-Ground | Local worktree, private X11 display and private D-Bus session |
| Approved artifacts | Latest-Compiled | None |

### Checklist coverage

This objective implements the frame around the pages. The checklist retains its original decisions and all device-specific acceptance criteria.

| Checklist reference | Harness behavior | Remaining work |
| --- | --- | --- |
| win01, win02, win04, win05, win09, win10 | Dashboard, Processor, Graphics, Cooling, ASUS and Settings in both windows | All six page bodies |
| shared-6c5bc5ad, win11-01231fb7, win11-847ad5f2 | Shared routes and rendering, independent selections, wrapped Quick tabs and scrollable content | Editors, draft state and application logic |
| win11-88dbe843, win10-b760c4f6 | Explicit transfer to the main window, close to tray, Quick width 360–640 px, helper offline | Placement and appearance settings, helper connection |
| quick-shortcut | `omaasus toggle` and single-instance activation through the session bus | Shortcut recording and desktop registration |
| win10-9d8ca56c, win07-bc35177e | Tray window actions, simulated built-in profile selection and explicit Quit | Saved profiles and profile management |
| shared-08eead00, win10-847ad5f2, win11-90833ce4 | One 2 Hz synthetic source for CPU Tctl, RX edge and separate CPU and GPU fan speeds | Real readers, rate setting, timestamps, stale and failure states, source-specific schedules |
| shared-da10503b, shared-ed224096, shared-9be64605 | No device access or application of settings | Future controls must share startup MUX and live panel checks, guarded writes and readback |

### Implementation

One Iced daemon owns the view state and simulation. Quick is a second native
window. The tray keeps the process reachable when both windows close. If the
desktop has no tray watcher, closing the last window minimizes it and an
in-window Quit action is available. Losing the watcher while hidden restores
the main window. Profile selection only changes the displayed app profile.

Iced 0.14 uses Tiny Skia, crisp rendering, Tokio, X11 and Wayland. ksni 0.3.6
provides StatusNotifierItem and D-Bus menus. The application directly uses
the same zbus 5 dependency for single-instance activation. Its session
interface only accepts Show and Toggle. No compositor extension, hardware
helper or production telemetry source is part of this build.

### Verification

The local worktrees started at the same parent. Only Ground-Master receives
a source commit. Compilation used a byte-identical copy of the manifest,
lockfile and Rust modules. The verification worktree ran the resulting
binaries. No test executable, screenshot or release package is in the
source commit.

| Check | Result |
| --- | --- |
| Environment | Debian 13 x86_64, workspace-local Rust, Cargo and rustfmt from the 1.92.0 toolchain. Toolchain archives checked against published SHA-256 values. |
| Dependencies | 3 direct, 299 locked registry packages across all targets. Locked Iced 0.14.0, ksni 0.3.6 and zbus 5.19.0. |
| Formatting and compilation | Passed `cargo fmt --check`, `cargo build --locked --offline` and `cargo test --locked --offline --no-run`. |
| Unit tests | 8 passed, including one sample per tick, close and reopen, and correct Quick identity during close. |
| Independent GUI checks | 57 passed in Xvfb with XFWM and a private session bus with a simulated tray watcher. All six tabs worked in both windows at default and minimum sizes. Quick retained navigation when scrolled at 360 × 300. |
| Lifecycle | Repeat launches reused the same owner. Quick transferred its page to an existing or closed main window. Tray clicks, profile selection while hidden, loss and return of the watcher, and explicit Quit passed. |
| Fallback | Verified Quick-only launch, last-window minimization, restoration, expansion and Quit with no tray watcher and again without a usable session bus. |
| Shared simulation | Both windows displayed the same sample and values between updates. Their independent redraws can briefly straddle a 500 ms tick. |

The verified debug executable had SHA-256
`87f91eaad54a085d2543d9bd26fbeba79ec0832d681d8dc9271b3521a53c085d`.
This identifies the local test build only.

The first compile exposed an incompatible font library pair. The final
lockfile uses `ab_glyph` 0.2.33 with `owned_ttf_parser` 0.25.3. The final
checks also cover the corrected narrow header, scrollbar clearance and
outgoing Quick window title.

Native Wayland and the laptop's actual tray host remain unverified.
No device integration, hardware writes, elevated operations or release
approval took place.

## H002 · Shared read-only telemetry · 2026-12-20

Ground-Master started from [1e97230](https://github.com/Hieraphant/OmaAsus/commit/1e97230895e3bb42c9e4742098fb22e047a1d7ae).
The [checklist](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html),
[AMD](../../../Verified-Hardware-and-Checklist/Hardware-Paths/AMD.md),
[GPU reads](../../../Verified-Hardware-and-Checklist/Hardware-Paths/GPU-READS.md)
and [ASUS](../../../Verified-Hardware-and-Checklist/Hardware-Paths/ASUS.md)
define the readback contract. H002 covers collection and read-only views.
It does not authorize hardware changes or certify live hardware compatibility.

### Collection and distribution

The [coordinator](https://github.com/Hieraphant/OmaAsus/blob/c6345b3e6feb7050b0400dde562c74e05a38f4c6/Development-and-Tracking/Latest-Build/src/telemetry/worker.rs) owns one acquisition clock
for the session. A job already running is never queued a second time.
The native worker, RyzenAdj process and bus probes complete independently.
Each poll shares a [cache](https://github.com/Hieraphant/OmaAsus/blob/c6345b3e6feb7050b0400dde562c74e05a38f4c6/Development-and-Tracking/Latest-Build/src/telemetry/scan.rs) of
directory listings, readings and errors. Paths through hwmon class links
and shared CPU policies resolve to the same data file. Redraws, navigation
and additional windows only read the [store](https://github.com/Hieraphant/OmaAsus/blob/c6345b3e6feb7050b0400dde562c74e05a38f4c6/Development-and-Tracking/Latest-Build/src/telemetry/mod.rs).
A bounded Tokio watch channel publishes the newest snapshot. The Iced
repaint timer cannot start or delay a sensor read.

| Schedule | Consumers and inputs |
| --- | --- |
| Once at startup | ASUS MUX, including a failed or invalid first observation |
| 1–5 Hz, initially 2 Hz | CPU counters and clocks, package estimate, temperatures, GPU runtime and live sensors, RX cap and both bounds, fan RPM |
| 3 seconds with a visible consumer, 15 seconds otherwise | RyzenAdj, processor settings, GPU details, ASUS curves, platform and keyboard, inventory and service status. Demand is combined across the main and Quick selections. |

The [page mappings](https://github.com/Hieraphant/OmaAsus/blob/c6345b3e6feb7050b0400dde562c74e05a38f4c6/Development-and-Tracking/Latest-Build/src/telemetry/routes.rs) refer to
the same fields in both windows. **Sources** shows paths, error details
and sample ages. Every field carries its source and its group's sample
time. A failed value is unavailable, zero remains a valid measurement,
and late results cannot rewind history. Histories hold up to 120 points
per tracked signal with gaps for failed samples.

### Checklist coverage

| Checklist area | Implemented readings | Boundaries |
| --- | --- | --- |
| win01 · Dashboard | CPU Tctl, 680M edge and RX edge histories, CPU and RX load and MHz, THM core, both STT skin temperatures, native package, APU PPT, RX draw, PPT fast, sustained limit, both fan RPM and observed peaks, drive, memory and board sensors | RAPL energy deltas with counter wrap support. The fallback uses labeled 680M PPT average or input. No CPU-only, iGPU-only or combined watts are inferred. |
| win02 · Processor | Identity, topology, online threads, AMD P-state, driver, governor and EPP choices and current values, global and per-CPU boost, SMT, frequency floors, ceilings and hardware bounds, preferred ranking, load, MHz and Tctl | Each online logical CPU is sampled independently. Counter deltas need two valid observations. |
| win03 within Processor | [RyzenAdj](https://github.com/Hieraphant/OmaAsus/blob/c6345b3e6feb7050b0400dde562c74e05a38f4c6/Development-and-Tracking/Latest-Build/src/telemetry/apu.rs) supplies 11 LIMIT/VALUE pairs for STAPM, PPT fast, slow and APU, THM core, both STT sensors, VDD and SoC TDC and EDC. Family, versions and the shared sample age accompany the report. | A single info and dump invocation has a 2.5 second timeout. The two time constants accept named fields or verified Rembrandt 450005 offsets. STT_MIN_LIMIT needs a readable, matching kernel PMF source. SMN mailbox writes are excluded. PROCHOT and behavior commands have no verified readback. |
| win04 · Graphics | [Per-PCI readers](https://github.com/Hieraphant/OmaAsus/blob/c6345b3e6feb7050b0400dde562c74e05a38f4c6/Development-and-Tracking/Latest-Build/src/telemetry/gpu.rs) for identity, runtime, performance mode, utilization, VRAM, GTT, PCIe, D3cold, six DPM tables each, 680M voltage table and boot VGA, measured clocks, voltages, temperature channels and RX thresholds, memory vendor, SmartShift and power | 680M at 0000:78:00.0 and RX at 0000:03:00.0. Sleeping devices keep their identities. Current, default, minimum and maximum RX caps are independent direct reads. No inferred range or cached limits on failure. Preserve the raw −273150 hysteresis marker. |
| win05 · Cooling | ASUS labeled CPU and GPU tachometers in either mode, current firmware table, each mode and eight temperature and duty pairs per fan | Raw PWM 0–255 maps to 0–100%. No invisible floor. Peaks are session observations. |
| win09 and win06 · ASUS | [Platform](https://github.com/Hieraphant/OmaAsus/blob/c6345b3e6feb7050b0400dde562c74e05a38f4c6/Development-and-Tracking/Latest-Build/src/telemetry/asus.rs) startup MUX, live eDP status, enabled state and DPMS on both PCI devices, panel owner, dGPU disable state, RX runtime, panel overdrive, keyboard brightness, maximum, effect, speed and persistence | Ambiguous or incomplete display evidence stays unknown. No SAG inference. A write-only effect has no readback. No switching or tuning. |
| win10 · Settings | [Inventory](https://github.com/Hieraphant/OmaAsus/blob/c6345b3e6feb7050b0400dde562c74e05a38f4c6/Development-and-Tracking/Latest-Build/src/telemetry/inventory.rs) for model, board, BIOS, CPU, GPUs, sensors, fans, keyboard, power supplies, battery and charge threshold, kernel, config path, helper files, helper bus name, power profiles service availability and shared rate | Check bus ownership without activating a service. This does not establish authorization. No OS power mode tracking, resume actions or profile persistence. |
| win11 · Quick | Compact Dashboard uses the shared measurements plus RX cap and bounds and keyboard brightness. The other five tabs use their main-window projections. | No separate timer, sensor collection or hardware actions. |
| shared-08eead00, shared-12d43ab2, shared-3ff6c3a4 | One source per poll, separate update groups, stable identities, source errors, sample ages and per-channel history | Independent windows and profile selections never create hardware writes. Apply, Retry and permission handling belong to later work. |

### Build and verification

Building-grounds compiles the local source snapshot. Testing-Ground runs
the checks against fixtures. Latest-Compiled and the immutable FA617NT
branch receive no changes. No release artifact is part of H002.

| Check | Result |
| --- | --- |
| Environment | Workspace-local Rust 1.92.0 with Cargo and rustfmt. No privileged setup. |
| Dependencies | Iced 0.14.0, ksni 0.3.6, zbus 5.19.0 and Tokio 1.53.1. Tokio was already locked. The registry package count remains 299 across all targets. |
| Readback audit | A two-thread, two-GPU fixture generated 215 non-bus fields. Each had at least one page consumer. Dashboard exposed 20, Quick Dashboard 24, Processor 68, Graphics 82, Cooling 37, ASUS 11 and Settings 37 before the two service checks. Counts vary with online CPUs and sensors. |
| RX range tests | The fixture reported 93–123 W. Removing only the maximum kept the minimum and invalidated the range. Suspending the RX left both bounds unavailable while the 680M, CPU and APU still reported. |
| Build | `cargo fmt --check`, `cargo build --locked --offline` and `cargo test --locked --offline --no-run` passed. The source directory, manifest and lockfile matched Ground-Master byte for byte. |
| Tests | 35 passed in Testing-Ground. Coverage includes concurrent success and failure caching, both windows, background timing, a stalled worker, rate changes, late results, history, startup MUX, display ambiguity, limits, conversions and partial reports. |
| Native windows | Private X11 and session bus with a scaled display. All six tabs opened in both windows. At 2 Hz the monitored temperature, fans, RX draw and both bounds each opened 8 times in 4.1 seconds on Dashboard alone and 10 times in 5.1 seconds with both Dashboards open. Both Graphics tabs gave 7 opens each in 3.3 seconds. |
| Read counts | The complete two-window file log recorded 230 opens per tracked native source, 19 RyzenAdj reports and one startup MUX read. The missing-bound fixture had 26 reads each of RX draw and minimum, zero maximum reads and no duplicate access through hwmon links. The suspended fixture had 25 CPU and fan samples with no RX hwmon access. |
| Integrity | Each of the three 193-file fixture trees retained its contents, timestamps and modes with zero write events. The hardware-facing tasks were exercised with fixture inputs. |
| Shared rate | Both windows reflected a change from 2 Hz to 1 Hz in main, then 5 Hz and back to 2 Hz in Quick. Separate 8.1-second observation periods gave 8 and 40 reads respectively for every monitored native source. |

The first two-window run exposed a coupling between software rendering
and acquisition. The corrected worker owns sampling and publication.
The regression test runs the worker without UI messages or snapshot
acknowledgements. A slow display can still show an earlier frame while
the next one renders. The checks used a static CPU counter file, so
unchanged counters correctly produced no CPU load. Separate tests
covered changing CPU counters and RAPL wraparound.

The verified debug binary had SHA-256
`e4518af388fd6b9660beb66f9cefaa18974573c467506aa945611ed8dbb8c778`.
No hardware access, privileged installation or release was performed.
Physical FA617NT readings, installed RyzenAdj output, system bus ownership
and native Wayland behavior await on-device verification.

## H003 · Firmware readback and reusable telemetry · 2026-12-25

**Complete for read-only application development.** Ground-Master source commit
[70cfabc228c3411e43e28912e9d1dfcc5fbcdf9e](https://github.com/Hieraphant/OmaAsus/commit/70cfabc228c3411e43e28912e9d1dfcc5fbcdf9e).
The [standalone telemetry crate](https://github.com/Hieraphant/OmaAsus/tree/70cfabc228c3411e43e28912e9d1dfcc5fbcdf9e/Development-and-Tracking/Latest-Build/telemetry)
is in `Development-and-Tracking/Latest-Build/telemetry/`. Its public entry point is
[lib.rs](../../Latest-Build/telemetry/src/lib.rs). The [workspace README](../../Latest-Build/README.md)
includes build instructions and a headless consumer example.

The [100-item checklist](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html),
[hardware paths](../../../Verified-Hardware-and-Checklist/Hardware-Paths) and
[installation baseline](../../../Install-Build-Directions/Installed-Software.md)
were refreshed from [c6345b3](https://github.com/Hieraphant/OmaAsus/commit/c6345b3e6feb7050b0400dde562c74e05a38f4c6).
The local interactive preview matched Git blob `e2296160f03c7350550e8b2e6d6b6883ca0d60bd`.
H003 supersedes the earlier graphics and ASUS requirements in H001 and H002.
Those entries describe the builds at that time.

### Implementation coverage

| Checklist area | H003 result |
| --- | --- |
| ASUS and Quick · win09-76f42be2, win09-a32fbd6d, win09-9f6bbf1d | One GPU Mode indicator reads `dgpu_disable` and `gpu_mux_mode` together on each platform poll. Integrated (1, 1), Hybrid (0, 1), Ultimate (0, 0). Missing, invalid or stale pairs select no mode. The next valid poll recovers without restarting the application. Panel Overdrive has its own reading. |
| Smart Access Graphics | Read byte 4 of the unique `AsusAmdAaSag-*` efivar after the attribute header. 0 means Off and 1 means On. Missing, ambiguous, short and invalid reads show Unknown. This BIOS indicator never affects mode or GPU access. |
| Transition sequencing · win09-f4cc786f, win09-9a774a05, win09-f50affe0 | The pure transition planner changes one field per step and routes Integrated ↔ Ultimate through Hybrid. A MUX change requires restart and fresh readback. Missing or mismatched confirmation stops the plan. The UI reports restart requirements. No apply, restart or firmware write is performed. |
| Keyboard · win06 | Read brightness and the reported maximum independently, check the current level against that maximum and decode available effect, speed and persistence. Quick Dashboard receives both levels. |
| Graphics · win04 | Removed boot VGA, display connector polling, inferred panel ownership and associated controls and checks. PCI identities, runtime availability, measured clocks and DPM tables remain independent. A contradictory RX sensor label invalidates draw only. Direct cap bounds remain separate on every active sample. Graphics refresh includes both adapters and never requests platform data. |
| Processor · win02 and win03 | All eleven RyzenAdj pairs and the two supported timing fields remain shared. The owner verified STT_MIN_LIMIT on this FA617NT. H003 checks the exact four-byte PM table version for kernel PMF readback and converts mW to W. No mailbox writes. The installed RyzenAdj path follows the installation baseline. |
| Dashboard, Cooling, Settings · win01, win05, win10 | Retained independent CPU, APU and GPU values, fan channels, curves, current table and source ages. Settings distinguishes both GPU performance levels and only requests relevant device modes. No OS power mode tracking. |
| Quick and shared · win11, shared-08eead00, shared-12d43ab2, shared-3ff6c3a4 | Both windows use the same [projections](../../Latest-Build/telemetry/src/routes.rs). One [feed](../../Latest-Build/telemetry/src/worker.rs) serves snapshots and subscriptions. The shared cache includes binary and text reads, aliases and errors. Refresh requests join the next native poll, including after a busy lane. |

The standalone crate depends only on Tokio and zbus. Iced and ksni stay in
the desktop application. The workspace lockfile adds one local package and
retains all 299 registry packages with unchanged versions and checksums.
The native schedule remains 1–5 Hz, initially 2 Hz. Detail sources run every
3 seconds with a visible consumer or every 15 seconds otherwise. An ASUS
refresh and a Graphics refresh can share one tick without adding a timer.

### Verification

Building-grounds performed compilation in a local worktree.
Testing-Ground ran the resulting binaries from its own worktree.
Only the Ground-Master source and this register were published.

| Check | Result |
| --- | --- |
| Build | Rust 1.92.0, offline. Formatting, standalone library build, workspace debug build and test compilation passed. All 25 files matched Ground-Master byte for byte. The independent consumer compiled without Iced, ksni or a window system. |
| Unit tests | 36 telemetry and 10 desktop tests passed. No failures or ignored tests. The CLI help smoke test passed. |
| Consumer coverage | 16 of 16 scenarios passed. Every one of the 213 distinct fixture fields reached at least one consumer. Dashboard received 18 fields in the main window and 23 in Quick. Both windows received 68 on Processor, 78 on Graphics, 37 on Cooling, 8 on ASUS and 39 on Settings. Counts depend on the devices and channels in the fixture. |
| Shared acquisition | 51 native samples, 22 platform polls and 19 RyzenAdj fixture reports. Counts including the initial sample were 5 in 4.015 s at 1 Hz, 13 in 6.012 s at 2 Hz and 17 in 3.211 s at 5 Hz. Two bursts of 100 refresh requests produced two additional platform polls. |
| Sensor integrity | 4,706 file opens across the 16 scenarios, zero write events and zero reads of removed routing sources or the SMN mailbox. The initial run found one sensor-name read via a class alias on a suspended RX. The corrected cache checks runtime status before opening that alias. The final run opened only the suspended adapter’s runtime status. A missing cap maximum stayed unavailable. |
| GPU Mode and SAG | All three valid modes, the invalid pair, incomplete pairs and changing readbacks passed. SAG on, off, absent, ambiguous, short and invalid inputs remained independent of GPU Mode. |
| Iced | 60 of 60 offscreen tab clicks and renders passed across Hybrid and invalid GPU Mode fixtures. Main ran at 1100×700 and 760×420. Quick ran at 460×510, 360×300 and 640×1040. Both runs preserved all 188 fixture files. An invalid pair left all three modes unselected with SAG still On. |
| Interactive checklist | 12 of 12 directed GPU Mode transitions passed across ASUS and Quick. Also checked restart indications, read-only SAG, Panel Overdrive, keyboard controls, independent GPU tuning, shared state and a 390 px viewport. No network requests. |

The debug executable had SHA-256
`d9ea63631f05b9885217f442e48d1f85bbc8a6962b7bd791ceb1c4b95db6016a`.

The browser checks exercised the HTML preview. The Rust checks used simulation
and local fixtures. The sandbox denied the private X11 and D-Bus session,
so native window management, tray integration and the live desktop bus were
not reverified in H003. The physical FA617NT, installed RyzenAdj and native
Wayland remain outside this run. No privileged operation, hardware write,
release build or promotion took place.

## H004 · Dashboard and Quick · 2026-12-25

**Complete for the read-only Dashboard and Quick Dashboard.** Tested
Ground-Master source [9df78f0f8d7fa6498f2ba569af4ff7c8eb80c190](https://github.com/Hieraphant/OmaAsus/commit/9df78f0f8d7fa6498f2ba569af4ff7c8eb80c190).
The [Dashboard](../../Latest-Build/src/dashboard.rs) and
[time-series plots](../../Latest-Build/src/dashboard/plot.rs) use the
[H003 telemetry framework](../../Latest-Build/telemetry). The reference was
[Checklist v3](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html)
at blob `e2296160f03c7350550e8b2e6d6b6883ca0d60bd`.

### Dashboard coverage

| Checklist items | Read-only behavior |
| --- | --- |
| win01-6bc18003, win11-d4a87942 | Both surfaces highlight the same in-memory app profile. Helper status comes from the service name on the bus. The last apply area reports that no profile has been applied. Retry and profile application are disabled. |
| win01-ba4a2340, win01-8b187d4e | CPU Tctl, Radeon 680M edge and RX 7700S edge share one temperature graph. CPU and RX load each have their own graph and MHz readout. A suspended adapter shows Sleeping. Gaps are local to each sensor. |
| win01-a1ddca7a, win01-847ad5f2, win11-2f93c40f | Pair CPU core with the native package estimate, APU skin with PPT APU, and dGPU skin with RX draw. Show sustained limit and report age separately. Plot PPT fast once. No wattage arithmetic across overlapping sources. Direct RX cap readings remain in Quick's Sources. |
| win01-9389ed21, win01-6333a162, win11-90833ce4 | CPU and GPU fan gauges each scale to their own observed peak. The main view labels both peaks. Preserve zero RPM as Stopped. List additional temperatures with their sensor labels. |
| win01-7a2504a9, shared-08eead00, shared-12d43ab2 | One background feed owns acquisition, source ages and 120-point histories. Native and RyzenAdj traces use their respective timestamps. Hover to inspect a historical sample or a gap. Measurement details show sources, errors and the last good sample age when available. |
| win11-88dbe843, win11-01231fb7, win11-ea20ad06, shared-6c5bc5ad | Quick has a close button, six wrapped tabs, scrollable content and an explicit transfer to the main window. Keyboard readback stays independent of manual OS mode. Both sets of controls are inactive. No OS mode tracking. |

The application enables geometry directly on the existing Iced Tiny Skia
renderer. This added only `euclid`, `lyon_geom` and `lyon_path` to the
299 registry packages. The original versions and checksums are unchanged.
The GUI-independent telemetry crate still has just Tokio and zbus. Changes
there cover device status projections, synthetic inputs and regression tests.
The polling schedule and hardware readers are unchanged.

### Release build and independent checks

| Check | Result |
| --- | --- |
| Building-grounds | All 27 workspace files matched Ground-Master byte for byte. Rust 1.92.0, `cargo fmt --all --check`, `cargo build --release --workspace --offline` and `cargo test --release --workspace --offline --no-run` passed. |
| Testing-Ground | 37 telemetry and 13 application tests passed in the release profile. No failures or ignored tests. CLI help passed. |
| Standalone consumer | All 16 fixture scenarios passed. All 213 fields had a consumer. Dashboard projected 21 fields and Quick Dashboard 26 on the full fixture. Checked 1, 2 and 5 Hz. The suspended RX exposed only its runtime status. |
| Two-window acquisition | With both surfaces exercised, four additional filesystem scenarios produced 26 native samples, 7 RyzenAdj reports and 1,719 monitored opens. All 754 fixture files stayed unchanged. No extra samples or duplicate history entries on redraw, opening Quick, closing, reopening or expanding. |
| Iced rendering | 185 offscreen captures across the simulated and fixture runs. 90 tab clicks, 3,492 probes of inactive controls and 11 history hovers. Checked the minimum, default and maximum Quick sizes and main window resizing. Tested missing values, measured zero, stale samples, suspended RX, gaps and recovery. |
| History and fan scales | After 132 simulated native samples, each native series retained 120 points and PPT fast had 9. The matched pair at sample 125 showed fan fractions of 3100/3600 and 3600/4400. Pixel checks confirmed the gauges and all six graph traces in both views. |
| Native desktop | Both KWin Wayland and X11 passed in separate offline QEMU TCG boots using the same release executable. Each retained one D-Bus owner through launch, CLI toggle, tray activation, closing the last window, tray restore and second launch. Visible window counts were 1 → 2 → 1 → 0 → 1 → 1. Quit terminated the process and released its bus name. |

Release executable SHA-256
`a59ea2e86dda7563094435769d86cdf3b6371fee885b4f80bf5e793d1ee7cac3`.
The [offline desktop verification recipe](H004/Offline-Desktop.md) includes
the package hashes, guest construction and lifecycle checks. Rebuilding
from the verified cache reproduced both guest images byte for byte.

### Screenshots

Both captures below show the running release executable in the isolated
KWin Wayland guest in simulation mode at 2 Hz. The numbers are synthetic.

![Dashboard running on KWin Wayland](H004/Dashboard.png)

![Quick above the running Dashboard](H004/Quick.png)

The independent Iced renderer also captured the entire
[main Dashboard](H004/Dashboard-full.png) and
[expanded Quick Dashboard](H004/Quick-full.png) from the same simulated
sample at 5 Hz. These are offscreen views.

### Outstanding work

- Physical FA617NT sensor behavior, installed RyzenAdj and live helper access still need on-device verification. The desktop tests used a private StatusNotifier watcher. Testing the panel icon in a full Plasma session remains open.
- Hardware application, pending requests, per-setting outcomes, retry, saved profiles, manual OS mode and keyboard writes await the execution framework. The tray selection changes only in-memory state.
- The five remaining full pages and their Quick views retain the previous readback interface pending their respective UI objectives.

Only source and documentation with verification images were published to
Ground-Master. No device settings, privileged host operations, release
artifacts or promotions were part of H004.

## H005 · Device pages and Settings · 2026-12-25

**Complete for readback, local editing and desktop verification.** All six pages now run
in both Main and Quick. Hardware writes remain disabled. Tested Ground-Master source
[a18b575a47cca95650680072ace50d35c5164a2b](https://github.com/Hieraphant/OmaAsus/commit/a18b575a47cca95650680072ace50d35c5164a2b).
The [reusable telemetry crate](../../Latest-Build/telemetry) is at that commit,
with Git tree `fbc61664f90a114f8aedcc58bdb8936c49160725`.

References at the [H004 baseline](https://github.com/Hieraphant/OmaAsus/tree/e1ae24a8103a9d86ef13cb9289972ba15e4cf707)
were [Checklist v3](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html)
(blob `e2296160f03c7350550e8b2e6d6b6883ca0d60bd`),
[AMD, ASUS and GPU reads](../../../Verified-Hardware-and-Checklist/Hardware-Paths)
and [Installed software](../../../Install-Build-Directions/Installed-Software.md).
No baseline documents were modified.

### Coverage in both windows

| Checklist section | Implemented in H005 |
| --- | --- |
| [Processor](../../Latest-Build/src/processor.rs) · win02 and cpu-boost | CPU identity, load, fastest clock, native Tctl history, preferred cores, per-thread MHz and load. Governor, EPP including custom values, boost, SMT and frequency drafts use current device limits. Revert and Save stay within CPU settings. |
| Power and thermals · win03 | Integrated into Processor. Five APU summary readings, report age, 15 numeric fields, 11 limit and measurement pairs, STT minimum and both time constants. PROCHOT and either optional behavior command have no confirmed readback. Validation, Save, Load and Clear preserve unrelated drafts. |
| [Graphics](../../Latest-Build/src/graphics.rs) · win04 | Separate 680M and RX 7700S panels, PCI-specific requests, measured clocks, six driver clock tables per GPU, voltage, memory, PCIe, thresholds and SmartShift where available. Quick selects an adapter and expands details. Whole-watt RX requests require both fresh cap bounds. A missing or invalid range leaves mode editing independent. Discard reloads saved requests. Refresh keeps edits. |
| [Cooling](../../Latest-Build/src/cooling.rs) · win05 | Separate fan RPM, peaks, ASUS table and firmware mode, Auto and Custom profiles, presets, Undo and [eight-point editor](../../Latest-Build/src/cooling/editor.rs). Group movement maintains at least 1°C spacing and nondecreasing duty over 0–100%. A drag publishes a single local save on release. PWM preview uses rounded 0–255 values. |
| [ASUS](../../Latest-Build/src/asus.rs) · win09 and win06 | Fresh firmware pair selects Integrated, Hybrid or Ultimate. Missing and invalid pairs show Unknown. Preview and Cancel show safe intermediate steps, restart requirements and possible RX interruption. The BIOS SAG flag is independent. Panel Overdrive reflects readback. Keyboard brightness, effect and speed have local drafts, request preview and profile save. |
| [Settings](../../Latest-Build/src/settings.rs) · win10 and quick-shortcut | Manual helper guide, non-activating Re-check, tray behavior, hardware inventory and shared 1–5 Hz sampling. Quick placement, width, height, margins and background opacity. Record, review, accept, cancel or clear a focused shortcut. Both automatic apply options are inactive and off. |
| [Local profiles](../../Latest-Build/src/model.rs) · win07, saved-clear-one, saved-clear-profile | Inspect, create, rename, duplicate, select locally, set default and delete custom profiles. View individual overrides. Clear one or all with Undo. Drafts are scoped to the profile and preserved when clearing saved values. Main, Quick, both Dashboards and the tray share local selection. OS power mode stays separate and untracked. |
| Shared and win11 | One shared feed, independent tabs and detail expansion, common Sources inspector and helper status. Quick can transfer the selected page to Main. Coalesced Re-check requests use the existing inventory and service lanes. No per-window sampler or history writer. |

[Preferences](../../Latest-Build/src/model/config.rs) use a separate versioned
`omaasus/fa617nt-v1.tsv` under the user's configuration directory. Only live
mode loads and persists settings. The app replaces a valid file atomically and
reports invalid input without overwriting it. Drafts and Undo remain in memory.
Simulation and fixture runs keep all edits in the process. The tray uses Tokio's
watch channel for profile updates. Tokio was already in the workspace. The
lockfile and all 302 registry packages are unchanged.

### Verification

| Environment | Result |
| --- | --- |
| Building-grounds | All 35 source and workspace files matched Ground-Master byte for byte. Rust 1.92.0, formatting check, offline release build and release test compilation passed. |
| Testing-Ground | 38 telemetry and 34 application tests passed. No failures or ignored tests. CLI help passed. Tests cover cross-profile draft isolation, local file round-trips and damaged input, GPU transitions, cap bounds, custom curves, keyboard previews and refresh coalescing. |
| Standalone reader | A separate Rust consumer compiled without Iced, a tray or a display stack. All 16 fixture scenarios passed at 1, 2 or 5 Hz. The full fixture projected 213 distinct fields across the 12 views. |
| Shared acquisition | In the two-window Hybrid run, 28 native samples produced 28 history entries and four RyzenAdj reports. Each fan, RX average, current cap, default, minimum and maximum was opened once per native sample. Six monitored fixture cases produced 38 native samples and nine APU reports. No fixture changes or device writes. Suspended RX skipped its hwmon reads. Missing cap maximum stayed unavailable. |
| Iced rendering | 160 captures in the primary run across simulation and six fixtures, including missing inputs, suspended RX and all valid plus invalid firmware pairs. 84 tab hit tests across seven viewport sizes, with scrolling at both minimum sizes. Checked independent edits, saving a cap alone, preserving it on a mode-only save, profile Clear and Undo, polling refresh, GPU preview cancellation, keyboard edits, shortcut capture and inventory details. |
| Fan interaction | A simulated pointer drag pushed the first point through all neighbors. The final temperatures were 93–100°C, all eight duties were 100%, and the widget emitted one save on release. Unit tests also cover cancelled drags, point selection, zero duty and PWM conversion. |
| Desktop | Separate offline QEMU TCG boots of KWin Wayland and X11 used the same release executable. Each retained its original application PID and session bus owner through 1 → 2 → 1 → 0 → 1 → 1 windows. CLI toggle, tray close and restore, second launch and Quit passed. KWin additionally verified creation of a new local profile in Settings, live menu update and selection through the tray's radio group. |

Release executable SHA-256
`1c77205da233a80ec4877273c7191382272171e8299cce46a60a36ab2a84aa57`.
The [offline desktop recipe](H005/Offline-Desktop.md) includes the pinned guest
inputs and capture checks. No executable or guest image is included here.

### Running windows and full-page views

The Main and Quick window links show the unmodified KWin desktop running the release
binary with simulated telemetry. The last two show the same Iced views rendered
offscreen with additional vertical space. Tall views expose scrolling content and
can exceed the native window limits. Values are synthetic and vary between frames.

| Page | Main window | Quick window | Full Main layout | Full Quick layout |
| --- | --- | --- | --- | --- |
| Processor | [Main](H005/Processor.png) | [Quick](H005/Quick-Processor.png) | [Full](H005/Processor-full.png) | [Full Quick](H005/Quick-Processor-full.png) |
| Graphics | [Main](H005/Graphics.png) | [Quick](H005/Quick-Graphics.png) | [Full](H005/Graphics-full.png) | [Full Quick](H005/Quick-Graphics-full.png) |
| Cooling | [Main](H005/Cooling.png) | [Quick](H005/Quick-Cooling.png) | [Full](H005/Cooling-full.png) | [Full Quick](H005/Quick-Cooling-full.png) |
| ASUS | [Main](H005/ASUS.png) | [Quick](H005/Quick-ASUS.png) | [Full](H005/ASUS-full.png) | [Full Quick](H005/Quick-ASUS-full.png) |
| Settings | [Main](H005/Settings.png) | [Quick](H005/Quick-Settings.png) | [Full](H005/Settings-full.png) | [Full Quick](H005/Quick-Settings-full.png) |

Additional views show [RX power and clocks](H005/Quick-RX.png),
[the curve after group dragging](H005/Quick-Drag.png) and
[a GPU transition preview](H005/ASUS-preview.png).

![Cooling running on KWin Wayland](H005/Cooling.png)

![Quick Graphics running on KWin Wayland](H005/Quick-Graphics.png)

### Outstanding requirements

- Hardware execution remains out of scope. Apply, activation, retry, startup and
  resume or charger reapplication, direct OS power and brightness actions, and
  Panel Overdrive writes remain inactive. No permission or service changes.
- A later writer must validate fresh limits and the starting firmware pair,
  sequence requests, retain restart state and classify actual readback results.
  Firmware fan updates, keyboard changes and CPU, RyzenAdj and GPU execution
  still require separate authorization and testing.
- The shortcut works while the app has focus. Desktop-wide registration belongs
  to the desktop. Compositors may ignore placement requests. Opacity applies
  to the Quick backdrop. The guest uses a test tray watcher and software rendering.
  Physical FA617NT readback, real Plasma integration and hardware changes were
  not tested. No branch other than Ground-Master was pushed and no release
  was promoted.

## H007 · Inspection corrections and virtual verification · 2026-12-25

**Complete for the read-only objective.** Corrected all 19 findings from H006, including six high, eight medium and five low priority issues. H006 was inspection only. Its findings are preserved by ID in the [disposition table](H007/Findings.md). The two separately approved choices remain in effect. A GPU performance mode can be saved independently of an invalid cap. Local profiles continue to use `fa617nt-v1.tsv`.

[Source commit](https://github.com/Hieraphant/OmaAsus/commit/11f00e112f3ea421afbaf8998b04170e0ebf564f) · `11f00e112f3ea421afbaf8998b04170e0ebf564f`
[Reusable telemetry](https://github.com/Hieraphant/OmaAsus/tree/11f00e112f3ea421afbaf8998b04170e0ebf564f/Development-and-Tracking/Latest-Build/telemetry) · [Application](https://github.com/Hieraphant/OmaAsus/tree/11f00e112f3ea421afbaf8998b04170e0ebf564f/Development-and-Tracking/Latest-Build/src) · [Renderer patch and provenance](https://github.com/Hieraphant/OmaAsus/tree/11f00e112f3ea421afbaf8998b04170e0ebf564f/Development-and-Tracking/Latest-Build/vendor)

### Implementation coverage

- **Dashboard and shared readings** distinguish unavailable, stale, sleeping, stopped and recovered inputs. The header and common preference warning remain visible in Quick and Sources. One acquisition worker supplies both windows.
- **Processor** keeps focus on the same power input during reflow. First drags and typed MHz work. Validation checks live and saved limits and rejects incompatible EPP requests without dropping existing fields.
- **Graphics and Cooling** validate PPT identity and directly read both RX cap endpoints. Runtime and detail ages are distinct. Mode, preview and saved fan state share one curve parser. Both fan peaks appear in Quick.
- **ASUS** separates temporary firmware animation requests from persistent local overrides. Saving brightness preserves the selected effect and speed. An unknown maximum blocks brightness edits. GPU Mode, read-only SAG and firmware transition previews remain independent.
- **Settings and Quick** include scoped Clear and Undo actions, collision-safe generated names, isolated shortcut capture and compact layouts. The Wayland renderer no longer waits on a covered window. Trayless Quick and manually minimized Main were restored in KWin.

### Results

| Review | Result |
| --- | --- |
| [All 100 checklist rows](H007/Checklist.md) | 73 covered, 27 partial with execution or device verification outstanding |
| [Build and verification](H007/Verification.md) | Matching release binaries across two targets. 40 telemetry and 50 application tests passed. Isolated configuration recovery passed. |
| [Regression kit](H007/Regression-kit.md) | 84 tab checks, 131 control clicks, 243 offscreen renders, simulation and eight injected scenarios. 4,658 observed opens across 1,498 unchanged fixture files. |
| [Running windows and edge cases](H007/Screenshots.md) | All 12 views on QEMU TCG and KWin Wayland. Window stacking, expansion, tray, single-instance routing, profile menu, restoration and Quit passed. |

![Processor on the virtual desktop](H007/Processor.png)

![Quick Settings on the virtual desktop](H007/Quick-Settings.png)

### Outstanding requirements

Live hardware Apply, verification and selective Retry, startup and reapply actions, restart continuation, permission handling and physical FA617NT testing remain deferred. This run used the test tray watcher and a private Wayland session. Full Plasma behavior remains unverified. If activation is ignored, the one-time native window replacement can reset scroll position or focus. No hardware writes, privilege changes or release promotion occurred.

## H008 · Simulated execution and paired presentation · 2026-12-25

**Complete in simulation.** [Source commit](https://github.com/Hieraphant/OmaAsus/commit/093e1ba0cc46ba8ad5f856b45835396831ccea66) · `093e1ba0cc46ba8ad5f856b45835396831ccea66`

The [execution library](../../Latest-Build/execution) depends only on [shared telemetry](../../Latest-Build/telemetry). It adds no third-party dependencies. Only `omaasus --simulate` enables virtual devices. Its preferences live in a separate simulation directory. All six pages share their session with Quick.

### Implementation coverage

- Dashboard and Settings run saved requests, show individual outcomes and let either window retry only affected settings. Apply at startup and reapply on simulated resume or charger change default off. Manual OS mode stays independent.
- Processor, RyzenAdj, both GPUs and both fans validate requests against the latest shared readings. A failed fan request holds a dependent increase. Unrelated requests may proceed. A command without readable confirmation stays unverified.
- ASUS checks all six routes between Integrated, Hybrid and Ultimate. A pending restart keeps the last confirmed mode until simulated restart and readback. SAG remains informational. Temporary keyboard effects and saved lighting overrides are separate.
- Both window trees draw the same sample before advancing while the acquisition worker continues collecting history. The visible window can proceed if the other surface stops drawing.

### Evidence

| Check | Result |
| --- | --- |
| [Checklist](H008/Checklist.md) | 73 previous results retained. Simulated execution covers 26 of the 27 previously partial rows. Item 100 still needs the CLI and physical device access. |
| [Release verification](H008/Verification.md) and [test results](H008/Tests.txt) | 66 matched inputs on Building-grounds. Testing-Ground passed 15 execution, 40 telemetry and 62 application tests. Both guests used the same byte-verified release executable. |
| [Desktop captures](H008/Screenshots.md) and [replay](H008/Desktop-replay.md) | All six paired views on KWin Wayland. Verified startup, injected failure, selective Retry from Quick, restart confirmation and tray Quit. |
| [Process measurements](H008/Performance.md) and [reproduction](H008/Performance-Verification.md) | Four 60-second runs at 2 Hz. Both visible averaged 89.75% of one emulated CPU and 24.82 MiB PSS. Median first visible Main frame was 723.3 ms across five launches. |
| [Displayed timing](H008/Performance.md#display-timing-with-both-dashboards-visible) | 177 paired sample IDs and zero one-sided IDs inside the measured ranges. Median display gaps between windows were 465.0 ms at 1 Hz, 39.6 ms at 2 Hz and 35.1 ms at 5 Hz. |

![Main and Quick after selective Retry](H008/Recovered.png)

### Outstanding requirements

The software-rendered guest showed only 43 of 99 interior IDs at 5 Hz and a large presentation gap at 1 Hz. Shared IDs do not guarantee simultaneous display. Native performance remains unmeasured. Firmware checkpoints are in memory. Real reboot continuation, system event delivery, CLI and helper integration, authorization and physical verification remain outstanding. No hardware writes, privileged operations or release promotion occurred.

## H009 · Hardware backend and desktop verification · 2026-12-25

**Implemented and verified with isolated devices. Physical execution stays disabled.**

[Source commit `e306368b2eec32427b7fc831a81f850bbae58599`](https://github.com/Hieraphant/OmaAsus/commit/e306368b2eec32427b7fc831a81f850bbae58599) · [Reusable hardware library](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build/hardware) · [Shared planner and simulator](../../Latest-Build/execution)

| Check | Result |
| --- | --- |
| [Item 100 and related requirements](H009/Coverage.md) | Added an independent Rust device backend, CLI, D-Bus helper, policy definitions, fresh validation, readback and selective recovery. Kept physical entry points disabled and retained both simulator and mock CLI. No new third-party packages. |
| ASUS GPU Mode | All six directed transitions tested between Integrated, Hybrid and Ultimate. Manual only. Stop on error or inconsistent readback. Use the recorded boot identity and explicit verification after a MUX change. No GPU Mode in profiles or general Retry. SAG remains read-only. |
| [Release checks](H009/Verification.md) and [test output](H009/Tests.txt) | 85 matched inputs on Building-grounds. Testing-Ground passed 153 release tests and one private-bus test with mock authorization, device responses and OS power service. The timed GUI matched the final build byte for byte. |
| [Performance](H009/Performance.md) and [reproduction](H009/Performance-Verification.md) | QEMU TCG, three vCPUs, 2560 MiB, KWin Wayland, software rendering. Four 60-second runs at 2 Hz. Both Dashboards averaged 51.23% of one emulated CPU and 25.47 MiB PSS. Median visible startup was 578.5 ms across five launches. |
| [Composited samples](H009/Measurements.txt) and [screenshots](H009/Screenshots.md) | One minute per page and rate on Dashboard and Processor at 1, 2 and 5 Hz. All 959 interior IDs appeared on both surfaces. Each page delivered 300 of 300 at 5 Hz. |

### Outstanding requirements

The 1 Hz Dashboard presentation gap remains measurable at 170.9 ms median and 390.9 ms p95. The short H008 control and the longer H009 measurement differ in duration. Full native performance is unknown. The [documentation decisions](H009/Coverage.md#documentation-decisions) record boost scope, numerical EPP and MUX visibility before restart. System service installation, real authorization, live GUI dispatch, firmware timing and physical readback require later authorization. No physical writes, privileged operations or release promotion occurred.
