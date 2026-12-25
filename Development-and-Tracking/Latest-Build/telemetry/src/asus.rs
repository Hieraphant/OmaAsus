//! Read-only FA617NT platform telemetry and firmware mode sequencing.
use super::{Batch, Scan};

const ASUS: &str = "/sys/devices/platform/asus-nb-wmi";
const HWMON: &str = "/sys/devices/platform/asus-nb-wmi/hwmon";
const HWMON_PATTERN: &str = "/sys/devices/platform/asus-nb-wmi/hwmon/hwmon*";
const KEYBOARD: &str = "/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight";
const EFIVARS: &str = "/sys/firmware/efi/efivars";
const SAG_PREFIX: &str = "AsusAmdAaSag-";
const FANS: [(u8, &str, &str); 2] = [(1, "cpu", "CPU"), (2, "gpu", "GPU")];

fn numbered(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn bounded(scan: &Scan, path: &str, max: u64) -> Result<f64, String> {
    let n = scan.integer(path)?;
    if n > max {
        return Err(format!("Expected 0–{max}, read {n}"));
    }
    Ok(n as f64)
}

/// ASUS firmware modes in (dgpu_disable, gpu_mux_mode) order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuMode {
    Integrated,
    Hybrid,
    Ultimate,
}

/// One proposed firmware change. No device operations are performed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuStep {
    pub target: GpuMode,
    pub restart_required: bool,
}

impl GpuMode {
    pub const ALL: [Self; 3] = [Self::Integrated, Self::Hybrid, Self::Ultimate];

    pub fn pair(self) -> (u64, u64) {
        match self {
            Self::Integrated => (1, 1),
            Self::Hybrid => (0, 1),
            Self::Ultimate => (0, 0),
        }
    }

    pub fn from_pair(dgpu_disable: u64, gpu_mux_mode: u64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.pair() == (dgpu_disable, gpu_mux_mode))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Integrated => "Integrated",
            Self::Hybrid => "Hybrid",
            Self::Ultimate => "Ultimate",
        }
    }

    /// Start from a freshly confirmed pair. Change only one firmware value
    /// per step, passing through Hybrid between Integrated and Ultimate.
    pub fn next_step(self, destination: Self) -> Option<GpuStep> {
        if self == destination {
            return None;
        }
        let target = if self == Self::Hybrid {
            destination
        } else {
            Self::Hybrid
        };
        Some(GpuStep {
            target,
            restart_required: self.pair().1 != target.pair().1,
        })
    }
}

impl GpuStep {
    /// Require fresh readback after the change (after reboot if required)
    /// before planning another step. Stop on a missing or mismatched pair.
    pub fn verify(self, readback: Option<GpuMode>) -> Result<GpuMode, &'static str> {
        match readback {
            Some(mode) if mode == self.target => Ok(mode),
            Some(_) => Err("Unexpected GPU Mode"),
            None => Err("Unknown GPU Mode"),
        }
    }
}

fn gpu_mode(scan: &Scan) -> Result<GpuMode, String> {
    // Attempt both reads in this poll even if either value is unavailable.
    let disabled = scan.integer(&format!("{ASUS}/dgpu_disable"));
    let mux = scan.integer(&format!("{ASUS}/gpu_mux_mode"));
    let disabled = disabled.map_err(|e| format!("dgpu_disable: {e}"))?;
    let mux = mux.map_err(|e| format!("gpu_mux_mode: {e}"))?;
    GpuMode::from_pair(disabled, mux)
        .ok_or_else(|| format!("Unrecognized GPU firmware pair ({disabled}, {mux})"))
}

