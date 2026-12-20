# OmaAsus · FA617NT harness

Dashboard, Processor, Graphics, Cooling, ASUS and Settings share one
read-only telemetry service with Quick. **Sources** shows the origin and
age of each field. The tray profile is still an in-memory selection.
The only telemetry setting is the session's shared sampling rate.

## Build and run

Use a regular Linux account with Rust and Cargo, a C linker, a desktop font,
and an X11 or Wayland session. The reference build uses Rust 1.92.0.
A session bus and a StatusNotifierItem host provide the tray menu.

Run these commands from the crate directory in the compilation worktree
with the source and lockfile from the same Ground-Master revision.

```sh
cargo fmt --check
cargo build --locked
cargo test --locked --no-run
./target/debug/omaasus --simulate
```

The test build prints the executable path. Run that executable from the
verification worktree. See the [build register](../Registers/Build-Register-Tracker/BUILD.md)
for the branch responsibilities and checks.

### Choose a source at first launch

| Command | Behavior |
| --- | --- |
| `omaasus` | Linux readback on the FA617NT, using the signed-in account |
| `omaasus --simulate` | In-memory demonstration through the same parsers |
| `omaasus --fixture DIR` | Replay a directory mirroring `proc/` and `sys/`, with optional `ryzenadj.txt`, `services/helper` and `services/ppd` at its root |
| `omaasus toggle` | Show or hide Quick, starting in live mode if no owner exists |

Use a trusted fixture directory. Missing files produce unavailable readings.
The two offline modes never start RyzenAdj or query the system bus.
The graphical session, tray and single-instance activation still use the desktop.
Quit from the tray before switching sources.

A second launch focuses the existing main window on the same session bus.
Run `./target/debug/omaasus toggle` to show or hide Quick. If started this way
with no existing instance, only Quick opens. Without a session bus, each
launch runs independently.

## Check the window behavior

1. Select each of the six tabs. Select **Toggle Quick** and navigate in Quick.
   Both windows keep independent page selections and show the same sample.
2. Resize Quick to 360 px wide. Keep the six labels visible and scroll the
   content below the tabs. **Open main window** moves the selected page to
   the main window and hides Quick.
3. Left-click the tray icon to toggle Quick. Middle-click to show or focus
   the main window. Right-click to select a simulated app profile.
4. Close both windows. Reopen them from the tray and check that their state
   survived. Choose **Quit OmaAsus** in the tray menu to exit.

If the tray is unavailable, the last window minimizes on close. Use **Quit**
in its header to exit. The offline checks need no laptop hardware or helper.

## Acquisition and limits

One background clock schedules reads for the entire process. Repaints
consume the newest snapshot independently. At the default 2 Hz the
native interval is 500 ms. Change it from Settings in either window.
The coordinator coalesces due groups, caches reads and errors for that
poll, and skips overlapping work. A visible consumer in either window
shortens detail refreshes from 15 seconds to 3 seconds. Opening a page
does not force a new sample. The startup MUX is read once, even on failure.
Panel ownership remains a separate observation.

- The native worker reads CPU counters, temperatures, GPU sensors, actual
  RX cap bounds and ASUS tachometers. It also handles due configuration,
  cooling, platform and inventory reads. CPU load and energy rates need
  a second sample. Package power can fall back to the 680M PPT channel.
  The source label identifies this case. Package readings overlap and
  must never be added together as CPU-only or total system wattage.
- An independent worker runs `/usr/local/bin/ryzenadj --info --dump-table`
  with a 2.5 second timeout. Missing permissions leave individual readings
  unavailable. The two time constants require a supported report. The
  skin power limit uses the readable kernel PMF field on a matching
  FA617NT. No SMN mailbox transaction is issued.
- A separate bus task checks ownership of the helper and power profiles
  service names without activating either service. A running bus name
  establishes presence only. No helper capability or authorization is
  assumed. The active OS power mode is never queried.
- Field failures stay local. Missing samples create gaps, and a prior
  good value never replaces a failed read. Graphs keep the last 120
  samples per tracked channel in memory. Fan peak labels describe this
  session only.

The current views expose the readbacks for verification. Device controls,
profile persistence, write authorization and release packaging are outside
this objective.
