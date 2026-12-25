# H007 · Resolution of the H006 findings

All 19 H006 discrepancies were corrected within the read-only scope. G2 and S4 were separate design decisions approved by the owner. See the [100-item review](Checklist.md) and [verification record](Verification.md).

## High priority · 6

| ID | Original concern | Disposition and evidence |
| --- | --- | --- |
| Q3 | A covered Quick window could freeze Main | Replaced the blocking Wayland buffer wait. In the previously failing order, Main painted Processor and Graphics, Quick closed and Quit exited. Repeated with protocol logging off and with no tray watcher. |
| P1 | Focus moved to another power field on resize | The grid keeps one child per field in source order. Typed into PPT slow across 560 → 600 → 560 px. Focus and digits stayed in that field. Skin control power was checked separately. APU slow remained unchanged. |
| P2 | A saved floor could exceed the ceiling | Check the combined saved and pending pair. Saving 4,200 MHz as a floor followed by a 3,000 MHz ceiling was rejected. The old profile, file and draft were preserved. |
| P3 | Saving could silently discard EPP | Reject a Performance governor and explicit EPP in either save order. The conflict appears beside the editor. Explicitly selecting Powersave resolves it without losing the preference. |
| A1 | A brightness save could erase the animation | Only selected, supported keyboard fields enter the local profile. Brightness retained effect and speed without RGB readback. A later save did not reinstate a cleared effect. Firmware requests stay temporary with persistence bit 0. |
| S1 | A generated profile name could block future saves | New, Duplicate, Rename and file parsing agree on ASCII case collisions. Tested uppercase collisions, file reopen, a failed replacement and successful recovery in disposable configuration directories. |

## Medium priority · 8

| ID | Original concern | Disposition and evidence |
| --- | --- | --- |
| P4 | The first slider drag stopped at the initial press | Kept the slider in the same widget position, even crossing the live value. Continuous first drags worked in both window sizes. |
| P5 | Incomplete driver data blocked the wrong edits | Validate positive driver bounds, the live opposite endpoint, saved limits and whole MHz for frequency edits. Reject missing or inverted pairs where relevant. A bad frequency sample no longer blocks an independent SMT change. |
| G1 | An unidentified RX channel enabled cap editing | Read current, default, minimum and maximum independently on every available RX sample. Missing or incorrect PPT identity suppresses draw and cap editing. Raw cap diagnostics remain in Sources. Tests include fractional, missing and changed endpoints. |
| C1 | A corrupt curve produced contradictory instructions | One parser now controls the saved label, mode and PWM preview. Invalid curves offer removal or replacement without a fabricated PWM request. Auto and valid eight-point curves remain distinct. |
| A2 | Unknown maximum allowed High brightness | All brightness edits require a fresh supported maximum. An existing blocked brightness edit remains pending when saving only a supported animation. |
| S2 | Preference errors disappeared on Dashboard and Sources | The shared window frame keeps the warning visible through navigation. Checked pixels in Dashboard and Sources in both windows and cleared the error after a successful retry. |
| X1 | Read failures lost their state or explanation | First absence is unavailable. One failed acquisition following success is stale. A second failure or loss of the fan provider is unavailable. Sleep, zero RPM and recovery have distinct tests. Inline notes, tooltips and Sources expose causes and last-good age. |
| Q4 | A trayless Quick window could stay minimized | The next toggle restores the last minimized Quick window and retains its page. Verified minimize, return and Main reopening without a watcher. Explicit Show Main also handles a compositor that ignores activation. |

## Low priority · 5

| ID | Original concern | Disposition and evidence |
| --- | --- | --- |
| G3 | One sample age appeared to describe the entire GPU | Runtime and extended detail ages are labeled separately. Detail age comes from the DPM snapshot. Source entries retain their own timestamps. |
| S3 | Navigating elsewhere cancelled shortcut recording | Only the originating window records keys. Changing tabs, opening Sources or closing the other window left the capture intact. Leaving the recording page cancelled it. The accepted shortcut remains shared. |
| X2 | Saved controls were remote from the editors | Clear and Undo are beside saved CPU, RyzenAdj, PCI-specific GPU and keyboard entries. Tested cross-window actions while inspecting another profile. Cooling retains its existing controls. |
| Q1 | The helper indicator scrolled out of Quick | Moved helper status into the fixed Quick header. All six minimum-width header captures retained it at the bottom of the page. |
| Q2 | Quick buried frequent controls | Restored typed MHz input. Collapsed the core list, temperature chart, extended profile actions, size adjustments and desktop details. Profile selection, sampling and shortcut access stay available. |

## Approved decisions · 2

| ID | Original concern | Disposition and evidence |
| --- | --- | --- |
| G2 | Independent GPU mode saving | Retained by approval. A valid performance mode can be saved on its own while an invalid cap stays in the editor. A cap-only save cannot change either mode. |
| S4 | Existing configuration format | Retained by approval. The app uses $XDG_CONFIG_HOME/omaasus/fa617nt-v1.tsv with the existing ~/.config fallback. No migration or second profile file. |
