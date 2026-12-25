# FA617NT · Qt harness

This branch is a desktop experiment for the ASUS TUF A16 FA617NT on Plasma 6. Run it alongside the Iced work without installing a helper or replacing the working application. The binary, session bus name and shortcut action have their own identities.

**Simulation is the default.** The main window and Quick share one
[Ground-Master H009 feed](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build/telemetry).
Rust owns the read-only collectors, scheduling, cache, history and page sections.
The [Qt bridge](core/src/lib.rs) passes complete snapshots to one desktop session.
Default simulation and fixtures keep profiles in memory. Simulated execution
uses the [shared Rust execution engine](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build/execution)
with in-memory readback. Use `--mock` for the [H009 hardware backend](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build/hardware)
with virtual device paths and command responses. Only the two virtual sources
accept actions. Physical execution is disabled at build time. An explicitly
assigned Plasma shortcut can persist through the desktop.

## Choose a source

Quit the running instance before changing sources. A second launch on the same
session bus forwards the window action to the existing process.

| Launch option | Data source |
| --- | --- |
| No source option | H009 synthetic files through the shared parsers. |
| `--mock` | Disposable H009 hardware with its own initial device values. Both windows use the same telemetry feed and mock. |
| `--simulation-dir /path/to/test-directory` | Simulated devices with isolated `profiles-v1.json` and `simulation.ini` in an existing writable directory. |
| `--fixture /path/to/tree` | A local directory containing captured `sys/`, `proc/`, `services/` and `ryzenadj.txt` inputs. Missing inputs stay unavailable. |
| `--read-only` | Explicit live collection. H009 reads kernel files, probes service presence and runs the installed RyzenAdj report command. |

