# Qt assessment · FA617NT

20 December 2026 · `Qt-Harness` · simulated data only

**The main window and Quick work offscreen and on virtual KWin.** Full [checklist](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html) feasibility remains open. Processor, Graphics, Cooling and ASUS are read-only previews. Single-instance activation requires a session bus. KWin controls placement on Wayland and KGlobalAccel supplies the shortcut service.

## Kubuntu 26.04 amd64

**Blocked** — exact additions and disk delta for the minimal installation. `New installed.md` was absent at `62a0ff3`. [Original](../../../Install-Build-Directions/Original) contained only `BUILD.md` and `INSTALL.md`.

**Passed** — package-name comparison with the [26.04.1 live manifest](https://cdimage.ubuntu.com/kubuntu/releases/26.04/release/kubuntu-26.04.1-desktop-amd64.manifest). Installation can remove packages.

| Use | Direct package names | Missing on live image |
|---|---|---|
| Source checkout | git | None |
| Release build with KDE support | build-essential, cmake, ninja-build, cargo, rustc, qt6-declarative-dev, liblayershellqtinterface-dev, libkf6globalaccel-dev | All eight |
| Precompiled Qt release | libqt6widgets6, libqt6waylandclient6, libqt6wlshellintegration6, qml6-module-qtquick-controls, qml6-module-qtquick-layouts, qt6-svg-plugins, liblayershellqtinterface6, layer-shell-qt, libkf6globalaccel6 | None |
| Menu install | desktop-file-utils, libkf6service-bin | None |
| Verification | python3, dbus-daemon, libglib2.0-bin, python3-dbus, python3-gi, kwin-wayland, wayland-utils, libgl1-mesa-dri | None |

Reuse compatible Cargo and Rust installations. Qt development packages include Qt Test. The dynamic release needs compatible system libraries and plugins. The nine runtime packages total **13,252 KiB** using `Installed-Size` in [Ubuntu main and universe](https://archive.ubuntu.com/ubuntu/dists/resolute/), including existing packages and excluding transitive dependencies.

## Verification

| Check | Result | Evidence |
|---|---|---|
| Release on Debian 13.7 x86-64 | Passed | Two identical builds. GCC 14.2, CMake 3.31.6, Ninja 1.12.1, Rust/Cargo 1.85.1, Qt 6.8.2, LayerShellQt 6.3.4, KF6GlobalAccel 6.13. |
| [Offscreen](../../../tests/smoke.cpp) and simulation | Passed | 3 Rust and 9 window cases. Dashboard, Processor, Graphics, Cooling, ASUS and Settings in both windows. Independent navigation, expand, shared profile and brightness drafts, one 60-sample history. |
| Telemetry failure and recovery | Passed | Both windows traversed all pages during outage. Zero RPM distinguished from missing, stale timestamps preserved, conflicting late and duplicate samples rejected. Both dashboards recovered. |
| Offscreen layout and fallback | Passed | Quick widths 360/560/640 px, scroll, height and margins. Opacity 50/97/100% at 1× and 1.25×. Queued activation and tray-less recovery. |
| Host Unix sockets | Blocked | AF_UNIX returned EPERM before launch. |
| Offline guest | Passed | QEMU 10.0.13 TCG, Linux 6.12.117, UID 1000. Socket bind, connect and accept, private session bus and KWin 6.3.6. |
| Standard waits in emulation | Failed | [Launcher](../../../tests/launcher.sh) exited 1. Separate `wayland-info` probe exceeded 10 s. |
| [KWin Wayland](../../../tests/desktop.cpp), extended waits | Passed | 1280×800 output confirmed. Main and Quick exposed. Quick capture at 360×410. Trace verified left, center and right top anchors with 12 px margins. |
| [Simulated registry](../../../tests/registry.cpp) and real KGlobalAccel | Passed | Actual dialog registered and cleared a key. Cancellation and conflict retained the binding. Direct action trigger toggled Quick. |
| Single instance | Passed | Offscreen retry allowed 90 s for ownership. Main and Quick requests succeeded on Wayland. Four repeated launches retained one owner. |
| [Simulated StatusNotifier host and watcher](../../../tests/tray.py) on KWin | Passed | Registered, answered both activations, withdrew on service loss and returned with Performance selected. Quit released both names. Fresh restart and clean shutdown passed. |
| [Archive lifecycle](../../../tests/distribution.py) | Passed | Checksum caught corruption. Install protected an existing command and validated the menu. Update replaced stale content using two local Git revisions with one binary. Complete removal preserved unrelated files. |
| Target Kubuntu desktop | Untested | Minimal install, different-version upgrade, physical keypress, live Plasma panel, final pixel placement and blending. |
| Physical FA617NT | Untested | No laptop access. [Hardware paths](../../../Verified-Hardware-and-Checklist/Hardware-Paths), writes, readback and fan behavior remain separate. |

The extended suite exited 0 and the guest powered down. The minimal guest logged theme, menu and PipeWire warnings.

## Measurements

**Passed** — [Linux sampler](../../../tests/measure.py), offscreen software rendering at 1× and 2 Hz, emulator stopped. Median proportional and resident memory over 10 s per state, sampled about every 250 ms. CPU is process time as a percentage of one logical CPU.

| Workload | PSS / RSS (MiB) | CPU |
|---|---:|---:|
| [Test driver](../../../tests/workload.cpp), both hidden | 46.30 / 47.27 | 0.59% |
| Driver, both dashboards visible | 54.56 / 55.53 | 6.15% |
| Unmodified release, main Dashboard | 46.46 / 47.43 | 1.89% |

Median launch to first offscreen frame swap was **853.3 ms** over seven starts using the driver with the release entry point. CPU steal was 3.2%. Earlier runs at 41–71% steal took 2.96–5.73 s median. Laptop performance is **Untested**.

Executable **144,816 B**. Installed files and symlink **145,799–145,867 B** depending on home path. The release mapped 111 shared files totaling **128,895,528 B** on disk, including system libraries and excluding Wayland-only plugins.

## Reproduction

From the checkout, [verify.py](../../../tests/verify.py) builds and runs the suites in a disposable home with private configuration, cache, data, runtime and build directories. `--offscreen` omits desktop checks. Exit 77 means Blocked.

```bash
python3 tests/verify.py
```

For emulation with an [existing test build](../../../Install-Build-Directions/Cuurent/BUILD.md), [virtual.py](../../../tests/virtual.py) probes sockets before starting `dbus-run-session` and `kwin_wayland --virtual` on `wayland-omaasus-test`. It checks bus ownership, socket and output, then stops the process group.

```bash
python3 tests/virtual.py build --slow
```

Compare a complete dpkg or APT inventory with [packages.py](../../../tests/packages.py).

```bash
python3 tests/packages.py "Install-Build-Directions/New installed.md"
```
