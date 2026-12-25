# FA617NT · Qt harness

This branch is a desktop experiment for the ASUS TUF A16 FA617NT on Plasma 6. Run it alongside the Iced work without installing a helper or replacing the working application. The binary, session bus name and shortcut action have their own identities.

**All readings and settings are simulated.** The two windows share one timer, the selected app profile and the keyboard brightness draft. Device edits, real profiles, telemetry collection and automatic application are outside this milestone. The harness never invokes RyzenAdj, contacts an OmaAsus helper, or opens a hardware control. Only an explicitly assigned Plasma shortcut can persist through the desktop.

![Dashboard with simulated FA617NT readings](Development-and-Tracking/Registers/Build-Register-Tracker/dashboard.png)

[See Quick at 360 px](Development-and-Tracking/Registers/Build-Register-Tracker/quick-narrow.png)

## Build on Kubuntu with Plasma 6

On Kubuntu 26.04, follow [BUILD.md](Install-Build-Directions/Current/BUILD.md) for packages, compilation, tests and a local archive. Use [INSTALL.md](Install-Build-Directions/Current/INSTALL.md) for the optional Plasma menu entry, updates and removal. The harness needs Qt 6.5 or later. Native Wayland placement uses LayerShellQt 6.3 or later.

With the dependencies installed, run these commands one at a time for a fresh checkout.

```bash
git clone --single-branch --branch Qt-Harness https://github.com/Hieraphant/OmaAsus.git "$HOME/OmaAsus-Qt"
```

```bash
cmake -S "$HOME/OmaAsus-Qt" -B "$HOME/OmaAsus-Qt/build" -G Ninja -DCMAKE_BUILD_TYPE=Release -DENABLE_PLASMA=ON -DCMAKE_REQUIRE_FIND_PACKAGE_LayerShellQt=ON -DCMAKE_REQUIRE_FIND_PACKAGE_KF6GlobalAccel=ON -DBUILD_TESTING=ON
```

```bash
cmake --build "$HOME/OmaAsus-Qt/build" --parallel 4
```

```bash
ctest --test-dir "$HOME/OmaAsus-Qt/build" --output-on-failure
```

```bash
"$HOME/OmaAsus-Qt/build/omaasus-qt"
```

For an existing checkout, follow [Update](Install-Build-Directions/Current/INSTALL.md#update). After an edit, run the build command again. Running from the build folder requires no installation or service setup. CMake runs Cargo offline for builds and tests. Cargo may refresh its lockfile. The Rust static library has zero external crates. QML and the application icons are embedded. Qt, the Qt platform and image plugins, QML modules, and optional KDE libraries remain system dependencies.

The command above requires both KDE adapters. For a plain Qt comparison use a separate build directory, omit both `CMAKE_REQUIRE_FIND_PACKAGE_` options and set `-DENABLE_PLASMA=OFF`. The configure log reports which KDE features were detected. Without LayerShellQt on Wayland, the compositor chooses the position. X11 requests placement within the screen's available geometry. A fallback placement result does not establish KWin behavior.

## Try it

- Open **Quick**, select a different page, then use its expand icon to carry that page to the main window. Otherwise each window has its own selected tab. Escape hides Quick.
- In either Dashboard change profile or keyboard brightness. Both windows and the tray profile selection share the same in-memory state. The graph starts with synthetic history. Its three traces are CPU Tctl, 680M edge and RX 7700S edge. APU package watts include the integrated GPU.
- In Settings change the shared rate between 1 and 5 Hz. Adjust Quick's position, width, maximum height, margin and opacity. The minimum height setting means fit the current screen.
- Left-click the tray icon to toggle Quick. Middle-click opens the main window. Right-click opens the menu with app profiles and Quit. When the tray is available, closing both windows leaves the process running. Without a tray, hiding the last Quick window returns you to the main window. Closing the last main window exits. Use Ctrl+Q or Settings → Quit to exit explicitly.
- On Plasma with KGlobalAccel, use Settings to record, confirm or clear a shortcut. Cancel keeps the previous assignment. You can also bind the absolute path to `build/omaasus-qt --toggle` through the desktop. Use only one registration for a given key. A running instance receives the action over the user's session bus. Without a session bus, each launch is independent.

## Testing and comparison

CTest runs the Rust unit tests and an offscreen Qt test with the software renderer. With `dbus-run-session` and `gdbus` installed, it also checks the second-launch path on a private session bus. The optional `OMAASUS_CAPTURE` setting selects an output directory for screenshots from the `windows` test.

For a fair comparison with Iced, use the same FA617NT, Plasma session, monitor scale and 2 Hz stream. Compare a clean release build and a single-page edit separately. Record the active renderer and compare proportional memory from `/proc/<pid>/smaps_rollup` and CPU while showing Dashboard, showing both windows, then hiding both. Check the tray after a Plasma restart, shortcut conflicts, each anchor at 360 and 640 px, and focus after reopening Quick. Keep simulated results separate from physical hardware evidence.

## Boundaries

The [checklist](Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html) and [hardware paths](Verified-Hardware-and-Checklist/Hardware-Paths) define behavior. The reference [app.rs](Development-and-Tracking/app.rs) is outside the build. The [build register](Development-and-Tracking/Registers/Build-Register-Tracker/Qt-Harness.md) tracks the work on this branch.