fn smart_access_graphics(scan: &Scan) -> Result<String, String> {
    let mut vars = scan.list(EFIVARS)?.into_iter().filter(|file| {
        file.strip_prefix(SAG_PREFIX)
            .is_some_and(|suffix| !suffix.is_empty())
    });
    let file = vars.next().ok_or("Missing SAG variable")?;
    if vars.next().is_some() {
        return Err("Ambiguous SAG variables".into());
    }
    // efivarfs prepends four attribute bytes to the value.
    match scan.bytes(&format!("{EFIVARS}/{file}"))?.get(4) {
        Some(0) => Ok("Off".into()),
        Some(1) => Ok("On".into()),
        Some(_) => Err("Invalid SAG value".into()),
        None => Err("Truncated SAG variable".into()),
    }
}

// ASUS exposes the tachometers and the firmware tables on separate hwmon
// children. Resolve each channel by evidence in this scan, never by enumeration.
pub(super) fn unresolved_fan_source(source: &str) -> bool {
    // Diagnostics retain the search pattern only when provider selection
    // failed. An individual input failure keeps the resolved hwmon path.
    source.starts_with(HWMON_PATTERN)
}

fn provider(scan: &Scan, matches: impl Fn(&str) -> bool) -> Result<String, String> {
    let mut matches = scan
        .list(HWMON)?
        .into_iter()
        .filter(|dir| numbered(dir, "hwmon"))
        .map(|dir| format!("{HWMON}/{dir}"))
        .filter(|dir| matches(dir));
    let dir = matches.next().ok_or("ASUS fan source unavailable")?;
    if matches.next().is_some() {
        return Err("Ambiguous ASUS fan sources".into());
    }
    Ok(dir)
}

pub(super) fn fans(scan: &Scan, out: &mut Batch) {
    for (index, key, name) in FANS {
        let label = format!("{key}_fan");
        let dir = provider(scan, |dir| {
            scan.read(&format!("{dir}/fan{index}_label"))
                .is_ok_and(|s| s == label)
        });
        let path = format!(
            "{}/fan{index}_input",
            dir.as_deref().unwrap_or(HWMON_PATTERN)
        );
        let rpm = dir.and_then(|_| scan.integer(&path)).map(|n| n as f64);
        out.number(
            &format!("fan.{key}.rpm"),
            &format!("{name} fan"),
            &path,
            "rpm",
            rpm,
        );
    }
}

pub(super) fn cooling(scan: &Scan, out: &mut Batch) {
    let path = format!("{ASUS}/throttle_thermal_policy");
    let table = scan.integer(&path).and_then(|n| match n {
        0 => Ok("Balanced".into()),
        1 => Ok("Turbo".into()),
        2 => Ok("Silent".into()),
        _ => Err(format!("Unknown ASUS fan table {n}")),
    });
    out.text("fan.table", "Active firmware table", &path, table);

    for (index, key, name) in FANS {
        let prefix = format!("pwm{index}_auto_point");
        let mode = format!("pwm{index}_enable");
        let dir = provider(scan, |dir| {
            let Ok(files) = scan.list(dir) else {
                return false;
            };
            // A tachometer may have an unrelated pwmN_enable but no points.
            let driver = scan.read(&format!("{dir}/name"));
            files.iter().any(|file| file.starts_with(&prefix))
                || (files.contains(&mode) && driver.as_deref() == Ok("asus_custom_fan_curve"))
        });
        let path = |file: &str| format!("{}/{file}", dir.as_deref().unwrap_or(HWMON_PATTERN));
        let read = |file: &str, max| {
            dir.as_ref()
                .map_err(|e| e.clone())
                .and_then(|_| bounded(scan, file, max))
        };
        let mode = path(&mode);
        let state = read(&mode, 3).and_then(|n| match n as u8 {
            1 => Ok("Custom (1)".into()),
            2 => Ok("Auto (2)".into()),
            3 => Ok("Reset (3)".into()),
            _ => Err("Unknown ASUS fan mode".into()),
        });
        out.text(
            &format!("fan.{key}.mode"),
            &format!("{name} fan mode"),
            &mode,
            state,
        );
        for point in 1..=8 {
            let id = format!("fan.{key}.point{point}");
            let label = format!("{name} point {point}");
            let temp = path(&format!("{prefix}{point}_temp"));
            let pwm = path(&format!("{prefix}{point}_pwm"));
            out.number(
                &format!("{id}.temp"),
                &format!("{label} threshold"),
                &temp,
                "°C",
                read(&temp, 100),
            );
            out.number(
                &format!("{id}.duty"),
                &format!("{label} duty"),
                &pwm,
                "%",
                read(&pwm, 255).map(|raw| raw * 100.0 / 255.0),
            );
        }
    }
}

