# H008 · Checklist coverage

The [v3 checklist](../../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html) still contains the same 100 IDs as the [H007 review](../H007/Checklist.md). The 73 previously covered rows retain their earlier evidence. The table revisits every one of the other 27 rows. It records implementation scope. These rows do not certify physical hardware.

The simulated application covers the execution portions of 26 rows. Item 100 is partial because no CLI or privileged hardware writer was built. Item 62 runs in one simulated process. Surviving an actual reboot requires a separate durable design.

| Item | Requirement and checklist ID | H008 scope |
| --- | --- | --- |
| 1 | Active app profile · `win01-6bc18003` | Activation, pending work, per-key reasons and independent profile and manual results appear on both Dashboards. The helper has its own state. |
| 19 | Apply and Revert · `win02-39ed15ad` | A CPU Apply selects only the explicit CPU draft. Governor and EPP respect policy order. Failed edits remain available. Revert leaves power edits intact. |
| 20 | Save into active profile · `win02-30a5d41c` | The profile holds confirmed CPU edits for the next Save. Newer draft fields take precedence. Saved governor, EPP and frequency conflicts are checked again. |
| 40 | Apply requested values · `win03-d80d1012` | The optional behavior precedes numeric commands. All 15 fields map to limit sources or explicit write-only results. Drafts survive Apply. STT can hold the STAPM time at one second. |
| 45 | Apply, Discard draft, Save active profile, Refresh · `win04-8a178661` | The 680M request targets 0000:78:00.0. The RX is independent. Refresh never sends a command. |
| 50 | Power cap request · `win04-fe7df5bb` | Validate whole watts against both current PPT endpoints in microwatts, again at execution and on Retry. Preserve unavailable and out-of-range saved values. A mode-only request cannot send a cap. |
| 51 | Apply, Discard draft, Save active profile, Refresh · `win04-a1679c9a` | The RX mode and cap are separate requests for 0000:03:00.0. A cap edit leaves both GPU modes alone. Sleeping or missing runtime state blocks only affected commands. |
| 57 | Presets and saving · `win05-ecd88324` | Release, preset and explicit Auto produce one selected-fan request. Report the local save separately. Check the active table, eight ordered points, PWM conversion and readback. Clearing a saved fan sends nothing. |
| 60 | Panel Overdrive · `win09-9f6bbf1d` | Click sets the virtual panel_od value. A mismatched readback retains the original and exposes Retry. |
| 61 | Firmware transition order · `win09-f4cc786f` | All six distinct routes exercised in the engine. Both cross-mode routes require a verified Hybrid step. The invalid pair is never selected. |
| 62 | Restart notification · `win09-9a774a05` | Pending MUX requests keep the confirmed state. Simulate restart verifies the pair before advancing. The checkpoint lasts for this process only. |
| 63 | Apply change and Cancel · `win09-f50affe0` | Shared preview, interruption warning, confirmation, cancellation and start-pair revalidation. A mismatch stops the sequence. Firmware mode cannot enter a profile. |
| 64 | Brightness · `win06-71f17897` | Immediate brightness in either window uses the current maximum and verifies the level. Off leaves effect and speed alone. |
| 65 | Effect · `win06-412b1daf` | Use the temporary RGB packet and current speed. Reset the animation to its original simulated state after a successful firmware restart. Never fabricate unavailable effect readback. |
| 66 | Speed · `win06-7ebd764c` | Combine a selected speed and effect. A speed-only edit waits when the effect is unknown. No fabricated fallback packet. |
| 69 | Reapply on resume or charger change · `win10-185ee640` | One opt-in for simulated resume or charger change. It replays only saved settings. No system event watchers. |
| 73 | Apply once at startup · `win10-c26b435b` | A separate opt-in runs at startup after the initial snapshot. Refresh, a second Start and reopening Quick do not repeat it. |
| 75 | Independent OS power mode · `win10-7a2504a9` | OS power commands are independent, one-shot and untracked. Manual actions neither activate a profile nor infer a mode from the ASUS fan table. |
| 80 | Activate, duplicate, make default and delete · `win07-86bc465d` | Activate runs saved settings. Use locally selects without running. Existing management, default fallback and deletion protections remain. |
| 82 | Apply saved values only · `win07-7a2504a9` | Only saved keys enter an activation. Clearing before execution or profile Retry removes those requests. Empty profiles send nothing. |
| 88 | OmaAsus profile · `win11-d4a87942` | Both windows see the same result. Selective Retry can be initiated in Quick following a failure in Main, and vice versa. |
| 90 | Manual OS power mode and keyboard brightness · `win11-ea20ad06` | Quick provides separate manual OS commands and immediate brightness. No OS selection is highlighted, persisted or retried. |
| 92 | One set of controls · `win11-847ad5f2` | All six tabs use the same session in Main and Quick. Device drafts, readback, confirmed mode, pending restart and Retry are shared. |
| 97 | Applying changes · `shared-ed224096` | Manual Apply, activation, automatic events and Retry go through the same execution crate. A single pending action prevents simultaneous writes. Unreadable one-shot commands stay unverified. |
| 98 | Profile application and OS power mode · `shared-9be64605` | Both options default off and persist separately in the isolated simulation file. A clear preserves device state and pending editor drafts. OS mode never enters a saved profile. |
| 99 | Failure handling · `shared-12d43ab2` | Failure, mismatch and unavailable faults are injectable. The dependent increase waits on a failed fan while an independent cap can proceed. Retry re-resolves only affected keys and validates fresh bounds. |
| 100 | Shared device access · `shared-da10503b` | The shared simulator uses the telemetry identities, explicit CPU keys and verified firmware pair. SAG is informational. CLI and helper device execution, real authorization and physical readback remain outside this simulation. |

## Related behavior

- Items 8, 74 and 96 share one native acquisition clock. A sample can reach history without being rendered under load. See [displayed cadence](Performance.md).
- Items 53–56 keep the two fan identities, the independent firmware table and the full 0–100% editor. Auto is explicit. A missing override does nothing.
- Items 58, 59 and 67 keep firmware mode, SAG and profile lighting independent. The temporary packet is distinct from saving a local profile.
- Items 76–85 and 93 retain the versioned local file, per-profile draft separation, individual clears and Undo. Save and clear are local except for the separate immediate Cooling action.

[Verification](Verification.md) · [Running windows](Screenshots.md)
