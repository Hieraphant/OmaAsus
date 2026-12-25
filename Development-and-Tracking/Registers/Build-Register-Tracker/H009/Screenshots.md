# H009 · Main and Quick on KWin Wayland

The [release executable](Verification.md) ran in simulation on an 1800 × 1080 virtual display. Main was 1100 × 700 and Quick was 460 × 510. These are unscaled guest desktop captures. No physical device supplied a reading.

## Dashboard · 2 Hz

The process measurements used the normal interface. Main and Quick share the same simulated telemetry.

![Main and Quick Dashboards during the 2 Hz cost run](Dashboards.png)

## Dashboard · 5 Hz

The small stripes at the top of the two clients encode sample ID and acquisition time for the external observer. Both captured windows show sample 325.

![Two Dashboard windows displaying sample 325](Dashboard-markers.png)

## Processor · 5 Hz

Both captured windows show sample 668. This capture follows the timed interval. Its last paired Processor sample was 667.

![Two Processor windows displaying sample 668](Processor-markers.png)

The [performance report](Performance.md) gives the full sequence ranges, delays and measurement limitations. The [recipe](Performance-Verification.md) includes the external decoder.