fn keyboard(scan: &Scan, out: &mut Batch) {
    let max_path = format!("{KEYBOARD}/max_brightness");
    let max = scan.integer(&max_path);
    let path = format!("{KEYBOARD}/brightness");
    let brightness = scan.integer(&path).and_then(|value| {
        if let Ok(limit) = &max
            && value > *limit
        {
            return Err(format!("Brightness {value} exceeds device maximum {limit}"));
        }
        Ok(value as f64)
    });
    out.number(
        "keyboard.brightness",
        "Keyboard brightness",
        &path,
        "",
        brightness,
    );
    out.number(
        "keyboard.max_brightness",
        "Maximum brightness",
        &max_path,
        "",
        max.map(|n| n as f64),
    );
    // Some firmware exposes this as a write-only command. Keep brightness
    // independent and never substitute a requested or saved effect.
    let path = format!("{KEYBOARD}/kbd_rgb_mode");
    let payload = scan.read(&path).and_then(|s| {
        let fields: Vec<_> = s.split_whitespace().collect();
        match fields.as_slice() {
            [persist, effect, "0", "0", "0", speed] => {
                Ok([*persist, *effect, *speed].map(str::parse::<u8>))
            }
            _ => Err("Unrecognized ASUS keyboard readback".to_string()),
        }
    });
    for (i, key, label, valid) in [
        (0, "persistence", "Effect persistence", &[0u8, 1][..]),
        (1, "effect", "Effect", &[0, 1, 10][..]),
        (2, "speed", "Speed", &[0, 1, 2][..]),
    ] {
        let value = payload.as_ref().map_err(|s| s.clone()).and_then(|fields| {
            fields[i]
                .as_ref()
                .ok()
                .filter(|n| valid.contains(n))
                .map(|&n| f64::from(n))
                .ok_or_else(|| format!("Unknown keyboard {key}"))
        });
        out.number(&format!("keyboard.{key}"), label, &path, "", value);
    }
}

pub(super) fn platform(scan: &Scan, out: &mut Batch) {
    out.text(
        "asus.gpu_mode",
        "GPU Mode",
        &format!("{ASUS}/{{dgpu_disable,gpu_mux_mode}}"),
        gpu_mode(scan).map(|mode| mode.label().to_owned()),
    );
    out.text(
        "asus.sag",
        "Smart Access Graphics (BIOS)",
        &format!("{EFIVARS}/{SAG_PREFIX}* · byte offset 4"),
        smart_access_graphics(scan),
    );
    let path = format!("{ASUS}/panel_od");
    out.number(
        "asus.panel_od",
        "Panel Overdrive",
        &path,
        "",
        bounded(scan, &path, 1),
    );
    keyboard(scan, out);
}

#[cfg(test)]
mod tests {
    use super::super::Value;
    use super::*;

    fn expect(out: &Batch, key: &str, n: f64) {
        assert_eq!(out.get(key).unwrap().value, Ok(Value::Number(n)), "{key}");
    }

