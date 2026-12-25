use super::*;
use GpuMode::{Hybrid, Integrated, Ultimate};
use Outcome::*;
use Value::Number as N;

const CAP: &str = "RX 7700S (0000:03:00.0) · Power cap (W)";
const RX: &str = "RX 7700S (0000:03:00.0) · Performance mode";
const IGPU: &str = "Radeon 680M (0000:78:00.0) · Performance mode";
const FAN: &str = "Cooling · GPU fan";
const CURVE: &str =
    "Custom · 0°C 0%, 1°C 1%, 20°C 20%, 45°C 34%, 55°C 50%, 65°C 71%, 80°C 100%, 100°C 100%";
const LEVEL: &str = "Keyboard · Brightness";
const EFFECT: &str = "Keyboard · Effect";
const SPEED: &str = "Keyboard · Speed";
const PPT: &str = "RyzenAdj · PPT fast (W)";
const BEHAVIOR: &str = "RyzenAdj · Performance mode";
const RAMP: &str = "RyzenAdj · PROCHOT recovery (raw)";
const LO: &str = "CPU · Frequency floor (MHz)";
const HI: &str = "CPU · Frequency ceiling (MHz)";
const EPP: &str = "CPU · EPP";
const GOV: &str = "CPU · Governor";
const SMT: &str = "CPU · SMT";
const BOOST: &str = "CPU · Core boost";

