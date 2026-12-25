# FA617NT hardware backend

**Physical execution is disabled.** This tree contains the implementation, a mock adapter and service definitions for review. The release GUI still offers hardware actions only with `--simulate`. The CLI uses a separate virtual file tree with `--mock`. The shipped helper exits before acquiring a bus name. Do not install the service files for this objective.

## Reuse

The Rust package `fa617nt-hardware` has no Iced dependency. Use path dependencies on this directory and [fa617nt-execution](../execution) for the command types. The [telemetry crate](../telemetry) defines the two PCI identities, three firmware modes, mode sequencing, RyzenAdj decoder and simulated source files. No new external crate was added.

```rust
use fa617nt_execution::{Outcome, Request};
use fa617nt_hardware::Mock;

let mut devices = Mock::default();
let report = devices.execute(Request::Apply(vec![
    ("RX 7700S (0000:03:00.0) · Power cap (W)".into(), "108".into())
]));
assert_eq!(report.items[0].outcome, Outcome::Applied);
```

For a desktop integration, pass the same typed request to `Client::submit(request).await`. The client returns a permission error for physical operations in this build. There is no runtime flag, environment variable, configuration entry or alternate sysfs root for enabling writes. The live reader and the fixture reader remain separate. The GUI simulation uses the same execution rules with an in-memory register bank.

The [client and helper](src/protocol.rs) exchange an operation name and typed pairs over `com.omaasus.Helper1` at `/com/omaasus/Helper1` using `ExecuteFA617NT`. The helper resolves paths, reads live prerequisites, validates commands and performs fresh readback on the serialized device worker. It never accepts a path, executable, raw mailbox message or policy ID as a command. The message envelope admits up to 64 fields with keys up to 256 bytes and values up to 1,024 bytes, comfortably above the set of device controls. Blank values leave the corresponding setting untouched. Unsupported settings produce an individual skipped result.

A response contains the requested keys, outcomes and details in `response.report`. `response.retry(&current_values)` derives a new request from the current saved settings or explicit draft. A cleared key drops out. Successful and unverified operations stay out of Retry. The next submission resolves the active devices and limits again. A panel change has its own typed retry. A failed or mismatched GPU Mode request always requires review.

## Offline CLI

Run these examples with the compiled CLI in the testing worktree. Each process starts with a fresh virtual device.

```sh
oma-cli status
oma-cli --mock apply governor=powersave epp=balance_performance boost=Off
oma-cli --mock apply rx-cap=108 rx-mode=auto igpu-mode=low
oma-cli --mock apply fast-limit=43.125 slow-time=5 tctl-temp=88
oma-cli --mock apply cpu-fan=Auto
oma-cli --mock profile brightness=Med effect=Breathing speed=Slow
oma-cli --mock panel on
oma-cli --mock os-mode balanced
oma-cli --mock gpu-mode Hybrid Ultimate --confirm
```

The CLI accepts the exact application field names as well as the aliases listed by `oma-cli --help`. Power and current fields accept W and A to three decimal places. Temperatures, time constants, frequency settings, cap watts and PROCHOT use whole units. The `profile` command takes an explicit set of saved fields. It does not change the application's active profile or read a user's profile store as the helper. A nonzero exit means an error or a skipped, failed or mismatched result. Pending and unverified results must be interpreted by their status.

## Device operations

| Area | Execution and verification |
| --- | --- |
| Processor | Re-read the online set and policy fields. Send only requested edits. Recheck Powersave before EPP. Validate both frequency endpoints and order crossing changes in kHz. Read each requested policy back. SMT uses only on or off. |
| RyzenAdj | [Adapter](src/ryzen.rs) uses the installed absolute binary, fixed switches and a bounded response. Behavior precedes numeric commands. Use LIMIT fields, the two documented PM table offsets and the kernel STT limit. The fixed SMN query is available only in the gated transaction path with matching board and table identity. PROCHOT and behavior have no verified readback. |
| Graphics | Resolve the PCI device and amdgpu interface independently of its peer. Do not touch sleeping graphics. The cap belongs only to RX PPT. Re-read both endpoints in the same directory immediately before writing µW, then read back the cap. |
| Cooling | Identify ASUS PWM separately from RPM. Check the active table through the update. Write all eight temperature and PWM pairs, activate and verify. Auto changes only the targeted enable field. Compare readable companion curve and power settings. Report incomplete preservation checks. |
| ASUS | Check panel and brightness through their own attributes. Effects use the temporary six-field packet. A write-only command stays unverified. SAG has no writer or authorization role. |
| OS power | A manual request goes directly from the user client to power-profiles-daemon. No profile data, helper elevation, state lookup or monitoring. |

A failed operation does not imply that the earlier portion of a batch rolled back. Check the returned details. CPU recovery skips already matching cores. A fan retry restages the requested curve after checking the current table. No automatic factory reset or inverse power command is sent.

## Manual firmware recovery

Use `gpu-mode FROM TO --confirm` only for an explicit mode selection. Include the starting mode shown to the user. Integrated can interrupt RX workloads. Firmware pairs are in `dgpu_disable`, `gpu_mux_mode` order.

| Mode | Pair |
| --- | --- |
| Integrated | 1, 1 |
| Hybrid | 0, 1 |
| Ultimate | 0, 0 |

A dGPU-only step needs immediate paired readback. MUX changes stage a restart. The helper records the last confirmed pair, goal, boot identity and transaction state in a service-owned journal under `/var/lib/omaasus`. The initial record is durable before the command. A fresh boot and explicit `verify-restart` are required to continue. No command reboots the system. The two indirect routes verify Hybrid. Ultimate to Integrated waits for the new boot before disabling the RX. A failed read or mismatch stops the sequence. An interrupted submission cannot authorize the final disable. A malformed journal remains available for manual inspection. Firmware requests never enter profiles or general Retry.

For a multi-step offline test, keep one `Mock` instance alive, submit `Request::GpuMode`, call `mock.reboot()` and submit `Request::Restart`. See [all six transition tests](src/firmware.rs).

## Helper and permissions

The GUI and CLI belong to the signed-in user. The system bus supplies the caller's unique name to polkit. Failure to obtain authorization denies the protected action. A disconnected caller cannot proceed after the authorization dialog. An explicit native CPU request never asks for interactive authentication. Saved SMT and firmware requests retain advanced authorization. The helper serializes transactions, including post-restart verification.

| Component | Intended system location |
| --- | --- |
| `oma-helper` | `/usr/bin/oma-helper` |
| [Bus activation](data/com.omaasus.Helper1.service) | `/usr/share/dbus-1/system-services/com.omaasus.Helper1.service` |
| [Bus permissions](data/com.omaasus.Helper1.conf) | `/usr/share/dbus-1/system.d/com.omaasus.Helper1.conf` |
| [Polkit actions](data/com.omaasus.helper.policy) | `/usr/share/polkit-1/actions/com.omaasus.helper.policy` |
| [Service unit](data/oma-helper.service) | `/usr/lib/systemd/system/oma-helper.service` |

These paths describe the intended integration. No unit, policy, service, account or binary was installed. Settings → Re-check reports file presence and bus ownership independently of permission to execute. The device definitions are in [Hardware-Paths](../../../Verified-Hardware-and-Checklist/Hardware-Paths/). The [installation baseline](../../../Install-Build-Directions/Installed-Software.md) documents the existing RyzenAdj binary and kernel module.
