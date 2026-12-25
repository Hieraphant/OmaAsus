# Offline Qt desktop verification

Use this when an ordinary [private KWin test](../virtual.py) is blocked by
host socket restrictions. It reproduces the offline approach in the
[Qt assessment](../../Development-and-Tracking/Registers/Build-Register-Tracker/Qt-Assessment.md).
The launcher and tray checks use the actual release binary in its default
simulation. The window and shortcut assertions use `desktop-test` from the
same build, with the production Session, Plasma adapters and embedded QML.

## Prerequisites

Use a trusted Debian 13 amd64 scratch environment and a regular account.
Start at the checkout root with a [Release build](../../Install-Build-Directions/Current/BUILD.md)
that has `BUILD_TESTING=ON` and both Plasma adapters. Set `build` to the
directory containing both executables. The reference run used Qt 6.8.2,
LayerShellQt 6.3.4, KF6GlobalAccel 6.13, KWin 6.3.6, QEMU 10.0.13, SeaBIOS
1.16.3 and the Debian installer kernel 6.12.117.

The package list below supplements a Debian desktop build environment.
The image builder also takes files from the matching system runtime. It
uses the system loader and libraries, Python 3.13 with GI and GLib typelibs,
Qt Quick, QtQml and QtCore modules, Qt platform and SVG plugins, KDE
Frameworks with `kbuildsycoca6` and its Wayland window system plugin,
`dbus-run-session`, `dbus-daemon`, `gdbus`, `setpriv`, C.UTF-8, XKB and
X11 locale data, Adwaita cursors and DejaVu Sans. The host needs Python 3,
`ldd`, `dpkg-deb`, `sha256sum`, `timeout` and writable scratch space.
Use trusted binaries only. The builder resolves their libraries with `ldd`.

## Prepare once

[debian13-amd64.sha256](debian13-amd64.sha256) lists 35 add-on archives.
They were checked against the signed Debian 13.8 trixie InRelease of 21
November 2026 and its `main/binary-amd64/Packages.xz` and
`main/debian-installer/binary-amd64/Packages.xz` indices. The cache holds
the original basenames. Keep a verified cache when a mirror rotates a
version. A different distribution or ABI needs a matching build and package
set. These tools add no dependency to the distributed application.

```sh
set -eu
build=build-release
work="$(mktemp -d)"
echo "$work"
cache="$work/cache"
mkdir "$cache"
```

Point `cache` to a populated directory for a completely offline run. The
following optional download step is the only part requiring a mirror.

```sh
while read -r digest path; do
    file="$cache/${path##*/}"
    if [ ! -f "$file" ]; then
        curl -fLsS --retry 3 "https://deb.debian.org/debian/$path" -o "$file"
    fi
done < tests/tcg/debian13-amd64.sha256
```

[stage.sh](stage.sh) checks each digest and extracts the packages into a
new directory. It never installs packages or runs maintainer scripts. Use
a fresh output directory after a failed check. For additional matching
runtime packages, pass another extracted directory with a second `--stage`.

```sh
stage="$work/stage"
sh tests/tcg/stage.sh "$cache" "$stage"
kernel="$stage/boot/vmlinuz-6.12.117+deb13-amd64"
```

## Boot and verify

```sh
TMPDIR="$work" timeout -k 10s 2100s python3 -u tests/tcg/run.py "$build" \
    --stage "$stage" --kernel "$kernel" >"$work/desktop.log" 2>&1 || {
    status=$?
    cat "$work/desktop.log"
    exit "$status"
}
cat "$work/desktop.log"
```

Append `--prepare-only` to the Python invocation for an assembly check
without booting. The runner creates and discards a temporary newc initramfs.
QEMU uses TCG with three virtual CPUs and 2560 MiB RAM, serial output, no
NIC, disk, monitor, host mounts, physical devices or KVM. The guest-only
[init](init) sets up ephemeral kernel filesystems, starts the tests under
UID and GID 1000 with no supplementary groups and no new privileges, then
shuts down the guest. Never execute the guest entry points on the host.
[start.py](start.py) verifies the account, zero effective capabilities,
network isolation and the executable SHA-256 digests before testing.