fn t(s: &str) -> Value {
    Value::Text(s.into())
}
fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
fn sample() -> Registers {
    let mut fields: Registers = [
        ("rx.identity", t("0000:03:00.0")),
        ("rx.status", t("active")),
        ("rx.mode", t("auto")),
        ("rx.cap", N(100.0)),
        ("rx.cap_min", N(92.000001)),
        ("rx.cap_max", N(120.0)),
        ("rx.power_label", t("PPT")),
        ("igpu.identity", t("0000:78:00.0")),
        ("igpu.status", t("active")),
        ("igpu.mode", t("auto")),
        ("apu.fast.limit", N(100.0)),
        ("apu.fast.value", N(25.0)),
        ("apu.stapm_time", N(1.0)),
        ("apu.skin_apu.limit", N(40.0)),
        ("apu.stt_min", N(145.0)),
        ("fan.table", t("Balanced")),
        ("fan.gpu.mode", t("Auto (2)")),
        ("fan.cpu.mode", t("Custom (1)")),
        ("keyboard.brightness", N(1.0)),
        ("keyboard.max_brightness", N(3.0)),
        ("keyboard.persistence", N(1.0)),
        ("keyboard.effect", N(1.0)),
        ("keyboard.speed", N(1.0)),
        ("asus.gpu_mode", t("Hybrid")),
        ("asus.panel_od", N(0.0)),
        ("cpu.threads", N(2.0)),
        ("cpu.smt", t("on")),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect();
    for id in [0, 2] {
        for (key, v) in [
            ("driver", t("amd-pstate-epp")),
            ("boost", N(0.0)),
            ("governor", t("powersave")),
            ("epp", t("default")),
            ("min", N(501.0)),
            ("max", N(4100.0)),
            ("min_supported", N(400.1)),
            ("max_supported", N(4750.0)),
        ] {
            fields.insert(format!("cpu.core.{id}.{key}"), v);
        }
    }
    for fan in ["cpu", "gpu"] {
        for i in 1..=8 {
            fields.insert(format!("fan.{fan}.point{i}.temp"), N(f64::from(10 * i)));
            fields.insert(format!("fan.{fan}.point{i}.duty"), N(f64::from(10 * i)));
        }
    }
    fields
}
fn status(report: &Report, key: &str) -> Outcome {
    report.items.iter().find(|i| i.key == key).unwrap().outcome
}
fn act(engine: &mut Engine, request: Request) -> Report {
    let mut live = sample();
    live.extend(engine.overlay().clone());
    engine.run(request, live)
}

#[test]
fn manual_actions_cannot_be_saved_or_replayed_through_a_profile() {
    let mut e = Engine::default();
    let r = e.run(
        Request::Profile(pairs(&[
            ("GPU Mode", "Integrated"),
            ("Panel Overdrive", "On"),
            ("OS power mode", "performance"),
            ("asus.sag", "0"),
            (CAP, " "),
        ])),
        sample(),
    );
    assert_eq!(r.summary(), "4 skipped");
    assert_eq!(r.retry(None), None);
    for value in ["power-saver", "balanced", "performance"] {
        let r = e.run(Request::PowerMode(value.into()), sample());
        assert_eq!(r.items[0].outcome, Unverified);
        assert!(r.retry(None).is_none());
    }
    assert!(
        e.run(Request::Profile(Vec::new()), sample())
            .items
            .is_empty()
    );
    assert!(e.overlay().is_empty());
}

#[test]
fn profile_retry_revalidates_changed_bounds_and_current_saved_values() {
    let mut e = Engine::default();
    let original = Request::Profile(pairs(&[
        (CAP, "92"),
        (RX, "high"),
        (BEHAVIOR, "Power saving"),
        (RAMP, "2"),
    ]));
    let first = e.run(original, sample());
    assert_eq!(status(&first, CAP), Skipped);
    assert_eq!(status(&first, RX), Applied);
    assert_eq!(status(&first, RAMP), Unverified);
    assert!(first.retry(Some(&Settings::new())).is_none());
    let saved = pairs(&[(CAP, "115"), (RX, "low"), (LEVEL, "Off")])
        .into_iter()
        .collect();
    let retry = first.retry(Some(&saved)).unwrap();
    assert_eq!(retry, Request::Retry(pairs(&[(CAP, "115")])));
    let mut changed = sample();
    changed.insert("rx.cap_max".into(), N(114.999999));
    let fail = e.run(retry, changed);
    assert_eq!(status(&fail, CAP), Skipped);
    let r = e.run(fail.retry(Some(&saved)).unwrap(), sample());
    assert_eq!(status(&r, CAP), Applied);
    assert_eq!(e.overlay()["rx.cap"], N(115.0));
    assert_eq!(e.overlay()["rx.mode"], t("high"));
    assert!(!e.overlay().contains_key("igpu.mode"));
}

#[test]
fn cap_rejects_invalid_bounds_sleep_and_wrong_pci_without_cross_device_fallback() {
    for (key, value) in [
        ("rx.cap_max", N(92.9)),
        ("rx.cap_min", N(f64::NAN)),
        ("rx.cap_min", N(-1.0)),
        ("rx.power_label", t("VDD")),
        ("rx.status", t("suspended")),
        ("rx.identity", t("0000:78:00.0")),
    ] {
        let mut live = sample();
        live.insert(key.into(), value);
        let mut e = Engine::default();
        let r = e.run(Request::Apply(pairs(&[(CAP, "110"), (IGPU, "low")])), live);
        assert_eq!(status(&r, CAP), Skipped);
        assert_eq!(status(&r, IGPU), Applied);
        assert_eq!(e.overlay().len(), 1);
    }
    for raw in [
        "1e2",
        "100.0",
        "-1",
        "+100",
        "120.01",
        "100 W",
        "18446744073709551616",
    ] {
        let r = Engine::default().run(Request::Apply(pairs(&[(CAP, raw)])), sample());
        assert_eq!(status(&r, CAP), Skipped);
    }
}

#[test]
fn cpu_explicit_fields_only_and_failure_blocks_dependent_epp() {
    let mut e = Engine::default();
    e.inject(Fault::Fail);
    let r = e.run(
        Request::Profile(pairs(&[
            (EPP, "Custom 0"),
            (GOV, "powersave"),
            (BOOST, "On"),
        ])),
        sample(),
    );
    assert_eq!(status(&r, GOV), Failed);
    assert_eq!(status(&r, EPP), Skipped);
    assert_eq!(status(&r, BOOST), Applied);
    assert_eq!(e.overlay().len(), 2);
    let r = act(&mut e, r.retry(None).unwrap());
    assert_eq!(r.summary(), "2 applied");
    assert_eq!(e.overlay()["cpu.core.2.epp"], t("0"));
    assert!(!e.overlay().contains_key("cpu.smt"));
    let r = act(
        &mut e,
        Request::Apply(pairs(&[(EPP, "Custom 256"), (SMT, "Off")])),
    );
    assert_eq!(status(&r, EPP), Skipped);
    assert_eq!(e.overlay()["cpu.smt"], t("off"));
    let r = act(
        &mut e,
        Request::Apply(pairs(&[(EPP, "power"), (GOV, "performance")])),
    );
    assert_eq!(status(&r, EPP), Skipped);
}

#[test]
fn validate_frequency_pair_on_every_policy_before_changing_one() {
    let mut e = Engine::default();
    for fields in [
        vec![(LO, "400")],
        vec![(HI, "500")],
        vec![(LO, "4600"), (HI, "4599")],
        vec![(LO, "400.1")],
    ] {
        let r = e.run(Request::Apply(pairs(&fields)), sample());
        assert!(r.items.iter().all(|i| i.outcome == Skipped));
    }
    let request = Request::Profile(pairs(&[(LO, "4200"), (HI, "4500")]));
    let mut partial = sample();
    partial.remove("cpu.core.2.max");
    assert_eq!(e.run(request.clone(), partial).summary(), "2 skipped");
    assert!(e.overlay().is_empty());
    assert_eq!(e.run(request, sample()).summary(), "2 applied");
    assert_eq!(e.overlay()["cpu.core.2.min"], N(4200.0));
    assert_eq!(e.overlay()["cpu.core.0.max"], N(4500.0));
}

#[test]
fn ryzen_behavior_first_native_precision_and_stt_readback_mismatch() {
    let mut e = Engine::default();
    let time = "RyzenAdj · STAPM time (s)";
    let result = e.run(
        Request::Apply(pairs(&[
            (PPT, "43.001"),
            (time, "4"),
            (RAMP, "2"),
            (BEHAVIOR, "Max performance"),
            ("RyzenAdj · Skin control power (W)", "0"),
        ])),
        sample(),
    );
    assert_eq!(result.items[0].key, BEHAVIOR);
    assert_eq!(status(&result, time), Mismatch);
    assert_eq!(status(&result, BEHAVIOR), Unverified);
    assert_eq!(status(&result, RAMP), Unverified);
    assert_eq!(e.overlay()["apu.fast.limit"], N(43.001));
    assert_eq!(e.overlay()["apu.stt_min"], N(0.0));
    assert!(!e.overlay().contains_key("apu.fast.value"));
    assert_eq!(
        result.retry(None),
        Some(Request::Retry(pairs(&[(time, "4")])))
    );
    for (key, raw) in [
        (PPT, "0.0001"),
        (PPT, "4294967.295"),
        (time, "1.01"),
        (RAMP, "4294967295"),
        (PPT, "NaN"),
    ] {
        let r = e.run(Request::Apply(pairs(&[(key, raw)])), sample());
        assert_eq!(status(&r, key), Skipped);
    }
}

#[test]
fn fan_failure_blocks_only_its_own_increases_and_retry_does_not_repeat_success() {
    let mut e = Engine::default();
    e.inject(Fault::Fail);
    let r = e.run(
        Request::Profile(pairs(&[
            (CAP, "120"),
            (PPT, "105"),
            (RX, "profile_peak"),
            (FAN, CURVE),
            (LEVEL, "Med"),
        ])),
        sample(),
    );
    assert_eq!(status(&r, FAN), Failed);
    assert_eq!(status(&r, CAP), Skipped);
    assert_eq!(status(&r, RX), Skipped);
    assert_eq!(status(&r, PPT), Applied);
    assert_eq!(status(&r, LEVEL), Applied);
    let r = act(&mut e, r.retry(None).unwrap());
    assert_eq!(r.summary(), "3 applied");
    assert_eq!(e.overlay()["fan.gpu.point1.duty"], N(0.0));
    assert_eq!(e.overlay()["fan.gpu.point5.duty"], N(128.0 * 100.0 / 255.0));
    assert_eq!(e.overlay()["fan.gpu.mode"], t("Custom (1)"));
    let mut expected = e.overlay().clone();
    expected.insert("fan.gpu.mode".into(), t("Auto (2)"));
    act(&mut e, Request::Apply(pairs(&[(FAN, "Auto")])));
    assert_eq!(e.overlay(), &expected);
}

#[test]
fn invalid_curves_do_not_activate_or_block_lower_power() {
    for curve in [
        CURVE.replace("1°C", "0°C"),
        CURVE.replace("20%", "0%"),
        CURVE.replace("100%", "101%"),
        "Custom".into(),
    ] {
        let mut e = Engine::default();
        let r = e.run(
            Request::Profile(pairs(&[(FAN, &curve), (CAP, "95")])),
            sample(),
        );
        assert_eq!(status(&r, FAN), Skipped);
        assert_eq!(status(&r, CAP), Applied);
        assert_eq!(e.overlay().len(), 1);
    }
}

#[test]
fn keyboard_animation_packets_are_temporary_and_independent_of_brightness() {
    let mut e = Engine::default();
    let r = act(&mut e, Request::Apply(pairs(&[(EFFECT, "Strobing")])));
    assert!(r.items[0].reason.contains("0 10 0 0 0 1"));
    assert_eq!(e.overlay()["keyboard.persistence"], N(0.0));
    act(&mut e, Request::Apply(pairs(&[(SPEED, "Fast")])));
    act(&mut e, Request::Apply(pairs(&[(LEVEL, "Off")])));
    assert_eq!(e.overlay()["keyboard.effect"], N(10.0));
    assert_eq!(e.overlay()["keyboard.speed"], N(2.0));
    assert_eq!(e.overlay()["keyboard.brightness"], N(0.0));
    let mut live = sample();
    live.remove("keyboard.effect");
    let r = e.run(Request::Apply(pairs(&[(SPEED, "Slow")])), live.clone());
    assert_eq!(status(&r, SPEED), Skipped);
    let r = e.run(
        Request::Apply(pairs(&[(SPEED, "Slow"), (EFFECT, "Breathing")])),
        live,
    );
    assert_eq!(status(&r, SPEED), Unverified);
    assert!(r.retry(None).is_none());
}

#[test]
fn failure_injection_is_one_shot_and_retry_keeps_manual_target() {
    for (fault, outcome) in [
        (Fault::Mismatch, Mismatch),
        (Fault::Unavailable, Skipped),
        (Fault::Fail, Failed),
    ] {
        let mut e = Engine::default();
        e.inject(fault);
        let r = e.run(Request::Panel(true), sample());
        assert_eq!(r.items[0].outcome, outcome);
        assert!(e.overlay().is_empty());
        let ok = e.run(r.retry(None).unwrap(), sample());
        assert_eq!(ok.items[0].outcome, Applied);
        assert_eq!(e.overlay()["asus.panel_od"], N(1.0));
    }
}

#[test]
fn all_six_firmware_routes_keep_last_confirmed_pair_until_restart() {
    for from in GpuMode::ALL {
        for to in GpuMode::ALL.into_iter().filter(|&mode| mode != from) {
            let mut e = Engine::default();
            let mut live = sample();
            live.insert("asus.gpu_mode".into(), t(from.label()));
            let result = e.run(Request::GpuMode { from, to }, live.clone());
            if from == Ultimate || to == Ultimate {
                assert_eq!(result.items[0].outcome, Pending);
                assert_eq!(
                    e.pending(),
                    Some((if to == Ultimate { Ultimate } else { Hybrid }, to))
                );
                live.extend(e.overlay().clone());
                assert_eq!(
                    live["asus.gpu_mode"],
                    t(if to == Ultimate { "Hybrid" } else { "Ultimate" })
                );
                assert_eq!(e.run(Request::Restart, live).items[0].outcome, Applied);
            } else {
                assert_eq!(result.items[0].outcome, Applied);
            }
            assert!(e.pending().is_none());
            assert_eq!(e.overlay()["asus.gpu_mode"], t(to.label()));
            assert_eq!(
                e.overlay()["rx.status"],
                t(if to == Integrated {
                    "suspended"
                } else {
                    "active"
                })
            );
        }
    }
}

#[test]
fn firmware_mismatch_stops_before_disabling_rx_and_changed_start_requires_confirmation() {
    let mut e = Engine::default();
    let req = Request::GpuMode {
        from: Ultimate,
        to: Integrated,
    };
    let r = e.run(req.clone(), sample());
    assert_eq!(r.items[0].outcome, Skipped);
    assert!(r.retry(None).is_none());
    let mut live = sample();
    live.insert("asus.gpu_mode".into(), t("Ultimate"));
    e.run(req.clone(), live.clone());
    e.inject(Fault::Mismatch);
    let r = e.run(Request::Restart, live.clone());
    assert_eq!(r.items[0].outcome, Mismatch);
    assert_eq!(r.retry(None), Some(req.clone()));
    assert!(e.pending().is_none());
    assert!(e.overlay().is_empty());
    e.run(req, live.clone());
    e.inject(Fault::Unavailable);
    let r = e.run(Request::Restart, live.clone());
    assert_eq!(r.retry(None), Some(Request::Restart));
    assert!(e.pending().is_some());
    let r = e.run(Request::Restart, live);
    assert_eq!(r.items[0].outcome, Applied);
    assert_eq!(e.overlay()["rx.status"], t("suspended"));
}

#[test]
fn changed_table_aborts_staged_fan_activation() {
    let mut e = Engine::default();
    let mut b = Batch {
        engine: &mut e,
        live: sample(),
    };
    let r = b.commit_fan(
        "Silent".into(),
        "Auto (2)",
        vec![("fan.cpu.mode".into(), t("Auto (2)"))],
    );
    assert_eq!(r.outcome, Skipped);
    assert!(r.retryable);
    assert!(e.overlay().is_empty());
}

#[test]
fn failed_cpu_cooling_only_blocks_increases() {
    let mut e = Engine::default();
    e.inject(Fault::Fail);
    let r = e.run(
        Request::Profile(pairs(&[
            ("Cooling · CPU fan", CURVE),
            (PPT, "60"),
            (BOOST, "On"),
            (IGPU, "high"),
            (RX, "high"),
            (EPP, "balance_power"),
        ])),
        sample(),
    );
    assert_eq!(status(&r, BOOST), Skipped);
    assert_eq!(status(&r, IGPU), Skipped);
    assert_eq!(status(&r, RX), Applied);
    assert_eq!(status(&r, PPT), Applied);
    assert_eq!(status(&r, EPP), Applied);
}

#[test]
fn malformed_fan_stays_a_dependency_until_repaired_or_explicitly_cleared() {
    let mut e = Engine::default();
    let original = pairs(&[(FAN, "Custom · broken"), (CAP, "115")]);
    let mut saved: Settings = original.iter().cloned().collect();
    let failed = e.run(Request::Profile(original), sample());
    assert_eq!(failed.summary(), "2 skipped");
    let retry = failed.retry(Some(&saved)).unwrap();
    assert_eq!(e.run(retry, sample()).summary(), "2 skipped");
    assert!(e.overlay().is_empty());
    saved.insert(FAN.into(), CURVE.into());
    let repaired = failed.retry(Some(&saved)).unwrap();
    assert_eq!(e.run(repaired, sample()).summary(), "2 applied");
    // Clearing a fan removes it entirely. Retry may apply only the remaining
    // saved request and must never recreate that fan or switch it to Auto.
    saved.remove(FAN);
    assert_eq!(
        failed.retry(Some(&saved)),
        Some(Request::Retry(pairs(&[(CAP, "115")])))
    );
    saved.remove(CAP);
    assert!(failed.retry(Some(&saved)).is_none());
}
