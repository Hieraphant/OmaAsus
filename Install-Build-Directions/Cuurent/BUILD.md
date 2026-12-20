# OmaAsus Qt Harness (FA617NT) — Source Build, Tests & Archive

Run one command at a time in Konsole on Kubuntu 26.04 x86-64. Check the result before continuing. Only package installation needs `sudo`. The Qt harness uses simulated hardware readings and controls.

## 1. Install the build, Plasma and test packages once

```bash
sudo apt update
```

```bash
sudo apt install git build-essential cmake ninja-build qt6-declarative-dev qt6-svg-plugins liblayershellqtinterface-dev layer-shell-qt libkf6globalaccel-dev dbus-daemon libglib2.0-bin desktop-file-utils libkf6service-bin
```

Check your existing Rust toolchain.

```bash
cargo --version
```

```bash
rustc --version
```

Skip the next command when both versions are available.

```bash
sudo apt install cargo rustc
```

## 2. Clone the Qt branch once

Already have `$HOME/OmaAsus-Qt`? Follow [Update](INSTALL.md#update).

```bash
git clone --single-branch --branch Qt-Harness https://github.com/Hieraphant/OmaAsus.git "$HOME/OmaAsus-Qt"
```

## 3. Configure a release build with Plasma support

```bash
cmake -S "$HOME/OmaAsus-Qt" -B "$HOME/OmaAsus-Qt/build" -G Ninja -DCMAKE_BUILD_TYPE=Release -DENABLE_PLASMA=ON -DBUILD_TESTING=ON
```

Look for `Quick placement via LayerShellQt` and `Keyboard shortcut via KGlobalAccel`. Missing messages indicate that the corresponding Plasma integration needs checking.

## 4. Compile and test

```bash
cmake --build "$HOME/OmaAsus-Qt/build" --parallel 4
```

```bash
ctest --test-dir "$HOME/OmaAsus-Qt/build" --output-on-failure
```

Check the results for `simulation`, `windows` and `launcher`. The launcher test uses a private D-Bus session. A skipped test still needs verification. A failure at `windowIcon().pixmap` can indicate missing `qt6-svg-plugins`.

### Run without installing

Quit any previous Qt harness, then launch the main window.

```bash
"$HOME/OmaAsus-Qt/build/omaasus-qt"
```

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
install -m 0644 "$HOME/OmaAsus-Qt/Install-Build-Directions/Cuurent/BUILD.md" .
```

```bash
install -m 0644 "$HOME/OmaAsus-Qt/Install-Build-Directions/Cuurent/INSTALL.md" .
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
