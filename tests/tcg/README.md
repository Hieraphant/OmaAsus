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
network isolation and the two SHA-256 digests before testing.

The first run checks the offscreen launcher. A separate private session
starts KWin with a 1280 × 800 virtual output, software rendering, a fresh
home and no system bus or D-Bus service activation. Both runs use
`virtual.py --slow` for TCG. Inspect the log for all of the following.

- Two responsive private buses and two launcher passes, including a first
  launch with `--toggle` and subsequent requests to the same owner.
- Successful exposure of main and Quick, a nonempty Quick grab, left,
  center and right top anchors and 12 px margins in the Wayland trace.
- Two `Passed KWin geometry` lines. The [KWin observer](geometry.js)
  reads each frame rectangle and reports it without moving windows. The
  360 × 410 test window waits for KWin to confirm (12, 12), (460, 12)
  and (908, 12) in turn. For the unmodified application the runner checks
  that the same PID showed main and the 560 × 768 Quick at (704, 16).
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
