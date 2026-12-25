# Qt harness · Build register

## QH-01 · 2026-12-18

**Baseline** [FA617NT at 477b39d](https://github.com/Hieraphant/OmaAsus/commit/477b39dc89c9d5180dd8d9cc045343ac0c9f5f09). This experiment lives on `Qt-Harness`. It preserves the original [checklist](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html), hardware paths and reference source. No release promotion or hardware testing has occurred.

| Checklist references | Delivered in this experiment | Still open |
|---|---|---|
| shared-6c5bc5ad, win11-88dbe843, win11-01231fb7 | Two top-level windows, six ordered tabs, independent navigation, expand to the selected page and wrapped Quick headers | The four device pages are read-only placeholders. No helper is running. |
| shared-08eead00, win10-847ad5f2 | Shared 1–5 Hz timer, 2 Hz default, 60 simulated samples, separate CPU Tctl and GPU edge traces, loads, fan RPM, APU package and RX draw | Real sensor sources, missing or stale samples, readback and independent APU scheduling |
| win10-b760c4f6 | Left, top center and right placement requests, width, maximum height, margin and opacity | Verify placement, focus, opacity and DPI on Plasma Wayland |
| win10-9d8ca56c, quick-shortcut | Tray menu, profile choices, window actions, explicit quit, shortcut recorder, single-instance launcher and tray-less recovery | Live tray host, global key delivery, conflict and cancellation checks, session-bus forwarding |
| win11-d4a87942, win11-7a2504a9 | A shared profile selection and keyboard brightness draft exercise cross-window updates | Profile persistence, saved overrides, apply, retry and OS power controls |

## Build and verification

The [build instructions](../../../README.md) use CMake and Ninja. The test environment was Debian 13 x86-64 with GCC 14.2, Rust and Cargo 1.85.1, Qt 6.8.2, LayerShellQt 6.3.4, KF6GlobalAccel 6.13 and CMake 3.31.6. Tools were staged in the build workspace. No installation on the target laptop was performed.

| Check | Result |
|---|---|
| Release with KDE adapters | Linked successfully. The executable was 135,640 bytes excluding shared libraries and plugins. |
| Debug with ENABLE_PLASMA=OFF | Linked successfully without the KDE adapters. |
| Rust unit tests | Three passed in both builds. They cover supported ranges, invalid input and deterministic samples. |
| Qt offscreen, software backend | Five functional cases passed in both builds, plus setup and cleanup. The cases cover navigation, shared state, compact geometry at 360/560/640 px, the queued startup action and tray-less window lifecycle. |
| QML lint | All nine QML files passed qmllint. |
| Private session bus | Skipped on both builds. This environment denies Unix sockets before dbus-daemon starts. The isolated test remains enabled on hosts with the prerequisites. |
| Real hardware and comparison with Iced | Pending on the same FA617NT Plasma desktop. |

Two defects were caught during development. The profile column could compress the graph to a sliver, so the layout now reserves proportional space and the test checks the resulting graph width. The service could also advertise its name before the launch object was ready. The launcher now publishes the object first and queues early requests until both windows exist.

[Dashboard](dashboard.png) and [Quick at 360 px](quick-narrow.png) were captured from the release Qt test using the embedded UI and Rust simulation. They demonstrate the software renderer. Real compositor behavior remains open.

## Dependency decisions

- Cargo builds one Rust static library with no external crates. A small C interface passes settings and samples by value. This keeps the trial independent of a Rust binding generator. Future hardware work would need a separate design decision on the binding approach.
- Qt Quick and QML render the two surfaces. Qt Widgets supplies the tray, context menu and shortcut recorder. Qt DBus supports the session launcher and desktop service discovery.
- The QML files and SVGs are compiled into resources. The system supplies the image, QML and platform plugins. This is a dynamic Linux build using glibc.
- LayerShellQt is limited to Quick on KWin Wayland. KF6GlobalAccel handles optional shortcut assignment. Neither is required for the plain Qt build. Qt Test is a test-only dependency.
- No hardware clients, compatibility daemons, privileged helper, Rust binding crates or Kirigami were added.

## QH-02 · Investigation corrections · 2026-12-25

Refreshed all seven GitHub branch references. Each carried checklist blob
`e2296160f03c7350550e8b2e6d6b6883ca0d60bd`. Started from
[Qt-Harness bf6dbc7](https://github.com/Hieraphant/OmaAsus/commit/bf6dbc7ed300ef2dc16e4c97cb99a8204d87e756).
The prior investigation patch applied to a clean export of this revision.

- The temperature plot includes the full visible history in both windows.
  The native regression kept 24.5, 95.5 and 104.5 °C in range after a cooler
  sample. The default 30–80 °C axis remains the minimum span.
- Repaired the seven outdated guide paths, including archive generation
  and the disposable installation test. The documented full build requires
  both KDE adapters. The package checks use the [installed software
  baseline](../../../Install-Build-Directions/Installed-Software.md) and
  keep rustup. Removed Cargo lock enforcement from build and tests.
- Compiled the release in a Debian 13 x86-64 workspace with GCC 14.2,
  CMake 3.31.6, Ninja, Qt 6.8.2, LayerShellQt 6.3.4, KF6GlobalAccel 6.13
  and Rust/Cargo 1.85.1. The original simulation, recorder, window and
  125% scale suites passed. The private launcher test skipped because
  the Unix socket preflight returned EPERM. The archive test rejected
  corruption and passed install, menu validation, update and removal
  with the compiled executable. No physical hardware or release promotion.

## QH-03 · Qt6 and shared H003 telemetry · 2026-12-25

**Read-only integration built and tested.** [Qt implementation
d231a3f](https://github.com/Hieraphant/OmaAsus/commit/d231a3fc4dd1932fea0f5b369a4e7a53689ac1c0)
follows the [investigation fixes](https://github.com/Hieraphant/OmaAsus/commit/7d539cd8696a79da258b9231e6149f5f78318a54).
Only `Qt-Harness` was updated.

**Ground-Master source SHA** [70cfabc228c3411e43e28912e9d1dfcc5fbcdf9e](https://github.com/Hieraphant/OmaAsus/commit/70cfabc228c3411e43e28912e9d1dfcc5fbcdf9e).
GitHub history and the [H003 completion entry](https://github.com/Hieraphant/OmaAsus/blob/b88f2725d2d77ec757fc7574986114889ece132f/Development-and-Tracking/Registers/Build-Register-Tracker/BUILD.md)
agree. The later commit `b88f272` changed only the register. The
[manifest](../../../core/Cargo.toml) and [lockfile](../../../core/Cargo.lock)
pin the source. Compared Cargo's checkout of `Development-and-Tracking/Latest-Build/telemetry`
byte for byte with the Git archive. The [hardware paths](../../../Verified-Hardware-and-Checklist/Hardware-Paths),
[installed software](../../../Install-Build-Directions/Installed-Software.md)
and [revised checklist](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html)
match Ground-Master. H002 served as an early interface check in scratch only.

### Data flow and dependencies

- One [Qt session](../../../desktop/session.cpp) owns one Rust feed for the process.
  The [bridge](../../../core/src/lib.rs) runs H003 on Tokio with one runtime
  worker. Main and Quick report visible pages and one rate, initially 2 Hz
  and adjustable from 1 to 5 Hz. H003 owns all reads, caching, source
  schedules, validation, history, peaks and section membership.
- The display timer checks the latest immutable snapshot every 100 ms while
  a window is visible. A new publication can arrive without a new native
  sequence. The bridge also refreshes ages every 500 ms between publications.
  Qt copies borrowed values before notifying either window. Hiding both
  stops presentation. H003 continues with background demand. Explicit
  Graphics and ASUS refreshes join the next native poll.
- The two direct Rust dependencies are `fa617nt-telemetry` 0.1.0 and Tokio
  1.53.1. The runtime feature reuses the library's Tokio. H003 uses zbus
  5.19.0. All 77 registry entries match versions and checksums in H003's
  workspace lockfile. No Iced, ksni, binding generator, additional desktop
  package, second hardware reader or new service was added.
- Existing Qt Quick, Widgets and D-Bus integrations, tray, launcher, shortcut
  recorder and positioning adapters remain in place. The [guide](../../../Install-Build-Directions/Current/BUILD.md)
  uses the installed rustup toolchain and the three Qt/KDE development packages
  identified in QH-02. Uncached builds fetch the pinned Git source and crates.

### Reading coverage

| Surface | Readings and behavior in both windows |
| --- | --- |
| Dashboard · win01 | CPU Tctl and both GPU edges with gaps, separate load and clock pairs, independent tachometers and observed peaks, auxiliary temperatures by sensor. THM core pairs with native package, APU skin with APU PPT, dGPU skin with RX draw. Separate PPT fast history, STAPM limit, report age and helper presence. |
| Processor · win02 and win03 | CPU identity, topology, per-thread load, clocks, preferred cores, frequency policies and Tctl history. Eleven RyzenAdj LIMIT/VALUE pairs, report metadata, StapmTimeConst, SlowPPTTimeConst and kernel PMF STT_MIN_LIMIT. PROCHOT recovery and the performance command have no reliable readback. |
| Graphics · win04 | Separate 680M and RX 7700S PCI identities, runtime state, age, activity, labeled sensors, measured clocks, power, memory, links, driver modes and DPM tables. 680M voltage and package inputs stay separate from RX draw, direct min/max, current and default caps. Suspended RX readings leave gaps. |
| Cooling · win05 | Independent CPU and GPU RPM, stopped, stale and unavailable readings, observed peak bars, active ASUS table, per-fan modes and all eight threshold/duty pairs per fan. |
| ASUS · win09 and win06 | One read-only GPU Mode indicator follows the fresh firmware pair. Integrated, Hybrid and Ultimate correspond to (1,1), (0,1) and (0,0) in dgpu_disable, gpu_mux_mode order. Missing or invalid evidence selects no mode. BIOS Smart Access Graphics uses byte 4 of a unique EFI variable. Panel Overdrive, keyboard brightness, maximum, effect, speed and persistence are independent. |
| Settings · win10 | System, board, BIOS, kernel, CPU, both GPUs, battery, power supplies, sensor sources, fans, keyboard, config, helper files and service presence. Shows the in-memory app profile and sampling rate. OS power mode remains untracked. |
| Quick · win11 and shared | All six page routes, independent navigation and shared drafts. Quick Dashboard adds RX cap and bounds, brightness and maximum. Sources shows origin and age. Field errors, stale state and last success remain local to the affected reading. |

### Verification

A clean Debian 13 x86-64 workspace used Rust and Cargo 1.101.0, GCC 14.2,
CMake 3.31.6, Ninja 1.12.1, Qt 6.8.2, LayerShellQt 6.3.4 and KF6GlobalAccel
6.13.0. Build tools were staged in the workspace. The final builds used
stable Rust without diagnostic overrides. The Git dependency was cached from
the refreshed clone and registry sources were checked against Cargo checksums.
Both builds used Release, testing enabled and both Plasma adapters required.

| Check | Result |
| --- | --- |
| Full Release | All targets and the optional workload linked. The executable was 16,388,496 bytes. Dynamic linkage included both Plasma adapters. |
| Rust | 36 standalone H003 tests and 2 Qt bridge tests passed. Rust formatting and lint of all 11 QML files passed. |
| Qt | All 14 window test entries passed including setup and cleanup. The recorder and scaled suites passed. Additional 125% checks passed for routes, firmware, sensor recovery and opacity. |
| Projections | Every one of the 194 distinct fields emitted in the H003 simulation was routed to a data row across the six tabs in each window. Checked Quick at 360 px and geometry at 360, 560 and 640 px. This count includes unavailable fields and varies with the source. |
| Shared acquisition | Inotify counted CPU fixture opens over 2.1 s per window configuration. Main alone and both windows recorded 2/2 at 1 Hz, 4/4 at 2 Hz and 10/11 at 5 Hz, within one sample of target. No monitored writes. A 1.15 s Qt stall preserved worker history. Hiding both windows stopped presentation and reopening resumed from the latest snapshot. |
| Fixture changes | Checked three firmware modes, invalid and missing pairs, independent BIOS On/Off, ambiguous, short and invalid EFI data, keyboard readback, and refresh from either window. Checked RX sleep, cap loss and recovery, auxiliary sensor removal, zero RPM, stale errors and chart bounds of 24.5–104.5 °C. |
| APU | The supported Rembrandt fixture decoded 60 s and 8 s timing values. A separate PMF fixture returned 145.125 W. Removing the report marked it stale, broke its trace and preserved PMF. A partial report recovered only the available fields. No mailbox operation. |
| Startup and packaging | Invalid, empty, root and conflicting fixture arguments exited with code 2. Quick started in fixture mode. The disposable installation check rejected a corrupt archive, then passed install, desktop entry validation, update, removal and preservation of unrelated files. |
| Rebuild | The [verification runner](../../../tests/verify.py) with `--offscreen` passed on a clean export of Qt tree `e9d8f6ad26d2f05f0e99fbf00ab0053b02d6c12a` with no local Git history or adjacent framework checkout required. It rebuilt Release and repeated all four offscreen suites, packaging and measurements. |

The software-rendered simulation reached first swap in a median 185.8 ms over
seven starts. Ten-second samples measured 48.54 MiB PSS and 1.19% CPU with
both windows hidden, 50.91 MiB and 3.57% with the release Dashboard, and
60.41 MiB and 7.91% with both windows open. The hidden and two-window runs
used the workload executable. These are sandbox measurements.

### Remaining checks and boundaries

- The launcher CTest skipped and the private KWin runner exited 77. Unix
  stream socket creation returned EPERM. Session-bus forwarding, live tray
  restart, Wayland anchoring, real shortcut delivery and physical DPI remain
  open. The queued launcher action and shortcut dialog passed in-process.
- No live collection or physical FA617NT verification was performed.
  Simulation is the default. `--fixture` and `--read-only` are mutually
  exclusive. Live H003 runs `/usr/local/bin/ryzenadj --info --dump-table`.
  The installation baseline sets mode 4755 with root ownership. A live
  report can therefore have privileges beyond the desktop user. Only the
  offline modes were used here. The owner's STT_MIN_LIMIT verification
  remains separate from the PMF fixture result.
- Hardware control, saved profiles, Apply, Retry and restart actions remain
  outside this read-only objective. There were no hardware writes, privileged
  hardware operations, system installations, tags or release promotion.

## QH-04 · Release captures and virtual desktop · 2026-12-25

Verified the [QH-03 application](https://github.com/Hieraphant/OmaAsus/commit/d231a3fc4dd1932fea0f5b369a4e7a53689ac1c0)
from [checkout 6877644](https://github.com/Hieraphant/OmaAsus/commit/68776445fda73ce8207eb19b9d5e1a3722c5a03b)
with the same H003 pin `70cfabc228c3411e43e28912e9d1dfcc5fbcdf9e`.
The release executable, production sources and application dependencies
are unchanged. This follow-up retains the test tools and procedures.

### Release screenshots

The [standalone Qt capture plugin](../../../tests/capture/README.md) loaded
into the running `omaasus-qt` release. It clicked all six tabs in main
and Quick and captured their actual client areas with the Qt 6.8.2 software
renderer. The run produced 37 original PNGs across 12 window and page
combinations, including overlapping scroll positions. The 1× screen
was 1920 × 1200, main was 1280 × 1024 and Quick was 560 × 1040.
The separate offline gallery and ZIP were checked against all 37 images.
Default H003 simulation ran continuously at 2 Hz. Missing simulated
fields stay unavailable. Desktop services were disabled for these
offscreen captures.

### Virtual desktop

Reproduced the [earlier assessment](Qt-Assessment.md) with the
[offline guest procedure](../../../tests/tcg/README.md). Only the test
environment needs the [Debian package cache](../../../tests/tcg/debian13-amd64.sha256).
Verified all 35 add-on archives against the signed Debian 13.8 indexes.
Staging rejected a corrupt archive and refused to reuse an existing
output directory. A clean extraction produced a bootable initramfs. QEMU 10.0.13 ran Linux 6.12.117 under TCG with no
network, disk, host share or hardware passthrough. The desktop ran as UID
1000 with no effective capabilities. KWin 6.3.6 exposed a 1280 × 800
Wayland output on a private session bus.

| Check | Observed result |
| --- | --- |
| Host | Recorder, telemetry, windows and scaled passed. The launcher skipped because AF_UNIX returned EPERM. Its offscreen and Wayland paths both passed on separate private guest buses. |
| Release windows | KWin observed main and Quick from the same release PID. Quick measured 560 × 768 at (704, 16), leaving a 16 px margin on the top, right and bottom. |
| [Placement](../../../tests/desktop.cpp) | Both windows exposed and the Quick grab succeeded. The Wayland trace verified anchors and 12 px margins. The [KWin observer](../../../tests/tcg/geometry.js) confirmed the 360 × 410 panel at (12, 12), (460, 12) and (908, 12). The test waits for the compositor at each position. |
| Shortcut | The real editor and KGlobalAccel registered a key. Cancellation and a rejected conflict retained it. Local activation and a service-delivered `toggle-quick` each toggled visibility. Clearing removed the binding. All four Qt desktop entries passed, including setup and cleanup, with zero skips. |
| [Single instance](../../../tests/launcher.sh) | Quick-first launch, ShowMain and ToggleQuick succeeded. Four repeated main and Quick launches retained the same D-Bus owner. |
| [StatusNotifier](../../../tests/tray.py) | The simulated watcher and host registered one item. Both activation methods replied. Watcher and host loss withdrew the item. Re-registration preserved Performance. Quit released both names. A fresh simulation restarted and quit cleanly. |

The guest compared both SHA-256 digests before launch. The QEMU runner
also checked the guest exit marker and KWin frame records. Both exited 0.

| Release target | SHA-256 |
| --- | --- |
| `omaasus-qt` | `e93815feba728e724b32d24f355c6a9c3d0c80e8941834a28ab1926d740c2f7f` |
| `desktop-test` | `361fb09003d6e0d32b1509378564bef20d4c8e59cd5ea793b71731947eec6858` |

A repeat run caught a transient D-Bus UnknownMethod during tray withdrawal.
The test now retries until the interface, object or owner is gone. KWin
logged a missing applications menu and a thread-storage warning on exit
in the minimal guest. These checks cover the virtual session. A full Plasma
panel, physical keyboard delivery, monitor scaling, blending and live
FA617NT telemetry remain unverified. No host installation, hardware writes,
privileged hardware operations or release promotion occurred.

## QH-05 · Six pages and Quick · 2026-12-25

**Complete for monitoring, local editing and virtual desktop verification.**
The [Qt implementation](https://github.com/Hieraphant/OmaAsus/commit/fc83e75b7eae0cec35056b7e67bd1d4ae6c78d8e)
is `fc83e75b7eae0cec35056b7e67bd1d4ae6c78d8e`. The release was built
from tree `ea62b25c93cfea06fb8b9c7ff11135409278264c`. The follow-up
commit adds this record and the images. Hardware execution remains inactive.

[Checklist v3](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html)
contains 100 items across eight groups. Its blob is
`e2296160f03c7350550e8b2e6d6b6883ca0d60bd`. The
[hardware paths](../../../Verified-Hardware-and-Checklist/Hardware-Paths/)
and [installed software](../../../Install-Build-Directions/Installed-Software.md)
remain unchanged.

### Running release

![QH-05 release on KWin Wayland with Dashboard and Quick](QH-05/QH05-Desktop.png)

The [offline guest capture](../../../tests/tcg/README.md#capture-dashboard-and-quick-together)
shows the unmodified release in default simulation at 2 Hz. KWin Wayland
reported PID 174 for both windows and the private D-Bus owner matched.
Main was 1180 × 1010 at (16, 16). Quick was 560 × 1040 at (1224, 16).
The guest recorded the entire 1800 × 1080 display. Xvfb provided KWin's
in-memory output. The Qt client used Wayland. The serial receiver verified
the PNG against guest SHA-256
`99e2431e6368235da600ac07bd5796f75d6f92c94e77c995028ee9bd9c9a1994`.

The remaining images are [Qt offscreen captures](../../../tests/capture/README.md)
from the same release binary. Main is 1280 × 1024 and Quick is 560 × 1040.
The capture plugin clicked each tab and scrolled under the fixed header.
Desktop services were disabled in this session. Readings change between
shots. The original gallery and ZIP include all 29 page views and the
guest display. This register retains the 12 opening views and 10 additional
views. Lower Settings inventory captures with scratch paths stay in the
separate gallery.

| Page | Main window | Quick |
| --- | --- | --- |
| Dashboard | [Overview](QH-05/Main-1-Dashboard.png) · [Sensors](QH-05/Main-1-Dashboard-scroll-01.png) | [Overview](QH-05/Quick-1-Dashboard.png) · [Power](QH-05/Quick-1-Dashboard-scroll-01.png) · [Sensors](QH-05/Quick-1-Dashboard-scroll-02.png) |
| Processor | [Policy and history](QH-05/Main-2-Processor.png) · [Cores and limits](QH-05/Main-2-Processor-scroll-01.png) | [Policy](QH-05/Quick-2-Processor.png) · [Cores](QH-05/Quick-2-Processor-scroll-01.png) · [APU](QH-05/Quick-2-Processor-scroll-02.png) · [Limits](QH-05/Quick-2-Processor-scroll-03.png) |
| Graphics | [Both AMD devices](QH-05/Main-3-Graphics.png) | [680M and RX](QH-05/Quick-3-Graphics.png) · [RX cap](QH-05/Quick-3-Graphics-scroll-01.png) |
| Cooling | [Fans and curve](QH-05/Main-4-Cooling.png) | [Fan selection](QH-05/Quick-4-Cooling.png) · [Curve](QH-05/Quick-4-Cooling-scroll-01.png) |
| ASUS | [Platform and lighting](QH-05/Main-5-ASUS.png) | [GPU Mode](QH-05/Quick-5-ASUS.png) · [Keyboard](QH-05/Quick-5-ASUS-scroll-01.png) |
| Settings | [Helper, profiles and Quick](QH-05/Main-6-Settings.png) | [Helper and profiles](QH-05/Quick-6-Settings.png) |

### Source and dependencies

Ground-Master recorded H005 during development. The
[H005 register](https://github.com/Hieraphant/OmaAsus/blob/319c48ba410398f50777755568e7433835d3a9ae/Development-and-Tracking/Registers/Build-Register-Tracker/BUILD.md)
identifies [source a18b575a47cca95650680072ace50d35c5164a2b](https://github.com/Hieraphant/OmaAsus/commit/a18b575a47cca95650680072ace50d35c5164a2b).
Verified telemetry subtree `fbc61664f90a114f8aedcc58bdb8936c49160725`.
The [Cargo manifest](../../../core/Cargo.toml) and lockfile pin that
source. H005 adds a fuller simulation and a coalesced inventory and
service refresh. The Qt [bridge](../../../core/src/lib.rs) delegates
Re-check and manual GPU transition planning to the shared Rust APIs.

The two Qt windows share one [Session](../../../desktop/session.cpp),
one feed, one history and one [profile store](../../../desktop/profiles.cpp).
Rust still owns every hardware reader, sample schedule and data route.
Qt resolves the published fields, draws the charts and edits local requests.
No Iced application build or additional runtime dependency is required.
Cargo still has 77 registry entries. No lock enforcement is used.

### Checklist coverage in Main and Quick

| Group | Implemented and verified scope |
| --- | --- |
| Dashboard · win01 | Active profile, helper and last apply are distinct. CPU Tctl and two PCI-specific edge histories, two load trends with clocks, separate RPM bars and peaks, core and skin pairs, native package, APU PPT, RX draw, STAPM limit, report age, PPT fast graph and auxiliary temperatures. Missing values break only their own series. |
| Processor · win02 and cpu-boost | CPU identity, AMD P-state, governor, Powersave-gated EPP and custom values, independent boost and SMT, current MHz bounds, per-thread speeds and load, preferred stars and Tctl history. CPU Revert and Save are independent of power requests. |
| Power · win03 | Processor includes APU readings and a responsive 15-field grid, five columns on wide layouts. Eleven LIMIT and VALUE pairs, STT minimum, two time constants, PROCHOT with no readback and a deselectable behavior choice. Save, Load and Clear stay local. |
| Graphics · win04 | 680M at 0000:78:00.0 and RX 7700S at 0000:03:00.0 have separate readings, eight mode choices and PCI-keyed drafts. Whole-watt RX caps require fresh bounds. Save mode only preserves an invalid cap draft and the prior saved cap. Details show PCIe, memory, clock tables, voltage, RX thermal thresholds and SmartShift. Refresh uses the shared graphics group. |
| Cooling · win05 | Active ASUS table, fan modes, both RPM readings, observed peaks, separate fan presets and an eight-point editor. Group drag maintains 1 °C spacing and nondecreasing duty across 0–100%. Arrow keys adjust points. Release saves locally and shows rounded PWM. A custom curve clears as one setting. |
| ASUS · win09 and win06 | GPU Mode follows the confirmed firmware pair. Preview uses the shared Hybrid path, interruption and restart warnings, Cancel and invalidation on changed readback. SAG is informational. Panel Overdrive shows readback. Brightness, effect and speed are independent local selections. |
| Settings · win10, win07, quick-shortcut and saved-clear | Helper and manual guide, non-activating Re-check, inventory, power-profiles-daemon availability, sampling, placement, size, opacity, shortcut recorder, tray and Quit. Inspect, create, duplicate, rename, activate locally, select default and delete custom profiles. Clear one or all and Undo preserve drafts. |
| Quick and shared · win11 and shared | Six wrapped tabs, independent scrolling and navigation, expand to the current page, shared drafts, active profile, preview and sources. Both Dashboards expose manual OS mode separately. Startup and resume or charger automation are off. |

Simulation and fixture profiles last for the process lifetime. In explicit
live mode, only saved settings, names and the default persist in the Qt
config directory via atomic replacement. Tests exercised persistence against
temporary files without starting live collection. Drafts, undo, activation
and manual OS mode stay out of the file. The Ground-Master file is untouched.

### Build and verification

A fresh [Release build](../../../Install-Build-Directions/Current/BUILD.md)
used Debian 13 amd64, GCC 14.2, Qt 6.8.2, CMake 3.31.6, Ninja 1.12.1,
Rust and Cargo 1.101.0, LayerShellQt 6.3.4 and KF6GlobalAccel 6.13.
Both Plasma adapters were required. Built all targets and the optional
workload target with offline Cargo after populating the cache. The capture
plugin and the guest tools are test-only.

| Verification | Result |
| --- | --- |
| Rust and QML | All 38 tests of the exact exported H005 telemetry crate and 3 Qt bridge tests passed. Rust formatting, Clippy with warnings denied and qmllint passed. |
| [Host windows](../../../tests/smoke.cpp) | 17 Qt entries passed with warnings treated as failures. Each window exposed all 411 simulated fields. The recorder and 1.25× scale suites passed with 3 entries each. The host launcher skipped because AF_UNIX returned EPERM. |
| Acquisition | In 2.1-second fixture intervals, main alone and both windows recorded 2/2 opens at 1 Hz, 4/4 at 2 Hz and 10/11 at 5 Hz. No fixture writes or second polling stream. History gaps, missed RyzenAdj data, stale recovery, zero RPM and firmware changes were exercised. |
| Local editing | Cross-window text focus across samples, profile isolation, atomic save and reload, damaged file preservation, GPU bounds and mode-only saves, keyboard selections, preview cancellation and grouped fan drag to 100% passed. |
| [Distribution fixture](../../../tests/distribution.py) | Corrupt archive rejection, desktop entry, per-user install, help, update, removal and unrelated-file preservation passed in a disposable home. |
| [Virtual desktop](../../../tests/tcg/README.md) | Offline QEMU 10.0.13 TCG, Linux 6.12.117, KWin 6.3.6, private buses, UID/GID 1000, zero effective capabilities. The launcher passed on separate offscreen and Wayland guest buses. All 5 Qt desktop entries passed with zero skips, including all 12 tab and window combinations in the shared Qt test target. |
| Placement and shortcut | At 1280 × 800 the release Quick measured 560 × 768 at (704, 16). KWin verified 360 × 410 at (12, 12), (460, 12) and (908, 12). KGlobalAccel registration, cancel, conflict, local activation, service delivery and clear passed. |
| Single instance and tray | Four repeat launches retained one owner. Simulated StatusNotifier activation, withdrawal, re-registration, retained Performance, Quit, name release and fresh launch passed. Both QEMU runs and guest exit markers returned 0. |

Both guest boots checked the host release SHA-256 values before running.

| Target | SHA-256 |
| --- | --- |
| `omaasus-qt` | `11a49ab6d8b964d8535f52adcc0dc61482dff4620f5b34d1afea7dce692e36ce` |
| `desktop-test` | `7c1bec1ff8c685e43561c13d904f6f26a2b80b13793e8582a42eac0c606801f9` |

### Outstanding requirements

- Hardware Apply, selective Retry, command conversion, write/readback
  comparisons, helper installation, firmware changes, pending restart
  tracking, OS mode, keyboard writes and automatic reapply require the
  future execution framework. No successful application is implied.
- Verify physical FA617NT telemetry and device-specific bounds separately.
  Live RyzenAdj can execute with elevated privileges under the installation
  baseline. No live mode, privileged hardware operation or hardware write
  was used here.
- The guest uses software rendering and a simulated tray host. A physical
  Plasma panel, keyboard events, display scaling and focus on real monitors
  remain unverified. The minimal guest logged a missing applications menu
  and a thread-storage message at compositor shutdown.
- No release promotion or changes to other branches.

## QH-07 · Saved settings and checklist verification · 2026-12-25

[Implementation 2e825ef76c6001fa02f58711b30599bbdc8234ba](https://github.com/Hieraphant/OmaAsus/commit/2e825ef76c6001fa02f58711b30599bbdc8234ba)
on `Qt-Harness` follows `fc5a0b53c59a5f9ab5aa832d27124630f73731a8`.
This register update adds inspection evidence only.

**All 20 ranked QH-06 findings addressed** across four high, ten medium
and six low priorities. [Finding dispositions](QH-07/Findings.md) include
the separate X3 execution follow-up. The [coverage file](QH-07/Coverage.csv)
matches all 100 IDs and expected texts against the embedded checklist data.
Each row names the virtual observation, evidence and remaining scope.

| Coverage classification | Rows | Interpretation |
| --- | ---: | --- |
| Virtual check | 27 | The requested local behavior was exercised or inspected in software. |
| Target check pending | 35 | A real machine, sensor, firmware or physical desktop is needed for final confirmation. |
| Execution pending | 38 | The requirement includes dispatch, automation, post-write validation or an actual result. Local portions were inspected with execution inactive. |

### Implementation and decisions

- P1 and G1 use separate maps for saved values, drafts and pending edits.
  One changed field merges into the saved group. Blank, Unmanaged, Clear
  draft and Revert leave saved siblings alone. Only explicit Clear removes a
  saved setting. The five-value replay retained Slow 38.25 W, Power saving,
  RX High and 105 W when Fast changed from 47 to 32 W.
- C1 and C2 gate the curve editor in both QML and the profile store.
  Auto keeps a dormant custom curve. Each profile and fan has a single
  shared previous curve. Main Silent → Quick Performance → Main Undo
  restored all eight Silent points. Changing fan or profile kept histories
  separate. No firmware command was queued.
- Valid GPU modes save independently. With a 120 W maximum, an invalid
  121 W request remained visible. The saved mode changed to Low and the
  saved cap remained 106 W. A separate fixture removed, reduced and
  restored the upper bound while preserving 105 W. The two PCI requests
  never share draft keys.
- CPU changes compare against saved or fresh values. Boost and SMT wait
  for their current state. Custom EPP 191 survives Performance and returns
  with Powersave. The validator distinguishes precision, overflow, reserved
  values, invalid EPP, reversed limits and missing cap bounds.
- The independent Qt `profiles-v1.json` file remains under AppConfigLocation.
  Simulation and fixture operation stay session-only. No conversion of
  Ground-Master's TSV or any TOML file was attempted. Temporary-file tests
  reopened saved settings and checked malformed, invalid and oversized
  inputs, a blocked destination, known-good restoration and successful retry.
- Main and Quick share the active profile, per-key Clear and Undo, saved
  rows, local failure messages and raw Sources. Main can inspect a second
  profile independently. Quick retains stable window dimensions between
  tabs. Its placement preview in Main shows the effective inset and size.

### Running release

The first seven images are complete 1800 × 1080 guest frames. Each shows
the same running Qt6 release on KWin Wayland with native Quick at
(1224, 16), 560 × 1040. The desktop used a private D-Bus session, Xvfb
as KWin's nested display and simulated telemetry. The observer checked
the launcher owner and the guest PNG hashes. The additional individual
views are direct offscreen grabs of the same executable.

![QH-07 simulated Dashboard and Quick in KWin](QH-07/1-Dashboard.png)

| Page | Observed behavior | Guest frames |
| --- | --- | --- |
| Dashboard | Three aligned pairs, three trends, fan peaks and auxiliary temperatures. Named keyboard levels and inactive manual OS actions in Quick. | [Both windows](QH-07/1-Dashboard.png) |
| Processor | Main core matrix, native history, shorter Quick policy editor, retained focus and fifteen wrapping requests. STAPM time explains the possible 1 s reading during STT. | [Both windows](QH-07/2-Processor.png) |
| Graphics | Stacked PCI-specific panels, Quick device switcher and RX request on the first default screen. Advanced fields and thresholds remain available. | [Both windows](QH-07/3-Graphics.png) |
| Cooling | Auto hides the editor. Custom supports eight points, group dragging, presets and shared undo. | [Auto](QH-07/4-Cooling.png) · [Custom](QH-07/7-Cooling-Custom.png) |
| ASUS | Adapter names, confirmed pair, transition preview, BIOS-only SAG and a combined lighting draft. Off, Breathing and Strobing retain the checklist terminology. | [Both windows](QH-07/5-ASUS.png) |
| Settings | Profiles, storage status, manual setup, tray guidance, inventory and scaled placement. Quick starts with active, saved and default settings, sampling and position. | [Both windows](QH-07/6-Settings.png) |

[Five retained values](QH-07/Saved-settings.png) ·
[Mode-only save](QH-07/Mode-only.png) ·
[360 px Quick](QH-07/Quick-360.png) ·
[Manual setup](QH-07/Setup-guide.png) ·
[PNG hashes](QH-07/SHA256SUMS)

### Release and verification record

- References used were [Hardware Paths](../../../Verified-Hardware-and-Checklist/Hardware-Paths/),
  [Installed Software](../../../Install-Build-Directions/Installed-Software.md) and
  [interactive checklist v3](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html)
  with SHA-256 `714b654bab107c207ba67f4c9bce2ab4d769bd22e77ff6c50fb4ffc25d66647c`.
- The shared Rust feed remains pinned to [H005 source a18b575a47cca95650680072ace50d35c5164a2b](https://github.com/Hieraphant/OmaAsus/commit/a18b575a47cca95650680072ace50d35c5164a2b).
  No new reader, application dependency or lock enforcement. The existing
  77 Cargo registry entries are unchanged.
- A clean out-of-tree Release configuration built all targets. The last QML
  sizing adjustment was rebuilt across all targets and retested. The staged
  Debian 13 amd64 environment used GCC 14.2, Qt 6.8.2, CMake 3.31.6, Ninja
  1.12.1, Rust/Cargo 1.101.0, LayerShellQt 6.3.4 and KF6GlobalAccel 6.13.
  Cargo used cached sources offline. The interactive comparison used offline
  Chromium. XTest was confined to the virtual guest capture.
- Final release SHA-256 `670fa6a804c1b73a86d87f00c6691f18f7120e43fea54d4d27109f97d1b1b094`.
  The guest also verified desktop-test SHA-256
  `a3eddb50b237115676ea31f9c7a4038744a6630858dcc8ec32e8a24a4893d5d6`.
- Host CTest passed profiles, recorder, Rust telemetry, windows and scaled
  with zero failures. The host launcher preflight skipped on Unix socket
  permission denial. Both launcher passes succeeded in the offline guest.
  The standalone profile suite adds five regression cases. The slow-render
  check initially failed during concurrent capture. It now starts on a
  fresh publication after a rate change, with the original acceptance bounds.
  Three focused reruns passed. The final run retained six points in 1,204 ms.
- Both surfaces covered 411 distinct simulated field IDs. Isolated fixture
  opens with Main alone and both windows were 2/2, 5/4 and 10/11 over the
  test intervals at 1, 2 and 5 Hz. No second acquisition loop was observed.
- Compared the embedded interactive examples, exercised controls and checked
  top and end positions for all six pages at four sizes per surface. Main
  used 640 × 420, 1024 × 768, 1180 × 800 and 1280 × 1024. Quick used
  360 × 410, 480 × 700, 560 × 1040 and 640 × 760. The 560 px Dashboard
  body is 875 px in a 950 px viewport, previously 2,241 px. Empty Quick
  Settings at 360 px now uses 567 px, previously 4,067 px. Narrow and
  detailed views scroll beneath stationary tabs. At 1920 × 1200, Screen
  with 64 px requested gave a 48 px inset and 1,104 px effective height.
- [Offline TCG procedure](../../../tests/tcg/README.md) ran without a
  network device under guest UID 1000. All six Qt desktop test results
  passed, including saved-state controls on both windows, frame swaps,
  geometry and KGlobalAccel delivery. Actual 360 × 410 positions on
  1280 × 800 were (12, 12), (460, 12) and (908, 12). Production Quick
  was 560 × 768 at (704, 16). Private launcher calls, single ownership,
  tray activation, simulated watcher loss and recovery, retained profile,
  Quit and relaunch passed. Both guest boots returned success.

### Outstanding requirements

The writer, privileged helper and device execution paths remain inactive.
Pending work includes verified conversions and bounds at dispatch,
post-write readback, mixed outcomes, scoped Retry, firmware and restart
handling, OS actions and automatic reapplication. Physical readings,
real Plasma panel behavior, key events and monitor configurations remain
unverified. The minimal guest logged a missing applications menu and a
thread-storage message during shutdown. No live mode, hardware writes,
privileged hardware operations, release promotion or other branch changes.

## QH-08 · Simulated execution, recovery and presentation timing · 2026-12-25

[Implementation 632d3fadcb2817b111ee1659e831f5b8c700826d](https://github.com/Hieraphant/OmaAsus/commit/632d3fadcb2817b111ee1659e831f5b8c700826d)
on `Qt-Harness` follows `1f21168b99bdb569e0415f2de6887be3bf749473`.
The evidence commit adds the register, selected log records, coverage and captures.

### Source and boundaries

- The Rust bridge pins [Ground-Master H007](https://github.com/Hieraphant/OmaAsus/commit/11f00e112f3ea421afbaf8998b04170e0ebf564f)
  at `11f00e112f3ea421afbaf8998b04170e0ebf564f`. Telemetry tree
  `3d6077e27712bf0511682f7de7beb56ae4721cbd`. One H007 feed still owns
  acquisition, routes, ages, failure state and history for the process.
  The Git source revision is the only lockfile change. All 77 registry
  entries remain unchanged. No new application or privileged dependency.
- Reviewed [AMD, ASUS and GPU hardware paths](../../../Verified-Hardware-and-Checklist/Hardware-Paths/),
  [installed software](../../../Install-Build-Directions/Installed-Software.md) and
  [interactive checklist v3](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html)
  with SHA-256 `714b654bab107c207ba67f4c9bce2ab4d769bd22e77ff6c50fb4ffc25d66647c`.
  [Coverage](QH-08/Coverage.csv) matches all 100 IDs and expected descriptions.
  Each row identifies the implementation, relevant evidence and boundary.
  The matrix includes source review and groups of regression cases. It does
  not claim 100 individual hardware tests.
- H007 now supplies the sleeping flag to Qt. Unavailable, suspended, stale,
  zero and recovered readings remain distinct. An unidentified RX channel
  retains raw caps for diagnosis. Average draw and an actionable range
  require PPT. One missed refresh after success is stale, two are
  unavailable. Provider loss invalidates affected fan channels immediately.
  A wake requires fresh device details. Simulated RX outages also leave
  gaps on the shared time axis.
- [Execution](../../../desktop/execution.cpp) queues requests from both
  windows against an [in-memory device](../../../desktop/simulateddevice.cpp).
  The device overlays only simulated settings on the shared snapshot.
  A queued action from the tray checks the latest store even if display
  polling has stopped with both windows hidden.
  Fixtures and live mode disable execution. No helper installation, real
  service invocation, firmware access, hardware writes, privileged
  operations, promotion or changes to other branches.

### Page coverage and captures

All [nine PNGs](QH-08/Screens.txt) come from the release running under
KWin Wayland. Each contains Main and Quick at the measured sizes. The
captured framebuffer includes the unused desktop area. Quick scrolls
below its tabs. [File digests](QH-08/SHA256SUMS) include the full images.

| Page | QH-08 behavior in Main and Quick | Guest capture |
|---|---|---|
| Dashboard | One active profile, separate helper status and pending result. Expand Details for per-request reasons. Quick has one-shot OS requests and independent brightness. | [Dashboard](QH-08/1-Dashboard.png) |
| Processor | Apply sends changed CPU fields only. Governor precedes EPP, which needs confirmed powersave. Policy bounds gate MHz requests. Save after Apply uses the verified subset. Power runs the behavior command first, retains filled inputs, checks converted values and leaves behavior and PROCHOT unverified. | [Editor](QH-08/2-Processor.png) · [APU comparison](QH-08/9-Processor-APU.png) |
| Graphics | Independent PCI requests and validated readback. Check status, label and bounds on each dispatch. A valid mode can succeed while the cap is skipped. Saved requests survive sleep, loss and invalid limits. | [Graphics](QH-08/3-Graphics.png) |
| Cooling | Auto requires an explicit choice. Custom saves eight points, rounds each duty to PWM and verifies the selected fan on the current table. A rejected curve blocks its dependent mode change. Local save and simulated update have separate results. | [Cooling in Custom](QH-08/4-Cooling-Custom.png) |
| ASUS | Immediate panel and lighting controls. Brightness leaves animation intact. Unknown effect defers speed until selection. H007 maps and sequences the GPU pair. Preview, confirm, recheck, verify Hybrid before continuing, keep confirmed mode across a pending MUX restart and stop on mismatch. SAG remains read-only. | [Pending restart](QH-08/5-ASUS.png) |
| Settings | Activate, Dashboard, Quick, tray and automatic events use only saved overrides. Startup and resume or charger reapplication default off. An opt-in simulation directory keeps independent profiles-v1.json and simulation.ini. Default simulation stays in memory. | [Settings](QH-08/6-Settings.png) |

[Injected partial failure](QH-08/7-Failure.png) combines sleeping RX
requests, rejected boost and a slow PPT mismatch. A fan update succeeds
and the behavior request has no readback. [Recovery](QH-08/8-Retry.png)
uses the other window after returning the device to Normal. Retry resolves
saved values again, drops cleared requests and checks current limits.
The four affected requests run again. Verified and write-only work is
not resent. A failed manual GPU transition needs a fresh confirmation.

![QH-08 partial profile failure in the guest](QH-08/7-Failure.png)

### Release verification

- CMake 3.31.6, Ninja 1.12.1, GCC 14.2, Qt 6.8.2, Rust and Cargo 1.101.0,
  LayerShellQt 6.3.4 and KF6GlobalAccel 6.13. Release with tests and
  both Plasma adapters required. Cargo used the cached Git revision and
  registry offline. No system packages installed.
- Application SHA-256 `6836e01d8ac3c9c874c3756aba0f932159f68c44457fafecb967d0d75396d54b`.
  Desktop test SHA-256 `d479e518361c5fb155051a115f60c1eff488f40bc5cdf8ff3b54f5d142f9e7fc`.
  Each guest boot verifies the installed copies before launch.
- [H007](QH-08/H007-tests.txt) passed 40 tests from an isolated copy of
  the pinned telemetry crate. [Release tests](QH-08/Release-tests.txt)
  passed the three Rust bridge tests and the Qt suites for profiles (9),
  windows (21), scaling (3) and shortcut recording (3), including Qt setup
  and cleanup. The host launcher was skipped because the sandbox
  denied a Unix stream socket. Both private launcher tests passed in the
  guest. Persistence and malformed-file recovery used temporary directories.
- [Desktop verification](QH-08/Desktop.txt) used the separate 1280 × 800
  KWin virtual output. All seven Qt results passed, including execution
  across both windows, all pages, saved-state checks, three layer-shell
  positions and a KGlobalAccel trigger. The release executable also passed
  single-owner forwarding, simulated tray registration, activation, watcher
  loss and recovery, retained selection, clean Quit and relaunch.
- [Reproduction procedure](../../../tests/tcg/README.md) documents the
  measurement, gallery and desktop boots. QEMU 10.0.13 TCG, three virtual
  CPUs, 2560 MiB RAM, Debian 13 amd64 runtime, kernel 6.12.117,
  KWin 6.3.6, guest UID 1000, private session bus, no capabilities, network
  device, host mounts, physical devices or KVM. No live collector was used.

### Performance at 2 Hz

KWin Wayland with QPainter and a nested 1800 × 1080 Xvfb output. The
application uses Wayland, the Qt Quick software backend and the basic
render loop. Main has **1100 × 700 client pixels** and a 1106 × 733
decorated frame at (16, 16). Quick has **460 × 510** at (1324, 16).
A discarded attempt exposed a second decoration subtraction when Main
reopened. The driver now sizes each recreated surface and checks both
exposure flags, both client sizes and the rate before measuring.

Five fresh processes in one boot. First frame runs from immediately
before process creation to Main's first Qt swap. The fifth process measured
all states in the order shown. Four seconds to settle, then 60 one-second
intervals each. CPU is process user plus system time divided by elapsed time.
100% represents one vCPU. Peak CPU is the largest interval mean. PSS
comes from 60 process smaps_rollup observations per state. KWin, Xvfb and
host QEMU are excluded. The test observer is loaded in the application.
Memory can carry over between states.

First frames in ms were 4582.153, 2314.279, 2371.891, 2506.237, 2573.982. Median startup was **2506.237 ms**.

| 2 Hz state | Seconds | Mean CPU | Peak CPU | Mean PSS | Peak PSS |
|---|---:|---:|---:|---:|---:|
| Hidden | 60.003 | 2.45% | 11.00% | 62.94 MiB | 63.17 MiB |
| Main only | 60.003 | 43.65% | 76.05% | 72.94 MiB | 73.42 MiB |
| Quick only | 60.004 | 45.73% | 84.02% | 75.59 MiB | 76.44 MiB |
| Both | 60.004 | 63.35% | 94.99% | 78.19 MiB | 79.11 MiB |

[Raw counters and frame records](QH-08/Measurements.txt) ·
[Recalculate tables](../../../tests/tcg/report.py)

### Main and Quick synchronization

The new [Dashboard frame](QH-08/1-Dashboard.png) shows 54 °C Tctl,
43 °C 680M edge and 45 °C RX edge on both surfaces. In the
[scrolled Processor frame](QH-08/9-Processor-APU.png), both surfaces
show 25.4 W fast PPT, 18 W native package, 50 °C CPU core and 2.0 s APU age.

The [QH-07 Dashboard](QH-07/1-Dashboard.png) shows CPU load 38% versus
15% and RX draw 31 W versus 28 W. The [Processor capture](QH-07/2-Processor.png)
shows fast PPT 14.4 W versus 20.4 W with ages 0.6 s and 2.2 s. These
are comparisons of the same field across surfaces. Native package and
fast PPT are different readings with independent sample times.

The [QH-07 replay](QH-08/QH-07-baseline.txt) verified the earlier release
hash and probed bound labels at synchronization and the corresponding
frame swaps. All 69 paired samples agreed. Quick missed one publication
at 2 Hz and one at 5 Hz. The median Dashboard swap gap was 74.9, 86.1
and 119.1 ms at 1, 2 and 5 Hz. Processor at 2 Hz had a 22.5 ms median.
The earlier screenshots have no frame IDs. Independent presentation of
different sample generations is consistent with the evidence. The
precise sequence of those old frames cannot be reconstructed.

The first QH-08 measurement found a second source of lag. Repeated
access to nested maps from QML consumed much of a virtual CPU. Qt now
converts readings and changed traces once per publication and shares
each JS object between both windows. The [earlier run](QH-08/Before-conversion.txt)
used the same measurement procedure. It averaged 99.16% CPU for Main
and 101.63% for Quick. Its 2 Hz median native-to-Main swap latencies
were 658.9 ms on Dashboard and 1337.8 ms on Processor.

QH-08 polls the immutable feed on the GUI thread every 30 ms while visible.
If both surfaces are exposed, each new publication requests both frames.
Qt acknowledges the generation actually synchronized by each surface.
The next publication waits for both swaps, coalescing intervening samples.
Hiding, navigation and a 750 ms timeout prevent a stalled surface from
indefinitely blocking the other. The Rust worker keeps its own schedule.

Times in milliseconds give median / p95 / maximum. Frames count first swaps for a published native sample.

| Page | Hz | Published | Main | Quick | Paired | Unequal | Acquisition to Main | Acquisition to Quick | Swap gap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Dashboard | 1 | 15 | 15 | 15 | 15 | 0 | 175.3 / 419.0 / 419.0 | 256.4 / 504.4 / 504.4 | 82.7 / 106.6 / 106.6 |
| Dashboard | 2 | 30 | 30 | 30 | 30 | 0 | 177.6 / 240.7 / 384.6 | 267.8 / 363.0 / 474.6 | 86.7 / 115.3 / 122.3 |
| Dashboard | 5 | 52 | 52 | 52 | 52 | 0 | 286.3 / 377.8 / 417.3 | 371.2 / 474.6 / 479.3 | 97.1 / 128.2 / 147.7 |
| Processor | 1 | 15 | 15 | 15 | 15 | 0 | 190.2 / 333.2 / 333.2 | 218.2 / 330.8 / 330.8 | 27.8 / 46.4 / 46.4 |
| Processor | 2 | 30 | 30 | 30 | 30 | 0 | 150.6 / 308.4 / 357.4 | 175.4 / 331.4 / 331.7 | 21.6 / 35.7 / 42.2 |
| Processor | 5 | 75 | 75 | 75 | 75 | 0 | 152.1 / 201.3 / 232.3 | 169.1 / 231.3 / 257.6 | 23.3 / 40.3 / 51.5 |

**All 217 published native sequences reached both surfaces.** Each pair
agreed on both checked labels. No tested pair used an unavailable or stale
placeholder. At 2 Hz the median gap between swaps was 86.7 ms for Dashboard
and 21.6 ms for Processor. At 1 and 2 Hz, both pages displayed every native
sequence in the measured spans. Processor also presented all 75 sequences
at 5 Hz.

**Dashboard throughput is limited at 5 Hz in this guest.** Its paired
sequence range covered 75 native samples in 15 seconds. Both surfaces
displayed the same 52 of them (3.47 pairs/s). The other 23 were coalesced
before publication. The median gap was 97.1 ms and the largest was 147.7 ms.
An arbitrary compositor screenshot can still fall between swaps. This is
a remaining presentation limit under TCG, even though there were no
one-sided publications in the measured windows. These short runs do not
establish native rendering speed or a universal performance improvement.

The timing window is 15 seconds per page and rate. The observer compares
CPU Tctl and CPU load on Dashboard, fast PPT and native package on
Processor. It checks Qt text at scene synchronization, including controls
below the fold. Native latency starts from the Tctl sample age at snapshot
visit, with millisecond resolution. The two timestamps for a pair are
the first frame swaps carrying that native sequence. Separate Wayland
surfaces cannot guarantee atomic compositor scanout. These measurements
do not represent the age of the slower APU source or physical panel delay.

### Outstanding requirements

- Sustained 5 Hz Dashboard presentation with both windows open remains
  unverified outside TCG. The emulated guest achieved 3.47 paired frames/s.
- Physical helper transport, permissions, real CLI execution, device-specific
  failure modes and physical readback need a separately authorized objective.
  This run exercised a Rust-backed simulation and isolated fixtures only.
- Resume, charger change and restart are explicit simulated events. Restart
  state belongs to the running simulator. No OS suspend, reboot, login
  hook, AC event or firmware persistence was exercised.
- The tray host is simulated. Physical keys, a real Plasma panel, GPU
  acceleration and native laptop performance remain unverified. The minimal
  guest reports a missing applications menu and a Qt thread-storage warning
  at shutdown. Neither changed the test exit status.

## QH-09 · Shared execution, rendering and visible sample timing · 2026-12-25

[Qt implementation d63f4413a337f3fe76da3a2846e7174b688a7ed6](https://github.com/Hieraphant/OmaAsus/commit/d63f4413a337f3fe76da3a2846e7174b688a7ed6)
on `Qt-Harness` follows `5f6a597cd9863b6c19f29d3ee8d3a4ff34edda68`.

### Shared source and scope

**H009 integrated with physical execution disabled.** The initial
[H008 framework](https://github.com/Hieraphant/OmaAsus/commit/093e1ba0cc46ba8ad5f856b45835396831ccea66)
was used for the first mapping and performance experiments. Repeated
read-only checks of the upstream history and register located the
[H009 completion record](https://github.com/Hieraphant/OmaAsus/blob/36e4895f896603bf34bb53018de99b3d63a823c2/Development-and-Tracking/Registers/Build-Register-Tracker/BUILD.md#h009--hardware-backend-and-desktop-verification--2026-12-25)
at `36e4895f896603bf34bb53018de99b3d63a823c2`.
The recorded source is its parent. The three library trees match the
completion commit. All the results below use the H009 integration.

- All three Cargo libraries use [H009](https://github.com/Hieraphant/OmaAsus/commit/e306368b2eec32427b7fc831a81f850bbae58599)
  at `e306368b2eec32427b7fc831a81f850bbae58599`. The source trees are
  [telemetry](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build/telemetry)
  `ba14a4ed45fea5f901e9f03d722a85f266827b3e`,
  [execution](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build/execution)
  `0a39f50eaab8b9dbb15ddd2d24642f551dfd5eb2` and
  [hardware](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build/hardware)
  `0cecbcbddd3d5e366455bc9f196b882a8531dc6d`.
  All 77 registry entries are unchanged. The Qt build uses the existing
  C++17, Rust, Qt Quick, Widgets, D-Bus, LayerShellQt and KF6GlobalAccel
  toolchain. It uses Qt's own qmlcachegen when available.
- Reviewed [hardware paths](../../../Verified-Hardware-and-Checklist/Hardware-Paths/),
  the [installed software baseline](../../../Install-Build-Directions/Installed-Software.md)
  and [interactive checklist v3](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html).
  The checklist SHA-256 is `714b654bab107c207ba67f4c9bce2ab4d769bd22e77ff6c50fb4ffc25d66647c`.
  [Coverage](QH-09/Coverage.csv) maps all 100 IDs, titles and descriptions
  to the implementation, related tests and outstanding boundaries. There
  are 41 frontend rows, 58 virtual execution rows and one shared backend
  row. Each row draws on code review and grouped tests. Several rows
  share a test scenario.
- The default dynamic simulator uses H009's shared Engine. A second virtual
  source, [`--mock`](../../../core/src/mock.rs), submits to H009's Mock.
  This uses the hardware backend's device resolution, request validation,
  command responses, checkpoints and readback. The Rust adapter mirrors
  changed virtual files atomically per file into a private mode 0700
  directory for the shared telemetry feed. A normal exit removes it.
  Both Main and Quick show the same session. No caller can designate a
  target directory. External fixtures and live feeds have no executor.
  A compile-time check requires H009 physical execution to stay disabled.
- [Qt request mapping](../../../desktop/simulateddevice.cpp) translates
  independent `profiles-v1.json` fields into [one Rust batch](../../../core/src/execution.rs).
  The shared engine takes an immutable snapshot with the simulated register
  overlay. The Qt projection exposes readback only on usable source fields.
  The old Qt device writers and firmware transition loop were removed.
  Qt still owns the queue, user-visible scenarios, drafts and status.
  Saved Retry resolves current values, excludes cleared requests and leaves
  successful, write-only and firmware actions alone.

### Item 100 and permission boundaries

[Qt bridge tests](QH-09/Release-tests.txt), [upstream tests](QH-09/H009-tests.txt),
[CLI transcripts](QH-09/CLI.txt) and [private session tests](QH-09/Desktop.txt)
cover the shared device identities, limits, permissions and recovery.
Qt sends typed requests with allowlisted settings, never arbitrary command
lines, hardware paths or permission flags. H009 decides the permission for
each row. Only an explicit native SMT edit takes its special Processor
permission. An explicit edit's Retry retains Apply semantics. Saved SMT
in a profile or its Retry uses the advanced path. A denied permission leaves
independent authorized work eligible. The desktop mock runs in process.
The H009 transport was separately exercised with simulated authorization,
helper and power services on an isolated session bus. The real client
refused dispatch before opening a system connection.

The shared CLI's status confirmed the build interlock. Eight disposable
commands covered CPU, RyzenAdj, both GPUs, fan, keyboard, panel, OS mode
and manual firmware. An out-of-range cap, missing firmware confirmation
and a SAG request were rejected. No helper or policy was installed.

### Main and Quick

| Guest capture | Execution and verification |
|---|---|
| [Dashboard](QH-09/1-Dashboard.png) | Shared activation and status. Quick brightness and manual untracked OS mode stay separate. |
| [Processor](QH-09/2-Processor.png) · [APU comparison](QH-09/9-Processor-APU.png) | Only explicit CPU edits enter Apply. Per-policy checks, governor before EPP, paired frequencies and independent RyzenAdj settings. Behavior precedes numeric requests. PROCHOT and behavior remain unverified. A held STAPM time produces a mismatch. |
| [Graphics](QH-09/3-Graphics.png) | Radeon 680M at `0000:78:00.0` and RX 7700S at `0000:03:00.0`. Validate runtime, PPT label, current limits and whole watts independently of the mode. |
| [Cooling](QH-09/4-Cooling-Custom.png) | Both fan requests precede dependent settings. A failed CPU fan blocks dependent CPU increases, APU increases and higher 680M modes. A failed GPU fan affects raised RX caps, higher RX modes and dGPU skin increases. Lower limits and unrelated controls continue. |
| [ASUS](QH-09/5-ASUS.png) | Manual Integrated (1,1), Hybrid (0,1) and Ultimate (0,0) only, ordered as disable and MUX. Both crossovers pass through verified Hybrid. The previous mode remains confirmed while a MUX restart is pending. Rejection, changed start or mismatch stops the transition. SAG is read-only. Panel and lighting stay independent. |
| [Settings](QH-09/6-Settings.png) | Profile persistence, helper simulation and explicit startup, resume and charger scenarios. System tray, remapping, shortcut service and single-instance checks use the private guest desktop. |
| [Partial failure](QH-09/7-Failure.png) · [Retry](QH-09/8-Retry.png) | Both windows show the same result. A rejected boost, ignored slow PPT and sleeping RX recover without replaying the behavior command. |

The table links to the dynamic simulator. The second [H009 mock run](QH-09/Mock/)
shows [Dashboard](QH-09/Mock/1-Dashboard.png), [Processor](QH-09/Mock/2-Processor.png),
[Graphics](QH-09/Mock/3-Graphics.png), [Custom cooling](QH-09/Mock/4-Cooling-Custom.png),
[ASUS](QH-09/Mock/5-ASUS.png), [Settings](QH-09/Mock/6-Settings.png),
[failure](QH-09/Mock/7-Failure.png), [Retry](QH-09/Mock/8-Retry.png) and
[APU comparison](QH-09/Mock/9-Processor-APU.png). The shared mixed-failure
scenario injects rejection and mismatch in the adapter and masks RX availability.
[MockHardware](../../../tests/mock.cpp) additionally exercises H009's own
per-core failure, RyzenAdj rejection, ignored cap, changed limits, rejected
fan and firmware failure paths with independent readback after recovery.

### Documentation decisions

The hardware document calls keyboard effect 0 “Static”. The checklist
calls it “Off” for animation. Both refer to mode 0. The UI uses Off and
keeps brightness independent. The AMD reference specifies per-core
boost. The checklist also displays global boost. H009 addresses the online
cores and adds no global write. Numerical Custom EPP is in the checklist,
while the path notes list presets. The virtual path accepts the checklist
input. Physical support remains unverified. No document specifies when a
staged MUX becomes readable. H009 permits the last or staged pair until
post-restart verification and stops on an unexpected pair.

### Release and verification

- Fresh out-of-tree Release build with Qt 6.8.2, GCC 14.2, CMake 3.31.6,
  Ninja 1.12.1, Rust 1.101.0 and both Plasma adapters. The verification
  tools are staged in the sandbox. The installation reference remains
  Kubuntu 26.04. [Build directions](../../../Install-Build-Directions/Current/BUILD.md)
  and [guest procedure](../../../tests/tcg/README.md#reproduce-the-qh-09-execution-and-timing-checks).
- [Application tests](QH-09/Release-tests.txt) · Six CTest targets passed on the build host, with five Rust tests and 45 QtTest passes including setup and cleanup. The host socket preflight skipped launcher. Both private guest launchers ran. Conflicting source options were rejected before collection.
- [Shared tests](QH-09/H009-tests.txt) · 40 telemetry, 15 execution and 34 hardware tests passed in Release on the host. The one ignored hardware test passed separately on the private guest bus.
- [Offline KWin tests](QH-09/Desktop.txt) · 8 Desktop and 5 MockHardware checks passed including setup and cleanup. The H009 private helper, both launcher sessions, host geometry validation, KGlobalAccel, simulated tray, profile retention and clean restart passed. The first tray run exposed a withdrawal race. NoReply now requires another lookup and definitive object or name loss while the application is still running. The complete rerun passed.
- [Capture records](QH-09/Screens.txt) and [evidence checksums](QH-09/SHA256SUMS).
  Each boot checks the application against the host release digest. All
  18 PNGs come from two separate guest boots without timing strips.
  [H009 capture records](QH-09/Mock/Screens.txt) include the mock source flag.
  The placement exercise also checks a smaller Quick window at three anchors.
  The release binary digest is identical in the desktop, simulator,
  hardware mock and timing logs. The galleries and measurement boot use
  the test plugin. No plugin is needed to run the application.
  The desktop test driver was rebuilt after capture to size Main before
  first exposure. Its earlier digest in the capture logs is expected.
  The release digest did not change. The serial logs are filtered for
  test cases, checksums, state, counters and observations. Qt emitted a
  thread-storage shutdown diagnostic after successful guest checks. Both
  tray Quit operations returned zero and released their D-Bus names.

The functional KWin boot uses the Nehalem virtual CPU model. The initial
`-cpu max` placement run repeatedly lost KWin during the first 360 × 410
probe. The guest reported a fault in the compositor's libQt6Gui at an AVX2
masked load. Switching outputs alone did not resolve it. Masking a single
feature led to a QtCore invalid instruction. This workaround is confined
to the functional desktop test. The exact cause within Qt or TCG remains
unconfirmed. Both capture boots and the entire timing run kept `-cpu max`.

### Performance

The default dynamic simulator supplied the readings. The [serial records](QH-09/Measurements.txt) contain raw process counters,
per-window label records, external pixel observations and sample timestamps.
Recompute the tables with
`python3 tests/tcg/report.py Development-and-Tracking/Registers/Build-Register-Tracker/QH-09/Measurements.txt`.

QEMU TCG, three vCPUs, 2560 MiB RAM, Debian 13 userspace, Linux
6.12.117+deb13-amd64, KWin Wayland 6.3.6 with QPainter, private D-Bus,
Qt Quick software renderer and basic render loop. The application is a
Wayland client. KWin composites to a memory-backed 1800 × 1080 Xvfb display.
Main content is 1100 × 700 inside a 1106 × 733 frame. Quick is 460 × 510
at (1324,16). The guest runs as UID 1000 with no capabilities and no network.

Startup spans process creation to first observation of the Main logo and
client background on the composited desktop. Each launch uses a new process
in the same boot. The fifth process continues through four 2 Hz Dashboard
states. After four seconds of settling per state, 60 one-second intervals
measure user and system ticks. One full vCPU is 100%. Peak CPU is the highest
interval average. Mean and peak PSS use 60 reads of process smaps_rollup.
These values exclude KWin, the observing Python process and host QEMU.

Guest executable SHA-256 `ca55fd9491f7a830a7c248c91f1e3a18f63ddd16a0adce5f5e9865c33dd09564`

First frames in ms were 2958.242, 1878.957, 2420.244, 2570.634, 2737.997. Median startup was **2570.634 ms**.

| 2 Hz state | Seconds | Mean CPU | Peak CPU | Mean PSS | Peak PSS |
|---|---:|---:|---:|---:|---:|
| Hidden | 60.009 | 3.63% | 14.93% | 59.20 MiB | 59.42 MiB |
| Main only | 60.003 | 25.40% | 51.00% | 65.05 MiB | 65.36 MiB |
| Quick only | 60.006 | 31.56% | 67.27% | 66.43 MiB | 66.52 MiB |
| Both | 60.003 | 47.31% | 100.18% | 71.69 MiB | 71.85 MiB |

The [QH-08 records](QH-08/Measurements.txt) show 45.73% CPU and 75.59 MiB
PSS for Quick alone. This run averaged 31.56% CPU and 66.43 MiB, about
31% less CPU and 12% less memory. Main fell from 43.65% to 25.40% CPU,
both from 63.35% to 47.31%. Mean PSS decreased in all four states.
Hidden CPU **increased** from 2.45% to 3.63%. Both-window peak CPU
exceeded a full vCPU over one interval. Counter resolution is 10 ms.

The comparable Qt first-swap median was 2,503.063 ms versus 2,506.237 ms
in QH-08, effectively unchanged. QH-08 did not record first desktop visibility.
These are individual virtual runs, subject to host load.

### Paired startup comparison

The [supplementary replay](QH-09/Startup.txt) used the exact QH-08
baseline from its original register and the same QH-09 executable as
above. The [comparison procedure](../../../tests/tcg/README.md#compare-startup-with-another-release)
ran both on one fresh desktop with identical software rendering,
placement and observer. One warm-up per version was excluded. The next
five pairs alternated launch order. QH-09 reached the visible frame
earlier in four pairs. Its median in this replay was 30.6% lower.
Both builds showed variability. The independently measured five starts
in the full run remain the primary QH-09 result.

Baseline SHA-256 `6836e01d8ac3c9c874c3756aba0f932159f68c44457fafecb967d0d75396d54b`

| Release | Five visible times (ms) | Median visible (ms) | Median swap (ms) |
|---|---|---:|---:|
| QH-08 | 2670.106, 3781.140, 3737.607, 3998.939, 3064.143 | 3737.607 | 3671.714 |
| QH-09 | 2103.655, 2366.242, 2594.671, 2915.270, 3137.633 | 2594.671 | 2527.480 |

Run `python3 tests/tcg/report.py Development-and-Tracking/Registers/Build-Register-Tracker/QH-09/Startup.txt`
to recompute the comparison.

### Rendering changes

The old hidden Dashboard still evaluated bindings. The new Loader defers
page construction and unloads hidden Dashboards while retaining scroll,
details and source expansion. Nonpersistent scene graphs can release resources
on hide. Routes change only when field IDs change. Dashboard builds a small
shared JS reading object and the full source view is lazy. Native HistoryPlot
draws time-stamped arrays from the feed using QPainter. Both surfaces share
those arrays and retain gaps, peaks and per-source time axes. No chart has
a sampler or a separate refresh clock.

Quick still cost more CPU than Main when each was the only visible window.
It retains the manual OS mode, brightness controls and the 97% opacity
layer for the compact window. The measurement covers the whole process.
It cannot isolate the cost of any one control or of blending.

### Displayed synchronization

Composited first sightings in ms, median / p95 / maximum. Delivery counts unique native samples by acquisition time.

| Page | Hz | Target | Published | Main | Quick | Paired | Unequal | To Main | To Quick | Display gap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Dashboard | 1 | 60 | 60 | 60 | 60 | 60 | 0 | 248.7 / 404.6 / 700.2 | 248.7 / 496.2 / 695.7 | 0.0 / 66.0 / 144.5 |
| Dashboard | 2 | 120 | 120 | 120 | 120 | 120 | 0 | 221.8 / 389.2 / 542.6 | 221.6 / 422.9 / 542.6 | 0.0 / 50.3 / 98.5 |
| Dashboard | 5 | 300 | 298 | 298 | 298 | 298 | 0 | 193.8 / 306.8 / 463.5 | 205.2 / 322.5 / 463.5 | 0.0 / 68.3 / 151.1 |
| Processor | 1 | 60 | 60 | 60 | 60 | 60 | 0 | 187.9 / 286.6 / 340.0 | 187.2 / 295.1 / 353.4 | 0.0 / 30.9 / 48.3 |
| Processor | 2 | 120 | 120 | 120 | 120 | 120 | 0 | 171.6 / 253.9 / 350.7 | 171.6 / 272.1 / 370.5 | 0.0 / 4.3 / 35.8 |
| Processor | 5 | 300 | 296 | 296 | 296 | 296 | 0 | 176.1 / 309.5 / 589.0 | 176.1 / 310.9 / 589.0 | 0.0 / 36.2 / 80.0 |

External poll intervals in ms, median / p95 / maximum.

- 1 with 12816 polls, 4.514 / 6.064 / 68.639
- 2 with 12899 polls, 4.532 / 5.705 / 103.320
- 5 with 12881 polls, 4.582 / 5.880 / 39.964
- a with 13818 polls, 4.328 / 4.878 / 26.339
- p with 13766 polls, 4.350 / 4.925 / 53.773
- z with 12863 polls, 4.543 / 5.840 / 96.683

A test-only Qt plugin puts a 16 × 4 strip in each window buffer during these
six timing phases. It encodes the native sample ID and a check byte for the
two bound strings. An independent guest process reads both strips from
the composited display and rejects partial copies. The corresponding
string records verify Tctl and CPU load on Dashboard, fast PPT and native
package power on Processor. Quick scrolls to the APU comparison. Some text
can sit below the fold. The test observes composited buffer IDs and compares
the bound strings, without OCR. Acquisition refers to the native Rust
sample clock. The independently scheduled RyzenAdj reading can be older.

Each interval spans 60 seconds of acquisitions. The observer starts
0.5 s early and drains for 1 s afterward. Latency ends at first external
sighting. The display gap is the absolute difference between sightings
of the same ID. Zero means the two were seen in one poll. Intervals include
guest scheduling delay, so this cannot resolve physical scanout or sub-poll
ordering. Target is requested Hz × 60. Published counts unique Qt sample
IDs acquired in that interval. Missed intermediate observations may reflect
coalescing, composition or observer scheduling.

The poll tags 1, 2 and 5 are Dashboard at those rates. Tags a, p and z
are Processor at 1, 2 and 5 Hz. **All 954 published IDs appeared in both
composited windows. No paired label differed.** For every phase the
median gap was one shared poll (0 ms). The largest observed gap was
151.1 ms on Dashboard at 5 Hz. This is evidence of matched data, with
occasional differences in display time.

The 5 Hz Dashboard delivered 298 of 300 requested samples (4.97/s) and
Processor delivered 296 of 300 (4.93/s). Dashboard publication IDs skipped
743 and 791. Processor skipped 1356, 1381, 1393 and 1446. Each gap already
exists in the Qt sample records. Both the swap and pixel records contain
every published ID. The preceding acquisition-to-Qt delays were 251 and
262 ms on Dashboard and 279, 280, 351 and 315 ms on Processor, all longer
than a 200 ms sampling period. The UI presents the latest shared snapshot
and waits for both swaps before advancing. Intermediate readings can
coalesce under load while the Rust feed keeps its own history.
QH-08 recorded 52 of 75 Dashboard samples over 15 seconds at the Qt swap
boundary. Its shorter, internal check has a different observation method.

### Outstanding requirements

- The guest did not sustain every 5 Hz publication. The largest display
  delay from native acquisition was 700.2 ms on Dashboard at 1 Hz.
  Recheck coalescing and the 1 Hz tail on a native desktop. Hidden CPU
  increased, Quick alone still costs more CPU than Main, and the working
  set is still about 72 MiB with both Dashboards visible.
- The functional guest uses a separate CPU model for the KWin placement
  issue described above. The cause of the Qt thread-storage diagnostic
  at shutdown is unresolved.
- Physical execution remains disabled. No hardware writes, live collection,
  privilege changes, release promotion or policy or service installation.
  System authorization, hardware readback, firmware timing and persistence,
  and performance on an FA617NT remain unverified.
- Resume, charger, power service and reboot events were simulated. The tests
  do not exercise real suspend, native shortcut key delivery or a full
  Plasma shell. These require separate desktop verification.
- The H009 mock uses fixed counter files. Unchanged CPU counters correctly
  show unavailable load. The dynamic simulator provides the timing workload.