    #[test]
    fn fan_identity_and_zero_are_independent_of_curve_mode() {
        let scan = Scan::fixture(&[
            (&format!("{HWMON}/hwmon38/fan1_label"), "cpu_fan"),
            (&format!("{HWMON}/hwmon38/fan1_input"), "0"),
            (&format!("{HWMON}/hwmon38/fan2_label"), "gpu_fan"),
            (&format!("{HWMON}/hwmon38/fan2_input"), "3150"),
            (&format!("{HWMON}/hwmon38/pwm1_enable"), "1"),
            (&format!("{HWMON}/hwmon7/name"), "asus_custom_fan_curve"),
            (&format!("{HWMON}/hwmon7/pwm1_enable"), "2"),
            (&format!("{HWMON}/hwmon7/pwm1_auto_point1_pwm"), "0"),
            (&format!("{HWMON}/hwmon7/pwm1_auto_point2_pwm"), "256"),
            (&format!("{HWMON}/hwmon7/pwm2_auto_point8_pwm"), "255"),
            (&format!("{HWMON}/hwmon7/pwm2_auto_point8_temp"), "97"),
            (&format!("{ASUS}/throttle_thermal_policy"), "1"),
        ]);
        let mut out = Batch::default();
        fans(&scan, &mut out);
        cooling(&scan, &mut out);
        expect(&out, "fan.cpu.rpm", 0.0);
        expect(&out, "fan.gpu.rpm", 3150.0);
        expect(&out, "fan.cpu.point1.duty", 0.0);
        expect(&out, "fan.gpu.point8.duty", 100.0);
        expect(&out, "fan.gpu.point8.temp", 97.0);
        assert!(out.get("fan.cpu.point2.duty").unwrap().value.is_err());
        assert_eq!(
            out.get("fan.cpu.mode").unwrap().value,
            Ok(Value::Text("Auto (2)".into()))
        );
        assert_eq!(
            out.get("fan.table").unwrap().value,
            Ok(Value::Text("Turbo".into()))
        );
    }

    #[test]
    fn duplicate_or_swapped_tachometers_are_not_guessed() {
        let scan = Scan::fixture(&[
            (&format!("{HWMON}/hwmon4/fan1_label"), "cpu_fan"),
            (&format!("{HWMON}/hwmon4/fan1_input"), "100"),
            (&format!("{HWMON}/hwmon9/fan1_label"), "cpu_fan"),
            (&format!("{HWMON}/hwmon9/fan1_input"), "150"),
            (&format!("{HWMON}/hwmon4/fan2_label"), "cpu_fan"),
            (&format!("{HWMON}/hwmon4/fan2_input"), "200"),
        ]);
        let mut out = Batch::default();
        fans(&scan, &mut out);
        for key in ["fan.cpu.rpm", "fan.gpu.rpm"] {
            assert!(out.get(key).unwrap().value.is_err());
        }
    }

    const SAG: &str = "/sys/firmware/efi/efivars/AsusAmdAaSag-00000000-0000-0000-0000-000000000001";

    #[test]
    fn gpu_mode_reads_the_pair_each_poll_independently_of_sag() {
        let disabled = format!("{ASUS}/dgpu_disable");
        let mux = format!("{ASUS}/gpu_mux_mode");
        for (d, m, expected) in [
            ("1", "1", Some("Integrated")),
            ("0", "1", Some("Hybrid")),
            ("0", "0", Some("Ultimate")),
            ("1", "0", None),
            ("0", "2", None),
            ("2", "1", None),
            ("x", "0", None),
        ] {
            for (bytes, status) in [
                ("\x01\0\0\0\0\x01", Some("Off")),
                ("\0\0\0\0\x01\0", Some("On")),
                ("\x07\0\0\0\x02", None),
                ("\x07\0\0\0", None),
            ] {
                let scan = Scan::fixture(&[(&disabled, d), (&mux, m), (SAG, bytes)]);
                let mut out = Batch::default();
                platform(&scan, &mut out);
                for (key, value) in [("asus.gpu_mode", expected), ("asus.sag", status)] {
                    assert_eq!(
                        out.get(key).unwrap().value.as_ref().ok().cloned(),
                        value.map(|s| Value::Text(s.into()))
                    );
                }
                for path in [&disabled[..], &mux[..], SAG] {
                    assert_eq!(scan.calls(path), 1);
                }
            }
        }
        for present in [&disabled, &mux] {
            let scan = Scan::fixture(&[(present, "1")]);
            assert!(gpu_mode(&scan).is_err());
            assert_eq!(scan.calls(&disabled), 1);
            assert_eq!(scan.calls(&mux), 1);
        }
    }

