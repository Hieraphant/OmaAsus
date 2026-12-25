# H008 · Execution and desktop verification

The [H008 source](https://github.com/Hieraphant/OmaAsus/tree/093e1ba0cc46ba8ad5f856b45835396831ccea66/Development-and-Tracking/Latest-Build) at `093e1ba0cc46ba8ad5f856b45835396831ccea66` is a simulation build. The default live reader and fixture mode have no device execution backend. The guest used `omaasus --simulate`. No application requests went to the laptop, system helper, RyzenAdj binary or firmware. No release artifact was promoted.

## Boundaries and inputs

- [Hardware paths](../../../../Verified-Hardware-and-Checklist/Hardware-Paths/) define CPU policy names, RyzenAdj conversions, the two PCI identities, the RX PPT channel, ASUS fan controls, the three firmware pairs, independent SAG and temporary lighting.
- [Installed software](../../../../Install-Build-Directions/Installed-Software.md) describes the target installation. The offline Debian desktop is a reproducible test environment. It does not replicate the owner's Kubuntu installation.
- [Checklist v3](../../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html) has SHA-256 `714b654bab107c207ba67f4c9bce2ab4d769bd22e77ff6c50fb4ffc25d66647c`. [Coverage](Checklist.md) maps all prior open items. Neither the HTML nor the baseline documents changed.

## Release verification

| Responsibility | Evidence |
| --- | --- |
| Ground-Master | Development and this register. All 66 inputs matched the compilation worktree. Source manifest digest `b24203bb61952e9c6d800a4b1a5f1fbe1413775e60f7c3bed0e85f83575ebd14`. |
| Building-grounds | Rust and Cargo 1.92.0. Formatting check, offline release workspace build, release test compilation. |
| Testing-Ground | Ran the three compiled suites and both offline QEMU scenarios. 40 telemetry, 15 execution and 62 application tests passed. 117 total, zero failed or ignored. |
| Latest-Compiled | Untouched. This register contains test evidence only. |

The [release test log](Tests.txt) lists all 117 results in execution, telemetry and application order. An initial fan dependency test started with boost already enabled and failed to exercise an increase. The corrected test first verifies that boost is off, matching the Balanced startup profile in the guest.

The executable SHA-256 was `768ed4079e0325a73e16d9779f0508302c3a9cee99d4b79d8dec50cbe60d2926`. The timed guest and the interaction guest used the same executable. The final release build after adding integration tests produced the same hash. The digest above is SHA-256 over sorted workspace-relative filenames, a colon, each file's lowercase SHA-256 and a newline, excluding target.

```sh
cargo fmt --all --check
cargo build --workspace --release --offline
cargo test --workspace --release --offline --no-run
```

The [execution library](../../../Latest-Build/execution) depends only on [the telemetry library](../../../Latest-Build/telemetry). The lockfile grew from 304 to 305 package records with one local crate. No new third-party dependency, service, privilege escalation mechanism or helper policy was added.

## What the results establish

1. [Dispatch tests](../../../Latest-Build/src/dispatch/tests.rs) send application messages through the same session as both windows. A pending action has one completion token. A duplicate or obsolete completion cannot execute the next job. Startup, simulated resume and charger changes apply saved values. Clear removes future requests without changing the current simulated registers or the drafts.
2. [Engine tests](../../../Latest-Build/execution/src/tests.rs) exercise per-field validation, CPU policy ordering, behavior before RyzenAdj limits, command precision, firmware readback, faults, changing power boundaries and all six GPU routes. Settings and Retry use a fresh snapshot of already collected data. No render or action creates an extra telemetry sample. The synthetic bank holds confirmed settings and is overlaid on scheduled frames. Missing sources, a sleeping RX and invalid bounds stay unavailable.
3. For combined batches the simulator processes requested cooling first. A failure blocks related increases on that side. Lower or unrelated requests remain eligible. This is a conservative simulator dependency rule. It requires review against actual firmware before a hardware writer is enabled. Retry rechecks current saved keys or the affected manual draft and does not replay successful or unverified commands.
4. [Preferences tests](../../../Latest-Build/src/model/config.rs) use disposable roots for live-format and simulation-format files. An opt-in events row is allowed in the isolated simulation file. Failed saves roll back state and preserve a malformed on-disk file. The simulated directory is `$XDG_CONFIG_HOME/omaasus/simulation/`, with the usual `~/.config` fallback. A temporary lighting command and a local profile save remain independent.
5. [Presentation tests](../../../Latest-Build/src/presentation.rs) cover both draw orders, stale acknowledgments, hidden and occluded surfaces, recovery and input dispatch. The acquisition clock wakes the UI and both windows use a single immutable sample and freshness timestamp. Only one redraw is queued. The UI waits for both visible Iced trees to draw the pinned sample before accepting the latest publication. A one-second timeout lets the visible window continue if the compositor has suspended its sibling. The next paint restores pairing. History proceeds independently.

## Desktop evidence

[Measurements and uncertainty](Performance.md) · [Benchmark recipe](Performance-Verification.md) · [Interaction replay](Desktop-replay.md) · [Window captures](Screenshots.md)

QEMU 10.0.13 TCG ran two virtual CPUs with 1536 MiB RAM and no network, host disk, physical device passthrough or hardware acceleration. The guest used the H005 Linux 6.12.117 setup, KWin 6.3.6 Wayland, QPainter, Xvfb as the 1800 × 1080 compositor target and Iced tiny-skia. The application ran as UID 1000 with DISPLAY unset, a private session bus and a StatusNotifier watcher. Main and Quick were 1100 × 700 and 460 × 510 client pixels.

An early 5 Hz diagnostic showed distinct sample sequences when one window was slow. After the pairing change a 10-second trial displayed 19 matched IDs, skipped 30 on both and had zero unpaired interior IDs. The full timed runs are reported separately. Drawing acknowledgment establishes which frame Iced rendered. External pixel observation measures when a frame actually appeared. KWin can present the two surfaces at different times.

The interaction run used a disposable profile file with both event options explicitly on. Startup applied two Balanced settings. After injecting Fail and activating Performance in Quick, both windows reported one applied cap, one failed CPU fan, one skipped boost and one unverified PROCHOT request. Quick Retry produced three applied and one unverified. The exercise continued through a Hybrid-to-Ultimate preview, pending restart and verification, then the six paired views. The tray Quit action ended the guest session cleanly.

## Outstanding work

- No real writes, physical readback comparisons, authentication, CLI tuning, per-CPU permission policy or helper integration were exercised. No claims of safety for real cooling or power changes follow from these tests.
- Resume and charger changes are explicit simulated events. Restart is an in-memory checkpoint. Durable reboot continuation, recovery after process loss and real system event delivery remain separate work.
- Synthetic readbacks test register semantics. The virtual devices do not model changes in heat, workload, clocks, battery drain, fan dynamics or CPU topology after a command.
- Native FA617NT latency, power use, full Plasma tray behavior and actual firmware effects remain unmeasured. TCG and software-renderer results describe this guest only.
