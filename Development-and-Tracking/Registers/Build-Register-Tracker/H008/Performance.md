# H008 performance and synchronization

Release executable SHA-256

`768ed4079e0325a73e16d9779f0508302c3a9cee99d4b79d8dec50cbe60d2926`

The [reproduction guide](Performance-Verification.md) contains the guest scripts, measurement procedures and analysis code. The [measurement log](Measurements.txt) retains the raw sample records. Run `python3 analyse.py Measurements.txt` in the prepared scratch directory to reproduce the statistics. The isolated desktop used QEMU 10.0.13 with two TCG vCPUs and 1536 MiB RAM, Linux 6.12.117, KWin 6.3.6 Wayland on Xvfb with QPainter, and Iced tiny-skia. Main (1100 × 700) and Quick (460 × 510) fit side by side on an 1800 × 1080 virtual display. Software emulation and CPU contention affect timing. These results do not predict performance on the physical laptop.

## Process cost at 2 Hz

The same process ran all four states in the order shown with simulated telemetry and no measurement stripes. The observer sampled CPU ticks and proportional set size (PSS) at one-second intervals over 60 guest seconds per state. CPU uses 100% for one vCPU. Peaks are the largest recorded intervals or samples. The pointer stayed at the default display center, over the Main package history chart when Main was visible.

| Dashboard visibility | Samples | Seconds | Mean CPU | Peak CPU | Mean PSS | Peak PSS |
|---|---:|---:|---:|---:|---:|---:|
| Main | 60 | 60.002 | 79.68% | 104.96% | 21.10 MiB | 21.75 MiB |
| Both | 60 | 60.001 | 89.75% | 105.00% | 24.82 MiB | 24.94 MiB |
| Hidden | 60 | 60.001 | 5.90% | 27.97% | 19.36 MiB | 19.38 MiB |
| Quick | 60 | 60.001 | 16.62% | 49.84% | 20.73 MiB | 20.76 MiB |

The first Main Dashboard pixels appeared after 2147.1, 565.0, 723.3, 837.9 and 466.8 ms across five process launches, with a **median of 723.3 ms**. The first launch included cold caches. The last polling interval ranged from 11.5 to 94.3 ms.

![Simulated Main and Quick Dashboards during the performance run](Dashboards.png)

## Display timing with both Dashboards visible

The observer read both windows together in each compositor scan. Displayed latency runs from acquisition to first observed display. Absolute skew compares the first appearances of the same sample ID. All times are guest milliseconds unless marked otherwise. Medians and 95th percentiles use observed samples.

| Rate | Seconds | Main median / p95 | Quick median / p95 | Skew median / p95 | Worst skew |
|---|---:|---:|---:|---:|---:|
| 1 Hz | 20.052 | 586.0 / 788.0 | 104.0 / 187.0 | 465.0 / 648.5 | 648.5 |
| 2 Hz | 60.067 | 747.0 / 1006.0 | 797.0 / 1078.0 | 39.6 / 167.7 | 206.5 |
| 5 Hz | 20.002 | 529.0 / 940.0 | 576.0 / 976.0 | 35.1 / 126.9 | 226.3 |

Only the common interior sequence range counts toward pairing totals. The initial samples were already visible at the start of scanning. The end excludes sequences beyond the last ID reached by both windows at the final poll.

| Rate | Sequence range | Seen on both | Main only | Quick only | Seen on neither | Scans | Mean / longest scan interval |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 Hz | 7–25 | 19 / 19 | 0 | 0 | 0 | 1504 | 13.3 / 211.1 |
| 2 Hz | 10–128 | 115 / 119 | 0 | 0 | 4 | 4300 | 14.0 / 271.8 |
| 5 Hz | 22–120 | 43 / 99 | 0 | 0 | 56 | 1368 | 14.6 / 311.9 |

Every observed ID in those ranges appeared on both surfaces. For all 177 pairs, each window’s first visible frame implied the same acquisition time to within 1 ms. All 7172 scans returned readable markers.

**Display timing still varies.** At 1 Hz the observer saw Quick first for all 19 pairs. At 2 and 5 Hz it saw Main first for every pair. This change in paint order matters when comparing median skew across runs. At 5 Hz, only 43 of 99 interior IDs were visible to the observer on both surfaces. A slow renderer can combine several updates into one displayed frame. Polling gaps can also miss short-lived frames. This run verifies shared samples but does not establish simultaneous presentation or sustained 5 Hz rendering on the guest.
