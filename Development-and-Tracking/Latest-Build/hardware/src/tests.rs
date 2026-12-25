use super::*;
use fa617nt_execution::Outcome::*;
use fa617nt_telemetry::{DGPU, IGPU};
const FAN: &str = "/sys/devices/platform/asus-nb-wmi/hwmon/hwmon2";
const CAP: &str = "/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon4/power1_cap";
const CURVE: &str =
    "Custom · 0°C 0%, 1°C 1%, 20°C 20%, 45°C 34%, 55°C 50%, 65°C 71%, 80°C 100%, 100°C 100%";
fn apply(fields: &[&str]) -> Request {
    parse_args(
        &std::iter::once("apply")
            .chain(fields.iter().copied())
            .map(str::to_owned)
            .collect::<Vec<_>>(),
    )
    .unwrap()
}
fn successful(r: &Report, n: usize) {
    assert_eq!(r.items.len(), n);
    assert!(r.items.iter().all(|i| i.outcome == Applied), "{r:?}");
}

#[test]
fn explicit_cpu_policy_edits_leave_smt_and_other_cores_alone() {
    let mut m = Mock::default();
    m.files.insert(format!("{CPU}/online"), "0,2-3".into());
    let r = m.execute(apply(&["boost=Off", "epp=Custom 0"]));
    successful(&r, 2);
    assert_eq!(m.writes.len(), 6);
    assert!(
        m.writes
            .iter()
            .all(|(p, v)| !p.contains("/cpu1/") && p.contains("/cpufreq/") && v == "0")
    );
    m.writes.clear();
    let r = m.execute(apply(&["smt=Off"]));
    successful(&r, 1);
    assert_eq!(m.writes, [(format!("{CPU}/smt/control"), "off".into())]);
    let r = m.execute(apply(&["governor=performance", "epp=power"]));
    assert_eq!(r.summary(), "1 applied · 1 skipped");
    m.writes.clear();
    let r = m.execute(apply(&["governor=powersave", "epp=power"]));
    successful(&r, 2);
    assert!(
        m.writes[..3]
            .iter()
            .all(|(p, _)| p.ends_with("/scaling_governor"))
    );
}
#[test]
fn partial_cpu_failure_retries_only_unmatched_cores() {
    let mut m = Mock::default();
    m.fail_next(&format!("{CPU}/cpu10/cpufreq/boost"));
    let r = m.execute(apply(&["boost=Off"]));
    assert_eq!(r.items[0].outcome, Failed);
    assert_eq!(m.writes.len(), 3);
    successful(&m.execute(r.retry(None).unwrap()), 1);
    assert_eq!(m.writes.len(), 17);
    assert_eq!(
        m.writes
            .iter()
            .filter(|(p, _)| p.contains("/cpu0/"))
            .count(),
        1
    );
}
#[test]
fn frequencies_check_each_range_and_order_crossing_limits_in_khz() {
    let mut m = Mock::default();
    m.files.insert(format!("{CPU}/online"), "0".into());
    successful(&m.execute(apply(&["ceiling=1800"])), 1);
    successful(&m.execute(apply(&["floor=2100", "ceiling=3200"])), 2);
    assert_eq!(
        m.writes[1],
        (
            format!("{CPU}/cpu0/cpufreq/scaling_max_freq"),
            "3200000".into()
        )
    );
    assert_eq!(m.writes[2].1, "2100000");
    m.writes.clear();
    for limit in [
        "floor=3201",
        "ceiling=4751",
        "floor=-1",
        "ceiling=4294967296",
    ] {
        assert_eq!(m.execute(apply(&[limit])).items[0].outcome, Skipped);
    }
    assert!(m.writes.is_empty());
}
#[test]
fn cap_is_checked_in_exact_microwatts_and_is_target_specific() {
    let mut m = Mock::default();
    m.files.insert(format!("{CAP}_min"), "99000001".into());
    m.files.insert(format!("{CAP}_max"), "113999999".into());
    let r = m.execute(apply(&["rx-cap=114", "igpu-mode=high", "rx-mode=low"]));
    assert_eq!(r.summary(), "2 applied · 1 skipped");
    assert_eq!(m.writes.len(), 2);
    assert_eq!(
        m.writes[0].0,
        format!("{IGPU}/power_dpm_force_performance_level")
    );
    assert_eq!(
        m.writes[1].0,
        format!("{DGPU}/power_dpm_force_performance_level")
    );
    m.files.insert(format!("{CAP}_max"), "126000000".into());
    successful(&m.execute(r.retry(None).unwrap()), 1);
    assert_eq!(m.writes.last().unwrap(), &(CAP.into(), "114000000".into()));
    m.ignore_next(CAP);
    let r = m.execute(apply(&["rx-cap=122"]));
    assert_eq!(r.items[0].outcome, Mismatch);
    m.files.remove(&format!("{CAP}_min"));
    m.writes.clear();
    assert_eq!(m.execute(r.retry(None).unwrap()).items[0].outcome, Skipped);
    assert!(m.writes.is_empty());
    m.files
        .insert(format!("{DGPU}/power/runtime_status"), "suspended".into());
    let r = m.execute(apply(&["rx-cap=100", "rx-mode=auto", "igpu-mode=auto"]));
    assert_eq!(r.summary(), "1 applied · 2 skipped");
    assert!(m.writes.iter().all(|(k, _)| k.starts_with(IGPU)));
}

