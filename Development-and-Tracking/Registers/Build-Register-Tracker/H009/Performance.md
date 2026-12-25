# H009 performance and synchronization

Release executable SHA-256

`bfed4a33b5cca6931f2ba6fb1cbad31da43742c5dcddd5772f73cf2c0cc6ac2f`

The [reproduction guide](Performance-Verification.md) contains the guest scripts, measurement procedures and analysis code. The [measurement log](Measurements.txt) retains the raw sample records. Run `python3 analyse.py Measurements.txt` in the prepared scratch directory to reproduce the statistics. The isolated desktop used QEMU 10.0.13 with three TCG vCPUs and 2560 MiB RAM, Linux 6.12.117, KWin 6.3.6 Wayland on Xvfb with QPainter, and Iced tiny-skia. Main (1100 × 700) and Quick (460 × 510) fit side by side on an 1800 × 1080 virtual display. Software emulation and CPU contention affect timing. These results do not predict performance on the physical laptop.

## Process cost at 2 Hz

The same process ran all four states in the order shown with simulated telemetry and no measurement stripes. The observer sampled CPU ticks and proportional set size (PSS) at scheduled one-second intervals over 60 guest seconds per state. CPU uses 100% for one vCPU. Peaks are the largest recorded intervals or samples. The pointer stayed at the default display center, over the Main package history chart when Main was visible.

| Dashboard visibility | Samples | Seconds | Mean CPU | Peak CPU | Mean PSS | Peak PSS |
|---|---:|---:|---:|---:|---:|---:|
| Main | 60 | 60.002 | 48.17% | 99.05% | 21.60 MiB | 22.12 MiB |
| Both | 60 | 60.007 | 51.23% | 107.00% | 25.47 MiB | 25.76 MiB |
| Hidden | 60 | 60.002 | 9.83% | 128.70% | 20.15 MiB | 20.18 MiB |
| Quick | 60 | 60.002 | 13.25% | 45.36% | 21.47 MiB | 21.52 MiB |

The first Main Dashboard pixels appeared after 3367.4, 578.5, 600.9, 525.9, 468.6 ms across five process launches. **Median 578.5 ms.** The first launch included cold caches. The last polling interval ranged from 11.8 to 19.4 ms.

![Simulated Main and Quick Dashboards during the performance run](Dashboards.png)

## Display timing with both windows visible

Separate runs sampled both windows together in one compositor scan. Displayed latency runs from acquisition to first observed display. Absolute skew compares the first appearances of the same sample ID. All times are guest milliseconds unless marked otherwise. Medians and 95th percentiles use observed samples.

| Page | Rate | Seconds | Main median / p95 | Quick median / p95 | Skew median / p95 | Worst skew |
|---|---|---:|---:|---:|---:|---:|
| Dashboard | 1 Hz | 60.001 | 265.0 / 697.0 | 95.0 / 385.0 | 170.9 / 390.9 | 436.9 |
| Dashboard | 2 Hz | 60.002 | 188.0 / 264.0 | 226.0 / 305.0 | 34.2 / 44.6 | 187.1 |
| Dashboard | 5 Hz | 60.010 | 182.0 / 253.0 | 216.0 / 300.0 | 33.9 / 45.6 | 105.1 |
| Processor | 1 Hz | 60.011 | 146.0 / 196.0 | 94.0 / 136.0 | 49.9 / 80.3 | 120.7 |
| Processor | 2 Hz | 60.011 | 108.0 / 162.0 | 142.0 / 195.0 | 33.5 / 42.5 | 82.5 |
| Processor | 5 Hz | 60.007 | 98.0 / 134.0 | 132.0 / 169.0 | 34.5 / 48.5 | 147.0 |

Only the common interior sequence range counts toward pairing totals. The initial samples were already visible at the start of scanning. The end excludes sequences beyond the last ID reached by both windows at the final poll.

| Page | Rate | Sequence range | Seen on both | Main only | Quick only | Seen on neither | Scans | Mean / longest scan interval |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Dashboard | 1 Hz | 7–65 | 59 / 59 | 0 | 0 | 0 | 4486 | 13.4 / 440.4 |
| Dashboard | 2 Hz | 11–130 | 120 / 120 | 0 | 0 | 0 | 5060 | 11.9 / 146.5 |
| Dashboard | 5 Hz | 26–325 | 300 / 300 | 0 | 0 | 0 | 4999 | 12.0 / 46.0 |
| Processor | 1 Hz | 74–133 | 60 / 60 | 0 | 0 | 0 | 4935 | 12.2 / 273.1 |
| Processor | 2 Hz | 146–265 | 120 / 120 | 0 | 0 | 0 | 5118 | 11.7 / 166.6 |
| Processor | 5 Hz | 368–667 | 300 / 300 | 0 | 0 | 0 | 4973 | 12.1 / 92.3 |

