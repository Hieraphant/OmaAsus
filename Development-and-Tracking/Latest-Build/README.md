# OmaAsus · FA617NT harness

Dashboard, Processor, Graphics, Cooling, ASUS and Settings share one
read-only telemetry service with Quick. **Sources** shows the origin and
age of each field. The tray profile is still an in-memory selection.
The only telemetry setting is the session's shared sampling rate.
[Checklist v3](../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html),
the [hardware paths](../../Verified-Hardware-and-Checklist/Hardware-Paths)
and the [installed software baseline](../../Install-Build-Directions/Installed-Software.md)
describe the target machine. The reader needs no new system service.

## Build and run

Use a regular Linux account with Rust and Cargo, a C linker, a desktop font,
and an X11 or Wayland session. The reference build uses Rust 1.92.0.
A session bus and a StatusNotifierItem host provide the tray menu.

Run these commands from the workspace directory in the compilation worktree
with the source and lockfile from the same Ground-Master revision.

```sh
cargo fmt --all --check
cargo build -p fa617nt-telemetry
cargo build --workspace --release
cargo test --workspace --release --no-run
```

Run the resulting test executables from the verification worktree.
For a desktop check, launch the compiled `omaasus --simulate` from there
in an isolated session. See the [build register](../Registers/Build-Register-Tracker/BUILD.md)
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
Run `./target/release/omaasus toggle` to show or hide Quick. If started this way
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

## Reading the Dashboard

Dashboard and Quick take a snapshot of the same store on each redraw.
Hover a graph to inspect an earlier sample. Time runs left to right. A gap
marks a failed read for that channel. Load ranges from 0 to 100 percent.
The temperature traces share a range and PPT fast has its own time scale.
The fan gauges use each fan's highest observed RPM this session. A full
bar can mean the fan has just set a new peak.

Hover a measurement for its source, age and any error. **Sources** opens
the detailed readings on that surface. **Hide sources** returns to the
graphs. The RX's runtime state applies to its own sensors. A sleeping
RX can still have a valid skin reading from RyzenAdj.

The highlighted profile follows the simulated tray selection. No settings
are applied. The profile buttons, Retry, manual OS mode and keyboard
brightness are inactive. Only brightness shows device readback in the
Quick controls. This build never queries the active OS power mode.

## Reusing the reader

[fa617nt-telemetry](telemetry) is a workspace library with its own manifest.
It depends on Tokio and zbus. A separate Rust consumer can point its path
dependency at this directory. The library has no dependency on Iced,
the tray, the app's message loop or a desktop session.

Start one [Feed](telemetry/src/worker.rs) in a Tokio runtime with the time
and I/O drivers enabled. Use the same feed for the lifetime of the process.
After starting it, the owner sends changes to the combined demand and
each consumer can subscribe to the latest immutable snapshot.

~~~rust
use fa617nt_telemetry::{Demand, Feed, Mode, Page};
use std::time::Instant;

async fn read_platform() {
    let mut feed = Feed::new(Mode::Simulation);
    let demand = Demand { main: Some(Page::Asus), quick: None, hz: 2 };
    let task = tokio::spawn(feed.start(demand).unwrap());
    let mut updates = feed.subscribe().unwrap();
    while updates.changed().await.is_ok() {
        let sample = updates.borrow_and_update().clone();
        if sample.sample_number() > 0 {
            println!("{:?}", sample.gpu_mode(Instant::now(), demand));
            break;
        }
    }
    drop(feed);
    task.await.unwrap();
}
~~~

Use `feed.update(demand)` when page visibility or sampling rate changes.
Call `feed.snapshot()` for a nonblocking view. The three workers publish
independently. Use `Store::sections` to select fields and `Store::reading`
to get their values, source, age, stale flag and any error. A missing
entry means that group has yet to report or its channels have changed.
A second `start` returns `None`. Dropping the feed stops the worker.

## ASUS readback

| Mode | dgpu_disable | gpu_mux_mode |
| --- | --- | --- |
| Integrated | 1 | 1 |
| Hybrid | 0 | 1 |
| Ultimate | 0 | 0 |

The ASUS page and Quick highlight only a fresh, valid pair. An incomplete
read or any other pair shows Unknown. Smart Access Graphics reads byte 4
after the EFI attributes in the single matching `AsusAmdAaSag-*` file.
A missing, ambiguous, truncated or invalid result affects only this BIOS
indicator. Panel Overdrive and keyboard readings are independent. A
write-only keyboard effect stays unavailable.

`GpuMode::next_step` describes one transition without applying it.
Transitions between Integrated and Ultimate pass through Hybrid.
Changing `gpu_mux_mode` needs a restart. Verify fresh readback with
`GpuStep::verify` after any required restart before planning the next step.
There is no hardware writer or restart command in this build.

## Acquisition and limits

One background clock schedules reads for the entire process. Repaints
consume the newest snapshot independently. At the default 2 Hz the
native interval is 500 ms. Change it from Settings in either window.
The coordinator coalesces due groups, caches reads and errors for that
poll, and skips overlapping work. A visible consumer in either window
shortens detail refreshes from 15 seconds to 3 seconds. Opening a page
does not force a new sample. ASUS Refresh requests platform readings.
Refresh on either graphics card requests both adapters' details. Each
request joins the next native poll, so repeated clicks in either window
share the same read and result. Neither action applies any settings.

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
