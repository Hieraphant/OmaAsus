# H007 · Verification

[Production source](https://github.com/Hieraphant/OmaAsus/tree/11f00e112f3ea421afbaf8998b04170e0ebf564f/Development-and-Tracking/Latest-Build) at `11f00e112f3ea421afbaf8998b04170e0ebf564f` was matched across Ground-Master and Building-grounds. Ground-Master contains development and this register. Compiles used Building-grounds. Testing-Ground ran the release tests and the desktop guests. No supporting branch, baseline, installed system or release channel was updated.

## Inputs

- [Hardware paths](../../../../Verified-Hardware-and-Checklist/Hardware-Paths/) for AMD, ASUS and the GPU read contract. [ASUS.md](../../../../Verified-Hardware-and-Checklist/Hardware-Paths/ASUS.md) documents the temporary animation bit. [GPU-READS.md](../../../../Verified-Hardware-and-Checklist/Hardware-Paths/GPU-READS.md) identifies the RX PPT channel and independent limits.
- [Installed software](../../../../Install-Build-Directions/Installed-Software.md) is the target baseline. The test guest is an isolated KDE compositor environment, not a copy of the owner's Kubuntu installation.
- [Checklist v3](../../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html) at [the input commit](https://github.com/Hieraphant/OmaAsus/commit/319c48ba410398f50777755568e7433835d3a9ae), SHA-256 `714b654bab107c207ba67f4c9bce2ab4d769bd22e77ff6c50fb4ffc25d66647c`. All 100 item IDs and the embedded data matched H006. Offline browser inspection covered six pages and six Quick views at seven sizes, with 42 reference captures and an extra iGPU view. The preview still accepts the conflicting CPU pairs. Those were rejected in the app per the owner’s direction.

## Release build and isolated tests

Rust and Cargo 1.92.0. Ran `cargo fmt --all --check`, `cargo build --workspace --release --offline` and `cargo test --workspace --release --offline --no-run`. Executed both test programs under Testing-Ground. An additional target directory built the dependency tree from scratch and was rebuilt with the final source. Both targets produced the same release executable.

- **90 passed** across 40 reusable telemetry tests and 50 application tests. No failures or ignored tests. The [input regression tests](https://github.com/Hieraphant/OmaAsus/blob/11f00e112f3ea421afbaf8998b04170e0ebf564f/Development-and-Tracking/Latest-Build/src/processor/interactions.rs) use Iced widget trees with state carried between events.
- The two targets produced SHA-256 `29a71919de16f6503d95051e49ea8b7ce9cb44568ac4d75e10e71388c1241c43` for `omaasus`. This identifies the test binary only. No binary is published here.
- Both copies of the final 57 input files matched. The [telemetry crate](https://github.com/Hieraphant/OmaAsus/tree/11f00e112f3ea421afbaf8998b04170e0ebf564f/Development-and-Tracking/Latest-Build/telemetry) remains independent of Iced. Both windows share the worker, drafts and profile store.
- The Cargo lockfile still contains 304 package entries including the workspace. The [local softbuffer 0.4.8 patch](https://github.com/Hieraphant/OmaAsus/tree/11f00e112f3ea421afbaf8998b04170e0ebf564f/Development-and-Tracking/Latest-Build/vendor) changes only the Wayland backend in the Rust dependency source. The event thread drains queued releases and uses fresh storage if a compositor still holds the back buffer. This may cost an additional allocation on slow releases. Both licenses and upgrade guidance are included.
- Disposable XDG directories exercised case collisions, duplicate and malformed records, partial keyboard saves, a failed profile replacement, rollback with draft retention, repair, reopening, Clear and Undo. Two new tests initially collided in the same temporary directory. The final harness separates them by scenario, process and thread. No owner configuration was used.

## Application events and read-only sources

The offscreen Iced driver used the production application with a test entry point. The driver exercised 84 tab hit tests, 131 control clicks and 243 renders across simulation and eight synthetic scenarios. Widths spanned 760–1440 px in Main and 360–640 px in Quick. Tall layouts exposed the whole scrollable body for inspection. They are not native window sizes.

The run counted 4,658 file opens across 1,498 fixture files with zero monitored writes. Content digests were unchanged. Selected native sources, both fans, RX power endpoints and RyzenAdj were compared with the appropriate sample counts. The sleeping RX had no hwmon polling. No DRM ownership discovery, boot VGA or SMN mailbox path was observed. The simulated run yielded 40 native samples, 40 native history entries and six APU history points.

| Fixture | Native samples | History | APU reports | Files | Opens |
| --- | --- | --- | --- | --- | --- |
| hybrid | 39 | 39 | 6 | 188 | 2780 |
| missing | 4 | 4 | 1 | 184 | 324 |
| unlabeled | 5 | 5 | 1 | 186 | 381 |
| wronglabel | 4 | 4 | 1 | 188 | 334 |
| suspended | 2 | 2 | 1 | 188 | 155 |
| integrated | 2 | 2 | 1 | 188 | 228 |
| ultimate | 2 | 2 | 1 | 188 | 228 |
| invalid | 2 | 2 | 1 | 188 | 228 |

The sampling counts reflect one timed run and can vary with rendering speed. Every scenario preserved one native history entry per sample. The application rejects a second acquisition worker. Injection and rendering verified a missed read, recovery, power identity, zero RPM, sensor absence, suspend, keyboard limits and invalid firmware combinations.

## Desktop verification

The [offline guest recipe](../H005/Offline-Desktop.md) supplies the pinned Debian components. QEMU 10.0.13 used TCG with two vCPUs, 1,536 MiB, no network or host display, a private D-Bus session, Xvfb and KWin 6.3.6 Wayland. The simulated release process ran as UID 1000 with DISPLAY unset. A watcher exercised StatusNotifierItem and the D-Bus menu. It was omitted in the trayless run.

1. Visit all six Main tabs. Open Quick by CLI and repeat the six-tab sequence. Match the active tab color and title and reject blank or duplicate frames. Close Quick by tray. Create a local profile, select it from the tray and read back its checked menu state. Close Main, reopen from the tray, invoke Main again and confirm one owner. Reopen Quick, select ASUS and expand to Main. The native window counts were 1 → 2 → 1 → 0 → 1 → 1 → 2 → 1. Quit released the application name.
2. Cover Quick by clicking Main. Navigate Processor → Graphics, toggle Quick off and Quit with protocol logging disabled. Repeat using tray activation, minimize Main to reveal Quick, close Quick, then reopen Main on Graphics. The final capture must show the Graphics body and active tab, even if KWin ignored the ordinary focus request.
3. Without a watcher, open both windows, close Main and toggle Quick twice. Confirm the first toggle minimizes the last window and the next restores it. Reopening Main returns the count to two under the same D-Bus owner.
4. For the repeat run, wait for the requested title and allow the compositor to present before capturing. A fixed delay during concurrent compilation caught the previous body in one early capture and timed out in another run. A title alone was not counted as evidence of a painted page. See [screenshots](Screenshots.md).

If Wayland does not focus Main after an explicit activation, the app can replace that native surface once, carrying forward the page, shared state, size and maximized state. The compositor may reposition the replacement and native scroll or focus state can reset. The trayless fallback likewise reopens a parked surface. Neither path starts a second worker.

## Outstanding

All hardware operations remain deferred. The build offers local editing, profile persistence, simulations and request previews. Live Apply, verification, retries, startup and resume actions, manual OS power and brightness changes, firmware transitions, restart continuation and access policy still require a separate execution objective. The owner’s STT minimum result is recorded as device evidence. This run never issued a mailbox request. Physical FA617NT telemetry, full Plasma shell behavior, global desktop shortcut registration and long-duration GPU or compositor testing were outside this run.