| Page | Rate | Main first | Quick first | Same scan | Different IDs (% of observed time) |
|---|---|---:|---:|---:|---:|
| Dashboard | 1 Hz | 0 | 59 | 0 | 18.66% |
| Dashboard | 2 Hz | 119 | 0 | 1 | 7.07% |
| Dashboard | 5 Hz | 300 | 0 | 0 | 17.44% |
| Processor | 1 Hz | 0 | 60 | 0 | 5.44% |
| Processor | 2 Hz | 119 | 0 | 1 | 6.79% |
| Processor | 5 Hz | 300 | 0 | 0 | 17.83% |

Every ID observed on one surface also appeared on the other within those ranges.

The observer decoded 29,571 scans with 0 invalid scans. On scans showing matching IDs, the encoded acquisition times differed by at most 1 ms. Across the 959 pairs, comparing acquisition times inferred from the first observed latency on each window and the guest monotonic clock gave a maximum difference of 1.014 ms. This comparison combines two clocks and integer-millisecond markers. Two frames counted in the same scan may have reached the display at different times. The final column estimates how long the two IDs differed by carrying each observation forward until the next scan.

A common ID can appear at different times because the compositor presents two independent surfaces. Intermediate IDs can be skipped when rendering lags acquisition or when polling misses short-lived frames.

The following two captures show the timing markers at the top of each client. They were taken after the 5 Hz observation periods.

![Dashboard after the timing run](Dashboard-markers.png)

![Processor after the timing run](Processor-markers.png)

### CPU sampling uncertainty

Absolute guest deadlines kept each 60-second period on schedule. A late wake can produce a long interval followed by a short one. Peak CPU is the largest observed tick rate using the actual elapsed time for each interval. A brief peak can exceed 100% when several threads run together. The sensitivity column includes only intervals that finished within 100 ms of one second. It does not change the reported peak.

| State | Shortest / longest interval (s) | Peak interval number | Peak interval (s) | Highest CPU in 0.9–1.1 s intervals |
|---|---:|---:|---:|---:|
| Main | 0.872 / 1.127 | 14 | 0.999 | 99.05% |
| Both | 0.941 / 1.060 | 42 | 1.000 | 107.00% |
| Hidden | 0.320 / 2.005 | 7 | 0.342 | 43.82% |
| Quick | 0.904 / 1.096 | 14 | 0.970 | 45.36% |

## Same-guest control

The [H008 executable](../H008/Verification.md) ran a short [control trial](H008-control.txt) in the three-vCPU H009 guest. Its SHA-256 was `768ed4079e0325a73e16d9779f0508302c3a9cee99d4b79d8dec50cbe60d2926`. Use the recipe’s `trial` mode on a release build of H008 to replay 10 seconds per page and rate. The H009 runs below lasted 60 seconds. A pair counts when both windows showed the same ID within the observed range. Medians are in milliseconds.

| Page | Rate | H008 pairs | H009 pairs | H008 Main / Quick | H009 Main / Quick | H008 skew | H009 skew |
|---|---|---:|---:|---:|---:|---:|---:|
| Dashboard | 1 Hz | 9 / 9 | 59 / 59 | 524.0 / 568.0 | 265.0 / 95.0 | 34.2 | 170.9 |
| Dashboard | 5 Hz | 25 / 49 | 300 / 300 | 529.0 / 182.0 | 182.0 / 216.0 | 324.9 | 33.9 |
| Processor | 1 Hz | 10 / 10 | 60 / 60 | 287.0 / 330.5 | 146.0 / 94.0 | 35.4 | 49.9 |
| Processor | 5 Hz | 50 / 50 | 300 / 300 | 176.0 / 91.5 | 98.0 / 132.0 | 82.8 | 34.5 |

The [published H008 result](../H008/Performance.md) used two vCPUs and 1536 MiB. Its 465.0 ms median inter-window delay at 1 Hz fell to 34.2 ms in the short three-vCPU control before the H009 changes. Variations in scheduling and paint order make it difficult to isolate a code effect from a single run. The short control still showed delivery loss on Dashboard at 5 Hz. Reanalyse it with `python3 analyse.py --trial H008-control.txt`.
