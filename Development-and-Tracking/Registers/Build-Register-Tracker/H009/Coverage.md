# H009 · Execution coverage

The reference is the [v3 checklist](../../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html), SHA-256 `714b654bab107c207ba67f4c9bce2ab4d769bd22e77ff6c50fb4ffc25d66647c`. The [H007 review](../H007/Checklist.md) accounts for the original 100 rows. [H008](../H008/Checklist.md) covered 26 of the remaining 27 execution items through simulation. This update covers the hardware implementation for item 100 and revisits the related rows. The tests use mocks. No row is certified on a physical FA617NT by H009.

## Item 100 · Shared device access

| Requirement | Implementation | Evidence |
| --- | --- | --- |
| Same hardware identities in both windows, CLI and helper | Shared [telemetry](../../../Latest-Build/telemetry/src/lib.rs) PCI paths, [request rules](../../../Latest-Build/execution/src/lib.rs) and [hardware resolution](../../../Latest-Build/hardware/src/devices.rs). CLI aliases map to the same keys as Main and Quick. The live GUI remains read-only. | Tests distinguish PCI roots, wrong drivers, current limits, sleeping hardware, missing nodes and unrelated settings. |
| Explicit native CPU permission | Polkit receives the unique D-Bus sender. Direct SMT edits have a dedicated active-local action for on or off. Other direct CPU edits use normal control. Saved SMT and firmware operations retain advanced authorization. No shell elevation or global permission changes. | [Protocol tests](../../../Latest-Build/hardware/src/protocol/tests.rs) cover action selection, wire format, mixed authorization, cleared fields and retries. |
| Three ASUS modes | Both executors use the same [mode pairs and step planner](../../../Latest-Build/telemetry/src/asus.rs). Hardware reads both attributes around each change. SAG has no command. | [Firmware tests](../../../Latest-Build/hardware/src/firmware.rs) exercise all six routes, mismatched start, failed operations, interrupted submission, changed boot identity and rejected continuation. |
| Current availability and limits | Requests recheck the online CPU set, driver ranges, GPU runtime, amdgpu identity, PPT label and µW bounds, active fan table and keyboard maximum. | [Device tests](../../../Latest-Build/hardware/src/tests.rs) change a cap endpoint after validation, interrupt fan staging, test partial CPU failure and mirror sysfs under a disposable root. |
| Preserve requests and selective recovery | The caller owns the saved profile. The helper has no profile file access. The response retains the scope. Retry takes the latest saved or edited fields, excluding cleared and successful items. Firmware stays out of saved requests and Retry. | [Application dispatch tests](../../../Latest-Build/src/dispatch/tests.rs) and the protocol tests cover these boundaries. |

## Related checklist requirements

| Items | H009 behavior |
| --- | --- |
| 1, 69, 73, 75, 80, 82, 88, 90, 92, 97–99 | Both window trees and automatic simulation events use the existing request lane. The backend accepts the same typed settings. Manual OS mode belongs to the unprivileged client, outside the helper and profiles. A client must explicitly supply a profile's saved fields. |
| 8, 74, 96 | The shared collection clock and one history insertion per publication remain intact. The windows use damage-aware background clears. Straight graph segments skip redundant line joins within one-eighth logical pixel. Extrema, gaps, original timestamps and point inspection remain intact. |
| 19, 20 | Check and read back requested fields on online cores. Governor precedes EPP. Floor and ceiling use kHz and safe ordering. Already matching cores need no duplicate write during recovery. |
| 40 | [RyzenAdj](../../../Latest-Build/hardware/src/ryzen.rs) maps both behavior flags and all 15 numeric inputs. Verify 11 LIMIT fields, two time constants and STT_MIN_LIMIT. Commands without confirmed readback remain unverified. Tests distinguish a successful command with unchanged STAPM time from a verified update. |
| 45, 50, 51 | Separate performance controls. Cap changes use RX PPT only. Blank cap fields send no cap request. The helper reads both current µW bounds in the same directory as the write, then reads the cap back. |
| 53–57 | Resolve RPM and curve providers separately. Check the ASUS table throughout staging, write eight ordered pairs, enable the selected fan and compare raw readback. Auto leaves other controls untouched and compares readable companion and power settings. Incomplete preservation evidence is identified separately. |
| 58–63 | Use valid firmware pairs only. Recheck the confirmed start. Require a changed boot ID and fresh verification of Hybrid before completing Ultimate → Integrated. Incomplete or mismatched pairs stop the sequence. No owner check, SAG gate or boot VGA dependency. |
| 64–67 | Brightness and temporary animation have distinct controls. A six-field animation packet cannot select persistent firmware storage. A control without readback cannot be reported as verified. |
| 68 | Re-check and setup information remain in Settings. The [service definitions](../../../Latest-Build/hardware/data) are review inputs. No installation or physical activation occurred. |

## Documentation decisions

- [AMD.md](../../../../Verified-Hardware-and-Checklist/Hardware-Paths/AMD.md) gives per-core boost writes. The checklist also lists a global boost attribute. This backend targets the documented online per-core controls only. It does not issue a second global write. SMT, frequency controls and numerical Custom EPP are specified in the checklist. The AMD path list names only EPP presets. Hardware acceptance of numerical EPP remains unverified.
- The example RX range is device state. A fresh cap request uses the actual endpoints. No captured wattage or observed maximum substitutes for the endpoints.
- [ASUS.md](../../../../Verified-Hardware-and-Checklist/Hardware-Paths/ASUS.md) and [GPU-READS.md](../../../../Verified-Hardware-and-Checklist/Hardware-Paths/GPU-READS.md) define the pair. The checklist defines sequencing and restart requirements. The documents do not specify when a staged MUX value first becomes readable. Both the last confirmed and staged pair are treated as pending until independent post-boot verification. An unexpected pair stops the transition.
- [Installed-Software.md](../../../../Install-Build-Directions/Installed-Software.md) identifies the existing RyzenAdj installation. No packages, privilege bits, polkit rules or services were changed on a host.
