# Wayland presentation in the software renderer

Iced's tiny-skia renderer already uses [softbuffer](https://github.com/rust-windowing/softbuffer).
Cargo selects the local 0.4.8 package through the workspace patch. The package
is excluded from the application workspace. The original crates.io archive
checksum is `aac18da81ebbf05109ab275b157c22a653bb3c12cf884450179942f81bcbf6c3`.
The subset here includes the published manifest, source, referenced readme,
benchmark and both licenses. One trailing blank line was trimmed from the MIT
license. No new runtime dependency is required.

## Local change

Only [the Wayland backend](softbuffer/src/backends/wayland/mod.rs) differs
from the upstream Rust source. In `buffer_mut`, waiting synchronously for
a hidden surface's back buffer could stop Main, Quick and tray commands on
the common event thread. Dispatch queued releases without blocking. If
the compositor still owns that buffer, replace the back buffer with fresh
shared storage. The new buffer starts at age zero for a full repaint.
The normal reuse path is unchanged. There is no timeout loop, extra thread
or forced write to a buffer held by the compositor. Slow releases can cost
extra allocations and full redraws.

For an upgrade, repeat the H007 two-window KWin check with the upstream
backend. Remove this directory and Cargo patch together once the unpatched
dependency passes. Preserve both windows and the single acquisition worker.
