# OmaAsus · FA617NT harness

The main window and Quick share one application session. Both contain six
empty routes in checklist order. The status strip displays simulated readings
and the same sample number in both windows. The helper is offline by design.
The tray profile selector changes an in-memory label only.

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
./target/debug/omaasus
```

The test build prints the executable path. Run that executable from the
verification worktree. See the [build register](../Registers/Build-Register-Tracker/BUILD.md)
for the branch responsibilities and checks.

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
in its header to exit. No hardware tools, device permissions or elevated
setup are required for this objective.
