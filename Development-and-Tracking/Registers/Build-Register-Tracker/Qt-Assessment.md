# Qt assessment · FA617NT

20 December 2026 · `Qt-Harness` · historical simulation assessment

The measurements below describe the December 20 build. See the
[Qt build register](Qt-Harness.md) for the H003 integration and its
December 25 desktop verification. The [guest recipe](../../../tests/tcg/README.md)
and [release screenshot procedure](../../../tests/capture/README.md)
are retained with the tests.

**The main window and Quick work offscreen and on virtual KWin.** Full [checklist](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html) feasibility remains open. Processor, Graphics, Cooling and ASUS are read-only previews. Single-instance activation requires a session bus. KWin controls placement on Wayland and KGlobalAccel supplies the shortcut service.

## Kubuntu 26.04 amd64

**Three direct build additions and no extra runtime packages expected** on the documented minimal Plasma desktop. The supplied `New installed(1).md` is a setup guide. Lines 128–157 already provide Git, build-essential, GCC/G++, CMake, Ninja, Mesa DRI and stable Rust/Cargo via rustup with the GNU target.

| Use | Expected additions after setup | Evidence and scope |
|---|---|---|
| Compile with KDE support | `qt6-declarative-dev`, `liblayershellqtinterface-dev`, `libkf6globalaccel-dev` | Absent from the guide and [live image](https://cdimage.ubuntu.com/kubuntu/releases/26.04/release/kubuntu-26.04.1-desktop-amd64.manifest). APT resolves transitive packages, including Qt Test. |
| Run a compatible precompiled release | None | [Plasma Desktop](https://packages.ubuntu.com/resolute-updates/plasma-desktop) requires `layer-shell-qt`. [Plasma Workspace](https://packages.ubuntu.com/en/resolute/kde/plasma-workspace) requires the other eight runtime packages in [packages.py](../../../tests/packages.py). |
| Install menu entry | Check `desktop-file-utils` | Plasma requires `libkf6service-bin`. The guide uses both tools. |
| Independent tests | Check `wayland-utils` for `wayland-info` | Also uses python3, dbus-daemon, libglib2.0-bin, python3-dbus, python3-gi, kwin-wayland and libgl1-mesa-dri. |

**Passed** — compared the guide with the Kubuntu 26.04 and 26.04.1 manifests, Calamares minimal removal list and [Ubuntu amd64 package metadata](https://archive.ubuntu.com/ubuntu/dists/resolute/). Both utilities to check are on the images. The nine dynamically linked runtime and plugin packages total **13,252 KiB** in direct `Installed-Size`, including shared desktop components.

**Blocked** — exact package counts and added disk usage after installation, upgrades and automatic removal require the resulting dpkg inventory. No commands in the supplied guide were executed.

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

For emulation with an [existing test build](../../../Install-Build-Directions/Current/BUILD.md), [virtual.py](../../../tests/virtual.py) probes sockets before starting `dbus-run-session` and `kwin_wayland --virtual` on `wayland-omaasus-test`. It checks bus ownership, socket and output, then stops the process group.

```bash
python3 tests/virtual.py build --slow
```

To check package names on an installed system, run the read-only comparison below. Ignore the separate Rust APT row when using the guide’s rustup toolchain. A complete dpkg or APT listing can also be passed as a file.

```bash
python3 tests/packages.py
```