The functional desktop boot uses QEMU's `Nehalem` CPU model. At 1800 × 1080
with `-cpu max`, the 360 × 410 layer-shell placement probe repeatedly lost
KWin. The guest reported a fault at a masked AVX2 load in Qt 6.8.2's
libQt6Gui in the compositor. Removing only AVX2 from `max` gave an invalid
instruction in QtCore. The complete older model passed placement. This is
a test environment choice. Capture and measurement boots with the nested
QPainter compositor keep `-cpu max`. All runs have three vCPUs.

The launcher suite starts with an offscreen test. A separate private session
starts KWin with a 1800 × 1080 virtual output, software rendering, a fresh
home and no system bus or D-Bus service activation. Both launcher sessions use
`virtual.py --slow` for TCG. Inspect the log for all of the following.

- Two responsive private buses and two launcher passes, including a first
  launch with `--toggle` and subsequent requests to the same owner.
- Successful exposure of main and Quick, a nonempty Quick grab, left,
  center and right top anchors and 12 px margins in the Wayland trace.
- Two `Passed KWin geometry` lines. The [KWin observer](geometry.js)
  reads each frame rectangle and reports it without moving windows. The
  360 × 410 test window waits for KWin to confirm (12, 12), (720, 12)
  and (1428, 12) in turn. The page and execution tests use 1100 × 700 Main
  and 460 × 510 Quick at (1324, 16). For the unmodified launcher the runner checks
  that the same PID showed main and the 560 × 1040 Quick at (1224, 16).
- `Desktop::pages()` passes after clicking each tab in both windows, waiting
  for frame swaps, checking a page-specific control and grabbing each window.
- `Desktop::savedState()` uses session-only simulated settings. It checks a
  partial power save, independent RX mode and cap saves, Auto gating and a
  single shared undo after editing a curve in both windows. It invokes the
  QML button handlers for controls outside the short test viewport.
- KGlobalAccel ready, registration, cancellation, rejected conflict,
  local action, service-delivered toggle and clear. No skipped Qt cases.
- One D-Bus owner through four repeat launches. StatusNotifier registration,
  replies to both activations, withdrawal, re-registration, retained profile,
  Quit, name release, clean restart and second Quit.

Require runner exit 0 and `OMAASUS_GUEST_EXIT=0`. A missing marker, missing
geometry or failed emulator exit fails the run. Exit 77 is blocked. A timeout is
inconclusive. Keep the serial log and hashes with the test results.

The watcher and tray host are simulated. The test does not establish
physical keyboard delivery, appearance in a real Plasma panel, physical
DPI, hardware telemetry or control. For the page images use the separate
[release capture](../capture/README.md).

## Capture Dashboard and Quick together

This is a separate boot. The guest runs the release executable directly
with simulation, a private bus and `QT_QPA_PLATFORM=wayland`. Only KWin
uses the in-memory Xvfb output. No X server, display socket, capture plugin
or screenshot utility is needed on the host. The loader needs matching
X11 data (`rgb.txt`, `XErrorDB`), `xkbcomp` and Qt's xcb platform plugin
in the staging inputs or desktop runtime. The only additional archive
used here was Debian 13 amd64 Xvfb. Put the following file into the
verified cache before going offline.

`pool/main/x/xorg-server/xvfb_21.1.16-1.3+deb13u4_amd64.deb`

Use the same checkout, build, work directory and kernel as above. Choose
new output paths on each run.

```sh
file="$cache/xvfb_21.1.16-1.3+deb13u4_amd64.deb"
digest=893d87bf159b6de077a929fc796a73c39f837d45310b2076e3eeebebb80552b6
printf '%s  %s\n' "$digest" "$file" | sha256sum -c -
extra="$work/display"
mkdir "$extra"
dpkg-deb -x "$file" "$extra"
TMPDIR="$work" timeout -k 10s 2100s python3 -u tests/tcg/run.py "$build" \
    --stage "$stage" --stage "$extra" --kernel "$kernel" \
    --screen "$work/desktop.png" >"$work/screen.log" 2>&1 || {
    status=$?
    cat "$work/screen.log"
    exit "$status"
}
cat "$work/screen.log"
sha256sum "$work/desktop.png"
```

