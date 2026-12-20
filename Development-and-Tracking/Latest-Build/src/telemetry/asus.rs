//! FA617NT ASUS platform and DRM readback. No OS power mode or write interface.
use super::{Batch, DGPU, IGPU, Scan};

const ASUS: &str = "/sys/devices/platform/asus-nb-wmi";
const HWMON: &str = "/sys/devices/platform/asus-nb-wmi/hwmon";
const HWMON_PATTERN: &str = "/sys/devices/platform/asus-nb-wmi/hwmon/hwmon*";
const KEYBOARD: &str = "/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight";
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

pub(super) fn startup(scan: &Scan, out: &mut Batch) {
    let path = format!("{ASUS}/gpu_mux_mode");
    out.number(
        "asus.mux",
        "Startup MUX (0 Ultimate, 1 Hybrid)",
        &path,
        "",
        bounded(scan, &path, 1),
    );
}

// ASUS exposes the tachometers and the firmware tables on separate hwmon
// children. Resolve each channel by evidence in this scan, never by enumeration.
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

// Check *both* devices even if startup MUX or the other connector is unreadable.
// boot_vga, dGPU disable and SAG are not evidence of current display ownership.
fn panel_owner(scan: &Scan) -> Result<String, String> {
    let mut active = Vec::new();
    let mut uncertain = false;
    for (device, name) in [(IGPU, "Radeon 680M"), (DGPU, "RX 7700S")] {
        let drm = format!("{device}/drm");
        let Ok(cards) = scan.list(&drm) else {
            uncertain = true;
            continue;
        };
        for card in cards.iter().filter(|c| numbered(c, "card")) {
            let root = format!("{drm}/{card}");
            let Ok(connectors) = scan.list(&root) else {
                uncertain = true;
                continue;
            };
            let prefix = format!("{card}-eDP-");
            for connector in connectors.iter().filter(|c| numbered(c, &prefix)) {
                let [status, enabled, dpms] = ["status", "enabled", "dpms"]
                    .map(|field| scan.read(&format!("{root}/{connector}/{field}")));
                match (status.as_deref(), enabled.as_deref(), dpms.as_deref()) {
                    (Ok("connected"), Ok("enabled"), Ok("On")) => {
                        let pci = device.rsplit('/').next().unwrap_or(device);
                        active.push(format!("{name} · {pci}"));
                    }
                    (Ok("disconnected"), Ok("disabled"), Ok("Off" | "On"))
                    | (Ok("connected"), Ok("disabled"), Ok("Off")) => {}
                    _ => uncertain = true,
                }
            }
        }
    }
    if uncertain {
        return Err("Unknown panel owner · incomplete or inconsistent eDP readings".into());
    }
    match active.as_slice() {
        [owner] => Ok(owner.clone()),
        [] => Err("Unknown panel owner · no active eDP connector".into()),
        _ => Err("Unknown panel owner · multiple active eDP connectors".into()),
    }
}

fn keyboard(scan: &Scan, out: &mut Batch) {
    for (file, label) in [
        ("brightness", "Keyboard brightness"),
        ("max_brightness", "Maximum brightness"),
    ] {
        let path = format!("{KEYBOARD}/{file}");
        out.number(
            &format!("keyboard.{file}"),
            label,
            &path,
            "",
            bounded(scan, &path, 3),
        );
    }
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
        (
            0,
            "persistence",
            "Effect persistence (0 temporary, 1 saved)",
            &[0u8, 1][..],
        ),
        (
            1,
            "effect",
            "Keyboard effect (0 static, 1 breathing, 10 strobing)",
            &[0, 1, 10][..],
        ),
        (
            2,
            "speed",
            "Keyboard speed (0 slow, 1 medium, 2 fast)",
            &[0, 1, 2][..],
        ),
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
        "asus.panel",
        "Internal panel owner",
        "DRM eDP · status, enabled, dpms",
        panel_owner(scan),
    );
    for (file, key, label) in [
        (
            "dgpu_disable",
            "asus.rx_disabled",
            "RX 7700S (0 enabled, 1 disabled)",
        ),
        ("panel_od", "asus.panel_od", "Panel overdrive (0 off, 1 on)"),
    ] {
        let path = format!("{ASUS}/{file}");
        out.number(key, label, &path, "", bounded(scan, &path, 1));
    }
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

    #[test]
    fn live_panel_route_is_independent_of_mux_and_must_be_unique() {
        let a = format!("{IGPU}/drm/card5/card5-eDP-1");
        let b = format!("{DGPU}/drm/card2/card2-eDP-2");
        for (first, second, expected) in [
            ("enabled", "disabled", Some("Radeon 680M · 0000:78:00.0")),
            ("disabled", "enabled", Some("RX 7700S · 0000:03:00.0")),
            ("enabled", "enabled", None),
            ("disabled", "disabled", None),
            ("enabled", "unknown", None),
        ] {
            let scan = Scan::fixture(&[
                (&format!("{ASUS}/gpu_mux_mode"), "7"),
                (&format!("{IGPU}/boot_vga"), "1"),
                (&format!("{a}/status"), "connected"),
                (&format!("{a}/enabled"), first),
                (
                    &format!("{a}/dpms"),
                    if first == "enabled" { "On" } else { "Off" },
                ),
                (&format!("{b}/status"), "connected"),
                (&format!("{b}/enabled"), second),
                (
                    &format!("{b}/dpms"),
                    if second == "enabled" { "On" } else { "Off" },
                ),
            ]);
            let mut out = Batch::default();
            startup(&scan, &mut out);
            platform(&scan, &mut out);
            assert!(out.get("asus.mux").unwrap().value.is_err());
            assert_eq!(
                out.get("asus.panel").unwrap().value.as_ref().ok().cloned(),
                expected.map(|s| Value::Text(s.into()))
            );
        }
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
        startup(&scan, &mut out);
        platform(&scan, &mut out);
        expect(&out, "asus.mux", 0.0);
        expect(&out, "asus.rx_disabled", 1.0);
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
