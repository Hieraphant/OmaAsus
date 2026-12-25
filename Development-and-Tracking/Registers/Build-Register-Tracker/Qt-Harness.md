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