[screen.py](screen.py) starts KWin Wayland at 1800 × 1080 with software
compositing and the server decoration plugin disabled. A KWin script moves the main window
to (16, 16). The second invocation asks the existing owner to show Quick.
LayerShellQt places Quick. The test checks the owning PID, waits 16 seconds
for history and reads the whole composited display from guest memory.
It converts the XWD framebuffer to a lossless PNG at native resolution.
The serial receiver requires the digest, both KWin frames for one client
PID, Quick at (1224, 16) with size 560 × 1040, a successful guest marker
and a clean QEMU exit before creating the new file. Compare its digest
with `QHFRAME` and inspect both windows. This does not test the Plasma
panel, monitor hardware or native input delivery.

## Reproduce the QH-09 execution and timing checks

The ordinary desktop suite now includes `Desktop::execution()`. It invokes
Main and Quick controls against the same simulation and checks CPU failure,
cross-window Retry, readback, a misidentified power sensor, a rejected fan
curve, a simulated MUX restart, lighting, automation and partial failure.
It asserts the exact number of reissued commands. `Desktop::dependencyRecovery()`
adds GPU fan dependencies, a rejected firmware command, mismatched restart
and a fresh confirmed transition to Integrated. The 1800 × 1080 launcher,
shortcut, placement and tray suite remains separate from the measurement
and capture boots below.

Use the same trusted release build with tests enabled, staged libraries,
kernel and Xvfb input as in the capture procedure. Use a fresh work
directory for outputs. The example assumes `build`, `stage`, `extra`,
`work` and `kernel` are already set. A further runtime stage can be
supplied as another `--stage` argument.

```sh
run_tcg_release() {
    TMPDIR="$work" timeout -k 10s 1800s python3 -Bu tests/tcg/run.py "$build" \
        --stage "$stage" --stage "$extra" --kernel "$kernel" "$@"
}

run_tcg_release --benchmark full >"$work/measurements.txt" 2>&1
python3 -B tests/tcg/report.py "$work/measurements.txt"
run_tcg_release --gallery "$work/screens" >"$work/screens.txt" 2>&1
run_tcg_release --mock --gallery "$work/mock" >"$work/mock.txt" 2>&1
sha256sum "$work/screens/"*.png "$work/mock/"*.png
```

- `--benchmark probe` checks the display reader at 5 Hz on both pages for
  six seconds each. `--benchmark sync` runs all six 60-second observations
  with a single launch and skips the process counter phases.
- `--benchmark full` measures five independent process starts in one guest.
  Start is the monotonic timestamp immediately before process creation.
  The independent guest script waits for the previous logo to disappear.
  Startup ends when the mint Main logo and adjacent client background
  appear in the composited output. It checks both the initial and final
  window positions. `swapStartup` records the earlier Qt boundary for
  comparison. The fifth process remains
  running for all four states. Each state settles for four seconds, then the
  guest checks both exposure flags, dimensions and shared rate. Baseline
  plus 60 timed reads yield 60 CPU intervals and 60 PSS observations.
  CPU is process user plus system tick deltas divided by clock ticks per
  second and actual elapsed time. One fully used vCPU is 100%. Peak is
  the largest interval average. PSS uses the same process's
  `smaps_rollup` in KiB divided by 1024. Exclude KWin, Xvfb and host QEMU.
- The [Qt observer](../observe.cpp) is a test-only generic plugin loaded by
  the guest with `-plugin qhframe`. It accepts only Simulation and Mock hardware.
  It uses Qt Quick software rendering with the basic render loop,
  KWin Wayland QPainter and an Xvfb-backed 1800 × 1080 output. No application
  X11 connection is used. The Main client is 1100 × 700. With Qt decoration
  KWin sees 1106 × 733 at (16, 16). Quick is 460 × 510 at (1324, 16).
- During synchronization timing, `1 2 5` select Dashboard rates and `a p z`
  select Processor at 1, 2 and 5 Hz. Each interval spans 60 seconds of
  guest monotonic time after four seconds settling. The independent
  [guest driver](benchmark.py) also samples for 0.5 s before and one second
  after the interval, allowing time for the last acquisition to appear.
- The plugin adds a 16 × 4 opaque strip in each client header during those
  phases only. It shares the page's Wayland buffer. At synchronization the
  plugin binds the native sequence and a check byte of both labels to that
  strip. Dashboard uses Tctl and CPU load. Processor uses APU fast PPT and
  native package power. Quick scrolls to the APU field. The labels themselves
  are logged as UTF-8 hex. Some can sit below the fold. The check byte links
  the displayed buffer to the bound values. This procedure does not OCR text.
