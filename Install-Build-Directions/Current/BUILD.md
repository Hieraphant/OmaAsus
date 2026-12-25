# OmaAsus Qt Harness (FA617NT) — Source Build, Tests & Archive

Run one command at a time in Konsole on Kubuntu 26.04 x86-64. Check the result before continuing. Only package installation needs `sudo`. The Qt harness starts in simulation. The checks use simulations and temporary fixture trees. Keep the application unprivileged.

## 1. Check the build environment

The [documented Kubuntu setup](../Installed-Software.md) includes Git, the C++ toolchain, CMake, Ninja and stable Rust through rustup. Keep that Rust installation. The H009 telemetry, execution and hardware libraries require Rust 1.88 or newer. Verify the active tools before building.

```bash
cargo --version
```

```bash
rustc --version
```

Check what APT would add for the full Plasma build. This simulates the transaction without installing packages.

```bash
apt-get -s install qt6-declarative-dev liblayershellqtinterface-dev libkf6globalaccel-dev
```

If needed, install those development packages.

```bash
sudo apt install qt6-declarative-dev liblayershellqtinterface-dev libkf6globalaccel-dev
```

## 2. Clone the Qt branch once

Already have `$HOME/OmaAsus-Qt`? Follow [Update](INSTALL.md#update).

```bash
git clone --single-branch --branch Qt-Harness https://github.com/Hieraphant/OmaAsus.git "$HOME/OmaAsus-Qt"
```

Check [the package groups](../../tests/packages.py) against the local package database. Skip the Rust APT row when rustup supplies the tools. The virtual KWin and menu checks have separate prerequisites.

```bash
python3 "$HOME/OmaAsus-Qt/tests/packages.py"
```

## 3. Configure a release build with Plasma support

```bash
cmake -S "$HOME/OmaAsus-Qt" -B "$HOME/OmaAsus-Qt/build" -G Ninja -DCMAKE_BUILD_TYPE=Release -DENABLE_PLASMA=ON -DCMAKE_REQUIRE_FIND_PACKAGE_LayerShellQt=ON -DCMAKE_REQUIRE_FIND_PACKAGE_KF6GlobalAccel=ON -DBUILD_TESTING=ON
```

This configuration requires both KDE adapters. Look for `Quick placement via LayerShellQt` and `Keyboard shortcut via KGlobalAccel`. Missing messages indicate that the corresponding Plasma integration needs checking.

## 4. Compile and test

Cargo resolves the shared `fa617nt-telemetry`, `fa617nt-execution` and
`fa617nt-hardware` libraries from a single H009 source revision in
`core/Cargo.toml`, `e306368b2eec32427b7fc831a81f850bbae58599`. GitHub and crates.io access are needed for uncached
sources. A populated Cargo cache also works offline. There is no separate
Iced build, hardware service installation or local Ground-Master path.

```bash
cmake --build "$HOME/OmaAsus-Qt/build" --parallel 4
```

```bash
ctest --test-dir "$HOME/OmaAsus-Qt/build" --output-on-failure
```

Check `telemetry`, `recorder`, `windows`, `scaled` and `launcher`. The launcher test uses a private D-Bus session. A skipped test still needs verification. A failure at `windowIcon().pixmap` can indicate missing `qt6-svg-plugins`.

### Run without installing

Quit any previous Qt harness, then launch the main window in simulation. A second launch on the session bus keeps the existing data source.

```bash
"$HOME/OmaAsus-Qt/build/omaasus-qt"
```

For isolated hardware backend tests, quit the first instance before
starting `"$HOME/OmaAsus-Qt/build/omaasus-qt" --mock`. It runs the shared
backend with disposable virtual files and simulated command responses.
The desktop requires no installed helper. Physical execution is disabled.

In another Konsole tab, toggle Quick.

```bash
"$HOME/OmaAsus-Qt/build/omaasus-qt" --toggle
```

Use **Ctrl+Q**, **Settings → Quit** or **Quit OmaAsus Qt** from the tray before continuing. Closing the window can leave the process running.

## 5. Create and verify the local archive

This replaces the previous Qt archive and checksums. Run the following commands in the same terminal.

```bash
mkdir -p "$HOME/OmaAsus-Qt-Release"
```

```bash
cd "$HOME/OmaAsus-Qt-Release"
```

```bash
tar -czf omaasus-qt-x86_64-linux.tar.gz -C "$HOME/OmaAsus-Qt/build" omaasus-qt -C "$HOME/OmaAsus-Qt/resources" omaasus.svg
```

```bash
install -m 0644 "$HOME/OmaAsus-Qt/Install-Build-Directions/Current/BUILD.md" .
```

```bash
install -m 0644 "$HOME/OmaAsus-Qt/Install-Build-Directions/Current/INSTALL.md" .
```

```bash
git -C "$HOME/OmaAsus-Qt" rev-parse HEAD > REVISION
```

```bash
sha256sum omaasus-qt-x86_64-linux.tar.gz REVISION BUILD.md INSTALL.md > SHA256SUMS
```

```bash
sha256sum -c SHA256SUMS
```

```bash
tar -tzf omaasus-qt-x86_64-linux.tar.gz
```

All four checksums should report `OK`. The archive should list `omaasus-qt` and `omaasus.svg`. Continue with [INSTALL.md](INSTALL.md).
