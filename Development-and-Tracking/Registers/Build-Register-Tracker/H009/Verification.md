# H009 · Hardware implementation and verification

[Source](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build) · `e306368b2eec32427b7fc831a81f850bbae58599`

[Reusable backend](https://github.com/Hieraphant/OmaAsus/tree/e306368b2eec32427b7fc831a81f850bbae58599/Development-and-Tracking/Latest-Build/hardware) · [Request planner and simulator](../../../Latest-Build/execution) · [Shared telemetry](../../../Latest-Build/telemetry)

[Checklist coverage and documentation decisions](Coverage.md) · [Release tests](Tests.txt) · [Measurements](Performance.md) · [Desktop verification recipe](Performance-Verification.md) · [Screenshots](Screenshots.md)

## Branch responsibilities

| Worktree | Results |
| --- | --- |
| Ground-Master | Development and register. 85 files under Latest-Build matched the compilation inputs. |
| Building-grounds | Offline release binaries, formatting and release test compilation with Rust and Cargo 1.92.0. |
| Testing-Ground | Ran the compiled suites, mock CLI and interlock checks, desktop measurements and the separate private-bus exercise. |
| FA617NT and Latest-Compiled | Untouched. No release promotion. |

The manifest digest was `106353738d20eeb348c3f380b01a5429a8e9b1cd6c1edb7cb669f423d495be49`. Hash each workspace file except target with SHA-256. Hash the workspace-relative paths sorted by path components with a colon, each corresponding lowercase hexadecimal digest and a newline. The source tree and Rust lockfile are part of the manifest. The only new package is the local hardware crate. The 305 previous package records are unchanged by name, version and checksum.

| Release file | SHA-256 |
| --- | --- |
| omaasus | `bfed4a33b5cca6931f2ba6fb1cbad31da43742c5dcddd5772f73cf2c0cc6ac2f` |
| oma-cli | `5f953ec608a50b5a1b46e18661e0cf16d00a05faad390113905d0a2c793ab67f` |
| oma-helper | `43bf7b69c894cecfa0e4eaef7e3dd869adc32050801acf53d96b1642d9775f7a` |

The complete workspace build produced a byte-for-byte match to the GUI executable used in the timing guest. No concurrent compilation ran during timed measurements.

## Release checks

```sh
cargo fmt --all --check
cargo build --workspace --release --offline
cargo test --workspace --release --offline --no-run
```

Run the resulting test executables in the verification worktree. Run the session-bus test separately in a disposable guest. It is intentionally excluded from the ordinary host test pass.

**154 tests passed.** The main pass covered 64 application, 40 telemetry, 15 execution and 34 hardware tests. The 35th hardware test passed on a private session bus in a second guest boot. The CLI and helper use the tested library entry points. The CLI smoke tests and disabled-entry checks are additional process checks. All nine [CLI examples](../../../Latest-Build/hardware/README.md#offline-cli) also exited successfully.

Regression tests cover a missing readback after sending a command. A lost CPU, fan, brightness or cap readback reports failed verification. A different returned value reports a mismatch. An operation rejected before dispatch remains skipped. Requests without a queryable result stay unverified.

The CLI harness exercised the mock CPU, RyzenAdj, GPU, firmware, lighting, panel and manual OS command paths. It rejected an invalid SMT token and an out-of-range cap. Both live entry points refused physical operations before opening the system bus. The XML policy and bus permission files parsed successfully. Bus name, executable, service activation name and policy defaults were checked together.

## Private-bus exercise

The sandbox disallows starting a host bus socket. The offline guest supplied an isolated user session. Use a second boot of the [performance guest](Performance-Verification.md) with the hardware test executable as the single application payload and this script as the guest driver. The packer always names the application payload `/usr/bin/omaasus` inside the guest.

```sh
#!/bin/sh
set -eu
test "$(id -u)" -eq 1000
export FA617NT_PRIVATE_TEST=1
timeout 60 omaasus --ignored --exact protocol::tests::private_session_mock_helper --nocapture
```

The test-only service used a simulated polkit authority on the private session bus with the same sender check and request format as the helper. It allowed a direct SMT edit and RX cap, denied the profile SMT action while preserving the independent cap, and rejected an unauthorized firmware operation, a different caller and a missing authority. A separate mock OS service with a write-only property received one manual change from the client. The client rejected an invalid token before dispatch and kept the returned profile value empty. No host service was contacted or installed.

## What remains

- Physical commands are disabled in the client, service and Linux transport. No live GUI control is enabled. Installing system policy, connecting the GUI to an enabled helper and validating actual device effects require a separate authorized objective.
- No physical reboot, real suspend or charger delivery, active-session polkit dialog, privileged RyzenAdj command, SMN mailbox operation or device recovery was tested. Missing readbacks and command-only controls require review on real hardware.
- The firmware journal survives process restarts by design. The offline tests cover durable file replacement and simulated changed boot IDs. Only a physical restart can establish the actual timing of firmware readback.
- The composited results describe this QEMU TCG guest. Main and Quick are separate native surfaces. Matching sequences do not guarantee that the compositor displays them simultaneously. Physical performance and full Plasma integration remain unmeasured.