- The other process maps KWin's Xvfb output read-only. It polls the two
  strips together with a 4 ms sleep, checking bookends and inverse colors
  to reject partial copies. Geometry and rendering settings must match the
  values above. `poll` records count, median, p95 and maximum poll interval
  in microseconds, including guest scheduling delays. These timings measure
  first observed composition. Physical scanout and panel response are outside
  this test. A zero gap means both IDs first appeared in the same poll.
- [report.py](report.py) joins by phase, native ID and label check byte.
  It counts native acquisitions published during the time window by their
  acquisition stamp, first displayed samples on each surface and common
  IDs. It compares both strings for each pair and reports latency and absolute
  inter-window separation. Acquisition uses the Rust native trace timestamp
  relative to the monotonic visit clock. The separate APU report can be older.
  Under load the feed can coalesce updates, and the compositor or observer
  can miss intermediate frames. Target counts mean requested Hz × duration.
  Historical logs without pixel records retain their Qt swap analysis.
- `--gallery` runs a separate release instance at 2 Hz. The plugin changes
  pages and uses the simulated editors. The guest captures the whole
  composited display for six pages, partial failure, selective recovery and
  a scrolled Processor comparison. All nine frames must arrive in order and
  match their guest SHA-256 digests. The host writes the PNGs only after
  a successful guest exit and geometry check.

### Exercise the H009 private helper and virtual devices

Start in the Qt checkout with the function above and a fresh scratch directory.
The H009 source commit must be present locally. The fetch reads a single
upstream commit. Skip it for an offline run with that object already cached.
Use the trusted Rust **library test binary** for `--helper-test`. No service
installation, running system helper or system bus access is needed.

```sh
h009=e306368b2eec32427b7fc831a81f850bbae58599
git fetch --no-tags origin "$h009"
mkdir -p "$work/h009"
git archive "$h009:Development-and-Tracking/Latest-Build" telemetry execution hardware |
    tar -x -C "$work/h009"
for module in telemetry execution hardware
do
    cargo test --release --lib --manifest-path "$work/h009/$module/Cargo.toml" || exit 1
done
manifest="$work/h009/hardware/Cargo.toml"
cargo test --release --lib --manifest-path "$manifest" --no-run --message-format=json >"$work/test-bin.json"
helper_test=$(python3 -c '
import json, sys
paths = [a["executable"] for a in map(json.loads, sys.stdin)
         if a.get("executable") and a["target"]["name"] == "fa617nt_hardware"]
assert len(paths) == 1
print(paths[0])' <"$work/test-bin.json")
run_tcg_release --helper-test "$helper_test" >"$work/desktop.txt" 2>&1
```

Only this desktop option includes the extra H009 and Qt mock test binaries.
The guest starts a separate private bus with no activation directories for
`protocol::tests::private_session_mock_helper`. It uses test authorization,
mock hardware and simulated power services. Require the named test to pass
in the log. The launcher and KWin checks each get a fresh private bus.
`MockHardware` shares the production Qt components across two Wayland windows.
It exercises failed per-core writes, rejected RyzenAdj commands, independent
GPU controls, changed limits, fan dependencies, manual GPU Mode, keyboard,
panel, profile activation and simulated resume. Require `Passed shared hardware
mock`, `Passed desktop`, `Passed simulated tray` and `OMAASUS_GUEST_EXIT=0`.
The standalone mock gallery runs the release with `--mock`. The performance
run always uses the default dynamic simulator. Run timings without other
guests or builds competing for CPU.

### Compare startup with another release

For a separate, paired comparison, supply a trusted earlier Qt harness
executable with the same instrumentation interface and its original hash.
The QH-09 replay used the recorded QH-08 release shown here.

```sh
baseline=build-08/omaasus-qt
digest=6836e01d8ac3c9c874c3756aba0f932159f68c44457fafecb967d0d75396d54b
printf '%s  %s\n' "$digest" "$baseline" | sha256sum -c -
run_tcg_release --compare-startup "$baseline" >"$work/compare.txt" 2>&1
python3 -B tests/tcg/report.py "$work/compare.txt"
```

Both executables keep the same basename and share a single fresh desktop.
The same test plugin sizes each Main window and records the first swap.
The independent display observer waits for the logo to disappear between
launches, then times process creation to first composited visibility.
Pair zero warms each version once. Five measured pairs reverse launch
order on alternate rounds. This supplementary comparison is separate
from the required five starts in the full performance run.