#[derive(Default)]
struct Race {
    m: Mock,
    reads: Vec<String>,
    lose_readback: bool,
    cap_changed: bool,
    table_changed: bool,
    other_changed: bool,
    write_only: bool,
}
impl Io for Race {
    fn read(&mut self, path: &str) -> Result<String> {
        let previous = self.reads.iter().filter(|s| s.as_str() == path).count();
        self.reads.push(path.into());
        if self.lose_readback && self.m.writes.iter().any(|(p, _)| p == path) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if self.cap_changed && path == format!("{CAP}_max") && previous > 0 {
            return Ok("99999999".into());
        }
        if self.table_changed
            && path.ends_with("throttle_thermal_policy")
            && self.m.writes.len() >= 4
        {
            return Ok("1".into());
        }
        if self.other_changed && path.ends_with("pwm2_auto_point1_pwm") && !self.m.writes.is_empty()
        {
            return Ok("31".into());
        }
        if self.write_only && path.ends_with("kbd_rgb_mode") {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.m.read(path)
    }
    fn write(&mut self, path: &str, v: &str) -> Result<()> {
        self.m.write(path, v)
    }
    fn list(&mut self, path: &str) -> Result<Vec<String>> {
        self.m.list(path)
    }
    fn ryzen(&mut self, arg: &str) -> Result<String> {
        self.m.ryzen(arg)
    }
    fn pmf(&mut self) -> Result<f64> {
        self.m.pmf()
    }
}
#[test]
fn endpoint_and_label_checks_happen_again_at_commit() {
    let mut r = Race {
        cap_changed: true,
        ..Default::default()
    };
    let report = execute(&mut r, apply(&["rx-cap=103"]));
    assert_eq!(report.items[0].outcome, Skipped);
    assert!(
        r.reads
            .ends_with(&[format!("{CAP}_min"), format!("{CAP}_max")])
    );
    assert!(r.m.writes.is_empty());
    r.m.files
        .insert(format!("{DGPU}/hwmon/hwmon4/power1_label"), "other".into());
    assert_eq!(
        r.m.execute(apply(&["rx-cap=100"])).items[0].outcome,
        Skipped
    );
    assert!(r.m.writes.is_empty());
}
#[test]
fn only_target_curve_changes_and_enable_is_last() {
    let mut m = Mock::default();
    successful(&m.execute(apply(&[&format!("cpu-fan={CURVE}")])), 1);
    assert_eq!(m.writes.len(), 17);
    assert_eq!(
        m.writes[1],
        (format!("{FAN}/pwm1_auto_point1_pwm"), "0".into())
    );
    assert_eq!(m.writes[7].1, "87");
    assert_eq!(m.writes[15].1, "255");
    assert_eq!(m.writes[16], (format!("{FAN}/pwm1_enable"), "1".into()));
    m.writes.clear();
    successful(&m.execute(apply(&["gpu-fan=Auto"])), 1);
    assert_eq!(m.writes, [(format!("{FAN}/pwm2_enable"), "2".into())]);
}
#[test]
fn changing_tables_stops_staging_and_unrelated_power_changes_are_reported() {
    let mut r = Race {
        table_changed: true,
        ..Default::default()
    };
    let report = execute(&mut r, apply(&[&format!("cpu-fan={CURVE}")]));
    assert_eq!(report.items[0].outcome, Failed);
    assert_eq!(r.m.writes.len(), 4);
    assert!(r.m.writes.iter().all(|(p, _)| !p.ends_with("_enable")));
    let mut r = Race {
        other_changed: true,
        ..Default::default()
    };
    let report = execute(&mut r, apply(&["cpu-fan=Auto"]));
    assert_eq!(report.items[0].outcome, Mismatch);
    let mut r = Race::default();
    r.m.files
        .insert(format!("{DGPU}/power/runtime_status"), "suspended".into());
    successful(&execute(&mut r, apply(&["cpu-fan=Auto"])), 1);
    assert!(
        !r.reads
            .iter()
            .any(|k| k.starts_with(&format!("{DGPU}/hwmon")))
    );
}
#[test]
fn failed_cooling_skips_only_the_dependent_increase() {
    let mut m = Mock::default();
    m.fail_next(&format!("{FAN}/pwm2_enable"));
    let report = m.execute(apply(&[
        "gpu-fan=Auto",
        "rx-cap=120",
        "igpu-mode=high",
        "prochot-deassertion-ramp=5",
    ]));
    assert_eq!(
        report.summary(),
        "1 applied · 1 skipped · 1 failed · 1 unverified"
    );
    m.writes.clear();
    successful(&m.execute(report.retry(None).unwrap()), 2);
    assert_eq!(m.writes.len(), 2);
    assert_eq!(m.writes[1].0, CAP);
}
#[test]
fn temporary_lighting_brightness_and_panel_verify_independently() {
    let mut r = Race {
        write_only: true,
        ..Default::default()
    };
    let rep = execute(
        &mut r,
        apply(&["brightness=Off", "effect=Breathing", "speed=Medium"]),
    );
    assert_eq!(rep.summary(), "1 applied · 2 unverified");
    assert!(rep.retry(None).is_none());
    assert_eq!(
        r.m.writes[1],
        (format!("{KEYBOARD}/kbd_rgb_mode"), "0 1 0 0 0 1".into())
    );
    r.m.files
        .insert(format!("{KEYBOARD}/max_brightness"), "2".into());
    assert_eq!(
        r.m.execute(apply(&["brightness=High"])).items[0].outcome,
        Skipped
    );
    r.m.ignore_next(&format!("{ASUS}/panel_od"));
    let report = r.m.execute(Request::Panel(true));
    assert_eq!(report.items[0].outcome, Mismatch);
    successful(&r.m.execute(report.retry(None).unwrap()), 1);
}
#[test]
fn os_mode_is_a_one_shot_and_profiles_cannot_change_firmware() {
    let mut m = Mock::default();
    let report = m.execute(Request::PowerMode("power-saver".into()));
    assert_eq!(report.items[0].outcome, Unverified);
    assert_eq!(report.items[0].value, "");
    assert!(report.retry(None).is_none());
    m.writes.clear();
    for k in [
        "SAG",
        "GPU Mode",
        "dgpu_disable",
        "gpu_mux_mode",
        "OS power mode",
        "Panel Overdrive",
    ] {
        assert_eq!(
            m.execute(Request::Profile(vec![(k.into(), "1".into())]))
                .items[0]
                .outcome,
            Skipped
        );
    }
    assert!(m.writes.is_empty());
}

#[test]
fn wrong_gpu_driver_blocks_only_the_affected_mode() {
    let mut m = Mock::default();
    m.files
        .insert(format!("{IGPU}/hwmon/hwmon3/name"), "other".into());
    m.files.remove(&format!("{CAP}_min"));
    let r = m.execute(apply(&["igpu-mode=low", "rx-mode=high"]));
    assert_eq!(r.summary(), "1 applied · 1 skipped");
    assert_eq!(m.writes.len(), 1);
    assert!(m.writes[0].0.starts_with(DGPU));
}

#[test]
fn isolated_file_mirror_exercises_path_resolution_and_readback() {
    use std::{fs, path::PathBuf};
    struct Mirror(PathBuf);
    impl Mirror {
        fn resolve(&self, raw: &str) -> PathBuf {
            let relative = raw.strip_prefix("/sys/").unwrap();
            assert!(
                std::path::Path::new(relative)
                    .components()
                    .all(|p| matches!(p, std::path::Component::Normal(_)))
            );
            self.0.join(relative)
        }
    }
    impl Io for Mirror {
        fn read(&mut self, path: &str) -> Result<String> {
            Ok(fs::read_to_string(self.resolve(path))?.trim().to_owned())
        }
        fn list(&mut self, path: &str) -> Result<Vec<String>> {
            fs::read_dir(self.resolve(path))?
                .map(|e| Ok(e?.file_name().to_string_lossy().into_owned()))
                .collect()
        }
        fn write(&mut self, path: &str, value: &str) -> Result<()> {
            let p = self.resolve(path);
            assert!(p.is_file());
            fs::write(p, format!("{value}\n"))
        }
    }
    let mut io =
        Mirror(std::env::temp_dir().join(format!("fa617nt-mirror-{}", std::process::id())));
    fs::create_dir(&io.0).unwrap();
    for (key, value) in fa617nt_telemetry::simulated_files(1) {
        if key.starts_with("/sys/") {
            let p = io.resolve(&key);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, value).unwrap();
        }
    }
    let r = execute(
        &mut io,
        apply(&[
            "rx-cap=113",
            "igpu-mode=profile_standard",
            "smt=Off",
            "brightness=Med",
        ]),
    );
    successful(&r, 4);
    assert_eq!(fs::read_to_string(io.resolve(CAP)).unwrap(), "113000000\n");
    assert_eq!(io.read(&format!("{CPU}/smt/control")).unwrap(), "off");
    fs::remove_dir_all(io.0).unwrap();
}

#[test]
fn a_lost_readback_is_neither_a_skipped_write_nor_a_value_mismatch() {
    for field in ["boost=Off", "rx-cap=103", "cpu-fan=Auto", "brightness=High"] {
        let mut dev = Race {
            lose_readback: true,
            ..Default::default()
        };
        let first = execute(&mut dev, apply(&[field]));
        assert_eq!(first.items[0].outcome, Failed, "{first:?}");
        assert!(first.items[0].reason.contains("cannot verify"), "{first:?}");
        assert!(!dev.m.writes.is_empty());
        dev.lose_readback = false;
        successful(&execute(&mut dev, first.retry(None).unwrap()), 1);
    }
}