Use simulation or a fixture for unprivileged testing. The [installation baseline](Install-Build-Directions/Installed-Software.md#ryzenadj)
installs `/usr/local/bin/ryzenadj` as root with mode `4755`. Live collection calls
that executable with `--info --dump-table`, so the report can run with elevated
privileges even when Qt starts as the desktop user. Live collection was excluded
from verification.

Simulation, mock and fixture modes avoid live collectors. No fixture directory is bundled.
`--mock` cannot be combined with `--fixture` or `--read-only`. The backend
responds to commands in memory. A private temporary directory exports the
virtual files for the shared collector, so the displayed readings can follow
the action result on a later poll. A normal exit removes that directory.
`--simulation-dir` can persist profiles and automation with either virtual
source. Mock devices start fresh on each launch.
The [window tests](tests/smoke.cpp) construct temporary examples including binary
firmware data. The source label and helper status are separate in both windows.
**Sources** reveals the source, age and any read failure. **Refresh** on Graphics
or ASUS asks H009 for the corresponding details on its next native poll.
Settings → **Re-check** refreshes inventory and service ownership together
without starting any services.

## Try the profile editors

Every page is available in both windows. Their tabs and expanded details are
independent. Both edit the same active profile. In simulation, Apply sends a
request to the virtual device. Details lists readback and failure reasons.
Save merges explicit edits into the profile. Use Clear beside a saved row to remove that setting.
Quick offers the everyday controls and a shortcut to full management in Main.

- **Processor** keeps CPU requests separate from 15 power and thermal inputs.
  Choose Powersave before editing EPP. Performance retains dormant preferences.
  Apply sends changed CPU fields only. The next Save uses the verified subset.
  Power Apply executes the selected behavior before the filled numeric fields.
  Behavior commands and PROCHOT have no trustworthy readback. Revert affects CPU only. Clear draft
  empties the power inputs and behavior choice. Load profile draft restores them.
- **Graphics** keeps one request per PCI address. A blank RX cap or Unmanaged
  mode keeps any previously saved value. Enter whole watts within the two
  fresh bounds on a verified PPT channel. Unidentified channels retain diagnostic
  cap readings. Save mode only leaves an invalid cap in the editor and the
  saved cap untouched. Expand a card to
  inspect PCIe, memory, thresholds or driver tables.
- **Cooling** saves a preset or released point to the selected fan in the active
  profile. Choose Custom to edit. Auto retains the last custom curve. Both
  windows share one curve undo per profile and fan. Drag a point or select
  a point and use the arrow keys. Release and presets save first, then queue
  a simulated update. The current table and RPM come from the feed.
  The engine evaluates both fan requests before the other settings in a
  profile. If one fails, dependent increases on that side are skipped.
  Retry rechecks the saved fan and affected settings against current limits.
- **ASUS** previews the steps for a manual GPU Mode change. The selection
  follows the confirmed pair. Integrated and Ultimate go through Hybrid.
  A rejected change or mismatched pair stops the transition. GPU Mode is
  excluded from profiles and general Retry. Smart Access Graphics is
  informational. Confirm a target and use Simulate restart
  at a MUX boundary to verify the pair before continuing. Panel Overdrive
  and lighting changes take effect immediately in simulation. Effect Off stops animation. Brightness Off is separate.
  Save to profile records only explicitly edited selections.
- **Settings** lets you inspect a profile without activating it. Enter a name
  before New, Duplicate or Rename. Activate applies only saved requests in simulation. Clear
  removes a saved override or all overrides, preserves drafts and offers Undo.
  The default is the local fallback when deleting an active profile.

## Reproduce a partial failure

1. Start the release in simulation. Save a boost change, Slow PPT and an RX cap
   of 107 W. A power behavior selection adds a write-only request.
2. In Settings, choose the scenario with a boost failure, slow PPT mismatch and
   sleeping RX. Activate that profile. Expand Details from either window.
3. Select Normal. Retry from the other window. Only affected, retriable requests
   run again. Clearing a saved request before Retry excludes it. An OS mode
   click in Quick sends one independent, untracked simulated request.
4. For startup testing, launch with `--simulation-dir` and a fresh test directory.
   Save a profile, make it the default, enable startup, quit and relaunch with
   that directory. Resume and charger changes use the separate automation
   switch and explicit simulation buttons. Both options default off. Without
   that directory no startup preference survives exit.

In live read-only mode, explicit profile saves and the default are stored under
the Qt application config directory in `profiles-v1.json` using atomic file
replacement. Drafts and Undo stay in memory. An invalid profile file blocks
saving so its contents survive. Restore a known-good file with the app closed
and reopen to recover. The separate Ground-Master config path in
inventory is informational. Qt leaves that file untouched.

## Build on Kubuntu with Plasma 6

On Kubuntu 26.04, follow [BUILD.md](Install-Build-Directions/Current/BUILD.md) for packages, compilation, tests and a local archive. Use [INSTALL.md](Install-Build-Directions/Current/INSTALL.md) for the optional Plasma menu entry, updates and removal. Use Rust 1.88 or later and Qt 6.5 or later. Native Wayland placement uses LayerShellQt 6.3 or later.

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

For an existing checkout, follow [Update](Install-Build-Directions/Current/INSTALL.md#update). After an edit, run the build command again. Running from the build folder requires no installation or service setup. CMake builds a Rust static library. Cargo fetches the pinned H009 revision and its crates on the first build unless already cached. No second checkout or Iced installation is needed. Cargo may refresh its lockfile. QML and the application icons are embedded. Qt, the Qt platform and image plugins, QML modules, and optional KDE libraries remain system dependencies.

The command above requires both KDE adapters. For a plain Qt comparison use a separate build directory, omit both `CMAKE_REQUIRE_FIND_PACKAGE_` options and set `-DENABLE_PLASMA=OFF`. The configure log reports which KDE features were detected. Without LayerShellQt on Wayland, the compositor chooses the position. X11 requests placement within the screen's available geometry. A fallback placement result does not establish KWin behavior.

## Try it

- Open **Quick**, select a different page, then use its expand icon to carry that page to the main window. Otherwise each window has its own selected tab. Escape hides Quick.
- In either Dashboard change profile or keyboard brightness. Both windows and the tray profile selection share the same in-memory state. History builds from actual samples in the selected source. The three temperature traces are CPU Tctl, 680M edge and RX 7700S edge. APU package watts include the integrated GPU. Native package power, APU PPT, RX draw and the separate PPT fast history can overlap. Keep them separate.
- In Settings change the shared rate between 1 and 5 Hz. Adjust Quick's position, width, maximum height, margin and opacity. The minimum height setting means fit the current screen.
- Left-click the tray icon to toggle Quick. Middle-click opens the main window. Right-click opens the menu with app profiles and Quit. When the tray is available, closing both windows leaves the process running. Without a tray, hiding the last Quick window returns you to the main window. Closing the last main window exits. Use Ctrl+Q or Settings → Quit to exit explicitly.
- On Plasma with KGlobalAccel, use Settings to record, confirm or clear a shortcut. Cancel keeps the previous assignment. You can also bind the absolute path to `build/omaasus-qt --toggle` through the desktop. Use only one registration for a given key. A running instance receives the action over the user's session bus. Without a session bus, each launch is independent.

## Testing and comparison

CTest runs bridge and isolated H009 hardware tests, the shortcut recorder and offscreen Qt tests with the software renderer. The window suite checks both sets of six tabs, fixture recovery, single-stream sampling, firmware readback, graph bounds, editing, fan gestures and profile persistence. With `dbus-run-session` and `gdbus` installed, it also checks the second-launch path on a private session bus. The optional `OMAASUS_CAPTURE` setting selects an output directory for screenshots from the `windows` test.

To capture all six tabs of both windows from the running release, use the
[standalone capture plugin](tests/capture/README.md). The [offline KWin
procedure](tests/tcg/README.md) runs desktop checks inside a disposable
QEMU TCG guest when host sockets are restricted. Both use simulated data.

For a fair comparison with Iced, use the same FA617NT, Plasma session, monitor scale and 2 Hz stream. Compare a clean release build and a single-page edit separately. Record the active renderer and compare proportional memory from `/proc/<pid>/smaps_rollup` and CPU while showing Dashboard, showing both windows, then hiding both. Check the tray after a Plasma restart, shortcut conflicts, each anchor at 360 and 640 px, and focus after reopening Quick. Keep simulated results separate from physical hardware evidence.

## Boundaries

The [checklist](Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html) and [hardware paths](Verified-Hardware-and-Checklist/Hardware-Paths) define behavior. The reference [app.rs](Development-and-Tracking/app.rs) is outside the build. The [build register](Development-and-Tracking/Registers/Build-Register-Tracker/Qt-Harness.md) tracks the work on this branch.
