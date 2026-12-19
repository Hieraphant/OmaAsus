# FA617NT build register

## H001 · Application harness · 2026-12-18

**Harness verified in isolation.** Ground-Master owns production source. The common parent is
[FA617NT at 477b39d](https://github.com/Hieraphant/OmaAsus/commit/477b39dc89c9d5180dd8d9cc045343ac0c9f5f09).
[Checklist v3](../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html)
and the [hardware documents](../../../Verified-Hardware-and-Checklist/Hardware-Paths)
remain unchanged. The reference `app.rs` is outside the crate.

| Responsibility | Branch | H001 scope |
| --- | --- | --- |
| Source and register | Ground-Master | [Rust crate](../../Latest-Build) and this record |
| Compilation | Building-grounds | Local worktree with the same crate inputs, debug executable and unit test binary |
| Independent checks | Testing-Ground | Local worktree, private X11 display and private D-Bus session |
| Approved artifacts | Latest-Compiled | None |

### Checklist coverage

This objective implements the frame around the pages. The checklist retains its original decisions and all device-specific acceptance criteria.

| Checklist reference | Harness behavior | Remaining work |
| --- | --- | --- |
| win01, win02, win04, win05, win09, win10 | Dashboard, Processor, Graphics, Cooling, ASUS and Settings in both windows | All six page bodies |
| shared-6c5bc5ad, win11-01231fb7, win11-847ad5f2 | Shared routes and rendering, independent selections, wrapped Quick tabs and scrollable content | Editors, draft state and application logic |
| win11-88dbe843, win10-b760c4f6 | Explicit transfer to the main window, close to tray, Quick width 360–640 px, helper offline | Placement and appearance settings, helper connection |
| quick-shortcut | `omaasus toggle` and single-instance activation through the session bus | Shortcut recording and desktop registration |
| win10-9d8ca56c, win07-bc35177e | Tray window actions, simulated built-in profile selection and explicit Quit | Saved profiles and profile management |
| shared-08eead00, win10-847ad5f2, win11-90833ce4 | One 2 Hz synthetic source for CPU Tctl, RX edge and separate CPU and GPU fan speeds | Real readers, rate setting, timestamps, stale and failure states, source-specific schedules |
| shared-da10503b, shared-ed224096, shared-9be64605 | No device access or application of settings | Future controls must share startup MUX and live panel checks, guarded writes and readback |

### Implementation

One Iced daemon owns the view state and simulation. Quick is a second native
window. The tray keeps the process reachable when both windows close. If the
desktop has no tray watcher, closing the last window minimizes it and an
in-window Quit action is available. Losing the watcher while hidden restores
the main window. Profile selection only changes the displayed app profile.

Iced 0.14 uses Tiny Skia, crisp rendering, Tokio, X11 and Wayland. ksni 0.3.6
provides StatusNotifierItem and D-Bus menus. The application directly uses
the same zbus 5 dependency for single-instance activation. Its session
interface only accepts Show and Toggle. No compositor extension, hardware
helper or production telemetry source is part of this build.

### Verification

The local worktrees started at the same parent. Only Ground-Master receives
a source commit. Compilation used a byte-identical copy of the manifest,
lockfile and Rust modules. The verification worktree ran the resulting
binaries. No test executable, screenshot or release package is in the
source commit.

| Check | Result |
| --- | --- |
| Environment | Debian 13 x86_64, workspace-local Rust, Cargo and rustfmt from the 1.92.0 toolchain. Toolchain archives checked against published SHA-256 values. |
| Dependencies | 3 direct, 299 locked registry packages across all targets. Locked Iced 0.14.0, ksni 0.3.6 and zbus 5.19.0. |
| Formatting and compilation | Passed `cargo fmt --check`, `cargo build --locked --offline` and `cargo test --locked --offline --no-run`. |
| Unit tests | 8 passed, including one sample per tick, close and reopen, and correct Quick identity during close. |
| Independent GUI checks | 57 passed in Xvfb with XFWM and a private session bus with a simulated tray watcher. All six tabs worked in both windows at default and minimum sizes. Quick retained navigation when scrolled at 360 × 300. |
| Lifecycle | Repeat launches reused the same owner. Quick transferred its page to an existing or closed main window. Tray clicks, profile selection while hidden, loss and return of the watcher, and explicit Quit passed. |
| Fallback | Verified Quick-only launch, last-window minimization, restoration, expansion and Quit with no tray watcher and again without a usable session bus. |
| Shared simulation | Both windows displayed the same sample and values between updates. Their independent redraws can briefly straddle a 500 ms tick. |

The verified debug executable had SHA-256
`87f91eaad54a085d2543d9bd26fbeba79ec0832d681d8dc9271b3521a53c085d`.
This identifies the local test build only.

The first compile exposed an incompatible font library pair. The final
lockfile uses `ab_glyph` 0.2.33 with `owned_ttf_parser` 0.25.3. The final
checks also cover the corrected narrow header, scrollbar clearance and
outgoing Quick window title.

Native Wayland and the laptop's actual tray host remain unverified.
No device integration, hardware writes, elevated operations or release
approval took place.
