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
