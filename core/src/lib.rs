//! Synthetic telemetry for the Qt harness. Both windows consume the same sample.

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimSettings {
    pub hz: i32,
    pub brightness: i32,
    pub profile: i32,
    pub interval_ms: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimSample {
    pub cpu_c: i32,
    pub igpu_c: i32,
    pub dgpu_c: i32,
    pub cpu_load: i32,
    pub dgpu_load: i32,
    pub cpu_rpm: i32,
    pub gpu_rpm: i32,
    pub package_w: i32,
    pub dgpu_w: i32,
}

#[no_mangle]
pub extern "C" fn sim_settings(hz: i32, brightness: i32, profile: i32) -> SimSettings {
    let hz = if (1..=5).contains(&hz) { hz } else { 2 };
    SimSettings {
        hz,
        brightness: brightness.clamp(0, 3),
        profile: if (0..=2).contains(&profile) {
            profile
        } else {
            0
        },
        interval_ms: 1000 / hz,
    }
}

/// A repeating triangle, scaled to 0–100. Reducing time first keeps even
/// the largest input timestamp safe to offset.
fn wave(ms: u64, period: u64, offset: u64) -> i32 {
    let phase = (ms % period + offset) % period;
    (200 * phase.min(period - phase) / period) as i32
}

#[no_mangle]
pub extern "C" fn sim_sample(elapsed_ms: u64) -> SimSample {
    // Time drives the simulation so changing the sample rate never speeds it up.
    let cpu = wave(elapsed_ms, 27_000, 6_000);
    let rx = wave(elapsed_ms, 34_000, 3_000);
    let burst = wave(elapsed_ms, 7_000, 2_000);
    SimSample {
        cpu_c: 42 + cpu / 4 + burst / 20,
        igpu_c: 36 + cpu / 7,
        dgpu_c: 40 + rx / 3,
        cpu_load: 7 + cpu / 2 + burst / 4,
        dgpu_load: 2 + rx * 4 / 5,
        cpu_rpm: 2100 + cpu * 19,
        gpu_rpm: 1800 + rx * 25,
        package_w: 9 + cpu / 3 + burst / 10,
        dgpu_w: 4 + rx * 9 / 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_settings_are_independent() {
        for hz in 1..=5 {
            for brightness in 0..=3 {
                for profile in 0..=2 {
                    let s = sim_settings(hz, brightness, profile);
                    assert_eq!((s.hz, s.brightness, s.profile), (hz, brightness, profile));
                    assert_eq!(s.interval_ms, [1000, 500, 333, 250, 200][hz as usize - 1]);
                }
            }
        }
    }

    #[test]
    fn invalid_settings_stay_in_range() {
        assert_eq!(sim_settings(0, -1, -1), sim_settings(2, 0, 0));
        assert_eq!(sim_settings(6, 4, 3), sim_settings(2, 3, 0));
    }

    #[test]
    fn samples_depend_only_on_elapsed_time() {
        let first = sim_sample(0);
        assert_ne!(first, sim_sample(500));
        assert_eq!(first, sim_sample(0));
        for ms in (0..100_000).step_by(100).chain([u64::MAX]) {
            let sample = sim_sample(ms);
            assert!((0..=100).contains(&sample.cpu_load));
            assert!((0..=100).contains(&sample.dgpu_load));
            assert!(sample.cpu_rpm > 0 && sample.gpu_rpm > 0);
        }
    }
}