    #[test]
    fn missing_and_ambiguous_sag_are_never_guessed() {
        assert!(smart_access_graphics(&Scan::fixture(&[])).is_err());
        let second = format!("{EFIVARS}/{SAG_PREFIX}00000000-0000-0000-0000-000000000002");
        let scan = Scan::fixture(&[(SAG, "\x07\0\0\0\x01"), (&second, "\x07\0\0\0\0")]);
        assert!(smart_access_graphics(&scan).is_err());
        assert_eq!(scan.calls(SAG), 0);
        assert_eq!(scan.calls(&second), 0);
    }

    #[test]
    fn transitions_verify_hybrid_and_require_restart_only_for_mux_changes() {
        use GpuMode::*;
        for source in [Integrated, Hybrid, Ultimate] {
            assert_eq!(source.next_step(source), None);
        }
        for (from, to, expected) in [
            (Integrated, Hybrid, vec![(Hybrid, false)]),
            (Hybrid, Integrated, vec![(Integrated, false)]),
            (Hybrid, Ultimate, vec![(Ultimate, true)]),
            (Ultimate, Hybrid, vec![(Hybrid, true)]),
            (
                Ultimate,
                Integrated,
                vec![(Hybrid, true), (Integrated, false)],
            ),
            (
                Integrated,
                Ultimate,
                vec![(Hybrid, false), (Ultimate, true)],
            ),
        ] {
            let mut confirmed = from;
            for (mode, restart) in expected {
                let step = confirmed.next_step(to).unwrap();
                assert_eq!(step.target, mode);
                assert_eq!(step.restart_required, restart);
                assert!(step.verify(None).is_err());
                assert!(step.verify(Some(confirmed)).is_err());
                let (d, m) = mode.pair();
                confirmed = step.verify(GpuMode::from_pair(d, m)).unwrap();
            }
            assert_eq!(confirmed, to);
        }
    }

    #[test]
    fn keyboard_brightness_uses_the_reported_maximum() {
        let max = format!("{KEYBOARD}/max_brightness");
        let current = format!("{KEYBOARD}/brightness");
        let mut out = Batch::default();
        keyboard(&Scan::fixture(&[(&max, "2"), (&current, "3")]), &mut out);
        expect(&out, "keyboard.max_brightness", 2.0);
        assert!(out.get("keyboard.brightness").unwrap().value.is_err());
    }

    #[test]
    fn platform_bits_and_keyboard_values_fail_independently() {
        let mut out = Batch::default();
        let scan = Scan::fixture(&[
            (&format!("{ASUS}/gpu_mux_mode"), "0"),
            (&format!("{ASUS}/dgpu_disable"), "1"),
            (&format!("{ASUS}/panel_od"), "2"),
            (&format!("{KEYBOARD}/brightness"), "0"),
            (&format!("{KEYBOARD}/max_brightness"), "3"),
            (&format!("{KEYBOARD}/kbd_rgb_mode"), "0 10 0 0 0 2"),
        ]);
        platform(&scan, &mut out);
        assert!(out.get("asus.gpu_mode").unwrap().value.is_err());
        assert!(out.get("asus.panel_od").unwrap().value.is_err());
        expect(&out, "keyboard.brightness", 0.0);
        expect(&out, "keyboard.effect", 10.0);
        expect(&out, "keyboard.speed", 2.0);
        let mut out = Batch::default();
        platform(
            &Scan::fixture(&[(&format!("{KEYBOARD}/brightness"), "1")]),
            &mut out,
        );
        expect(&out, "keyboard.brightness", 1.0);
        assert!(out.get("keyboard.effect").unwrap().value.is_err());
        assert!(out.get("keyboard.speed").unwrap().value.is_err());
    }
}
