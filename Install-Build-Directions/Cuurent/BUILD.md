# OmaAsus Qt Harness (FA617NT) — Source Build, Tests & Archive

Use Bash in Konsole on Kubuntu 26.04 x86-64. Run one block at a time and stop if a command fails. Only package installation needs `sudo`. Hardware readings and controls are simulated. This branch builds directly from source with CMake, Ninja and Cargo. There is no patch to apply.

**To try it first**, run steps 1–4 and [launch from the build folder](#run-without-installing). Step 5 prepares the local archive for [INSTALL.md](INSTALL.md).

## 1. Install the build, Plasma and test packages once

```bash
(
    set -e
    sudo apt update
    sudo apt install git build-essential cmake ninja-build \
        qt6-declarative-dev qt6-svg-plugins \
        liblayershellqtinterface-dev layer-shell-qt libkf6globalaccel-dev \
        dbus-daemon libglib2.0-bin desktop-file-utils

    if ! command -v cargo >/dev/null || ! command -v rustc >/dev/null; then
        sudo apt install cargo rustc
    fi
    cargo --version
    rustc --version
)
```

Kubuntu 26.04 pulls in Qt Base and the required QML modules through `qt6-declarative-dev`. If you use rustup, run this from a shell where your usual Cargo and Rust are on `PATH`.

## 2. Clone the Qt branch once

```bash
git clone --single-branch --branch Qt-Harness \
    https://github.com/Hieraphant/OmaAsus.git "$HOME/OmaAsus-Qt"
```

Already have this checkout? Use [Update](INSTALL.md#update) to pull the current branch. Your existing `$HOME/Omaasus` folder stays separate.

## 3. Configure a release build with Plasma support

```bash
cmake -S "$HOME/OmaAsus-Qt" -B "$HOME/OmaAsus-Qt/build" -G Ninja \
    -DCMAKE_BUILD_TYPE=Release -DENABLE_PLASMA=ON -DBUILD_TESTING=ON
```

Look for both `Quick placement via LayerShellQt` and `Keyboard shortcut via KGlobalAccel`. CMake can finish with either integration missing. If so, check step 1 and rerun step 3 before testing that feature.

## 4. Compile and test

```bash
cmake --build "$HOME/OmaAsus-Qt/build" --parallel 4 &&
    ctest --test-dir "$HOME/OmaAsus-Qt/build" --output-on-failure
```

CMake builds the Rust library offline using the committed lockfile. Look for `simulation`, `windows` and `launcher` in CTest. The launcher test uses a private D-Bus session. A skipped test still needs verification.

If `windows` fails at `windowIcon().pixmap`, check that `qt6-svg-plugins` from step 1 is installed. Rerun step 4 after installing them.

### Run without installing

Quit any previous Qt harness first. Launch the main window as your normal desktop user.

```bash
"$HOME/OmaAsus-Qt/build/omaasus-qt"
```

In a second Konsole tab, run this twice to show and hide Quick.

```bash
"$HOME/OmaAsus-Qt/build/omaasus-qt" --toggle
```

With a tray available, closing the window leaves the process running. Use **Ctrl+Q**, **Settings → Quit**, or right-click the Qt tray icon and choose **Quit OmaAsus Qt**. This returns the first terminal to its prompt.

## 5. Create and verify the local archive

This replaces the previous Qt archive and checksums in `$HOME/OmaAsus-Qt-Release`. Run it after a successful build. The archive uses the Qt and KDE libraries on your machine.

```bash
(
    set -e
    cd "$HOME/OmaAsus-Qt"
    out="$HOME/OmaAsus-Qt-Release"
    mkdir -p "$out"
    tar -czf "$out/omaasus-qt-x86_64-linux.tar.gz" \
        -C "$PWD/build" omaasus-qt -C "$PWD/resources" omaasus.svg
    install -m 0644 Install-Build-Directions/Cuurent/{BUILD,INSTALL}.md "$out/"
    git rev-parse HEAD > "$out/REVISION"

    cd "$out"
    sha256sum omaasus-qt-x86_64-linux.tar.gz REVISION BUILD.md INSTALL.md > SHA256SUMS
    sha256sum -c SHA256SUMS
    tar -tzf omaasus-qt-x86_64-linux.tar.gz
)
```

The archive should list `omaasus-qt` and `omaasus.svg`. `REVISION` records the checkout commit. The checksums let you detect changes to these local files after packaging. Continue with [INSTALL.md](INSTALL.md).
