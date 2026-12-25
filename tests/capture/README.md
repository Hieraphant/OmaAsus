# Capture the running Qt release in simulation

Build the [Release application](../../Install-Build-Directions/Current/BUILD.md)
with Qt Test available. Run from the checkout root in a scratch workspace.
Set `build` to the directory containing the executable. The standalone Qt
generic plugin uses the same Qt installation as the application. It has no
application sources, hardware readers or QML of its own. The normal build and
installation omit it.

```sh
set -eu
build=build-release
cmake -S tests/capture -B build-capture -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build-capture
out="$(mktemp -d)"
echo "$out"
sha256sum "$build/omaasus-qt"
QT_QPA_PLATFORM="offscreen:configfile=$PWD/tests/capture/screen.json" \
QT_PLUGIN_PATH="$PWD/build-capture${QT_PLUGIN_PATH:+:$QT_PLUGIN_PATH}" \
DBUS_SESSION_BUS_ADDRESS=disabled: DBUS_SYSTEM_BUS_ADDRESS=disabled: \
QT_QUICK_BACKEND=software LIBGL_ALWAYS_SOFTWARE=1 OMAASUS_CAPTURE="$out" \
timeout 90s "$build/omaasus-qt" -plugin omaasuscapture
sha256sum "$build/omaasus-qt"
(cd "$out" && sha256sum ./*.png > SHA256SUMS)
```

Leave out live and fixture arguments. The plugin checks that the visible
stream is **Simulation**, lets the default 2 Hz history fill for 15 seconds,
opens Quick and clicks each of the six tabs in each window. It checks the
selected page and saves the window's own `QQuickWindow::grabWindow()` output.
There is one PNG per tab per window plus overlapping scroll positions on
long pages. Check the exit code and the file, size and scroll log. Missing
fixture fields remain visible. Data can change between captures.

The reference run used Qt 6.8.2 at 1× with the supplied 1920 × 1200 virtual
screen. It produced 37 PNGs, including main views at 1280 × 1024 and Quick
at 560 × 1040. Font metrics and page content can change the number of scroll
views. The images show client content with offscreen service availability.
Use the [KWin test](../tcg/README.md) for compositor and desktop behavior.
