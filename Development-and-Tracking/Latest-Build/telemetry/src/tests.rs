use super::*;

fn demand() -> Demand {
    Demand {
        main: Some(Page::Dashboard),
        quick: None,
        hz: 2,
    }
}

fn native(at: Instant, sequence: u64, rpm: Result<f64, String>) -> Frame {
    let mut fields = Batch::default();
    fields.number(CPU_FAN, "CPU fan", "fan1_input", "rpm", rpm);
    fields.number(GPU_FAN, "GPU fan", "fan2_input", "rpm", Ok(4100.));
    Frame {
        group: Group::Native,
        at,
        sequence,
        fields,
    }
}

#[test]
fn age_failures_and_observed_peaks_do_not_fabricate_readings() {
    let mut store = Store::default();
    let now = Instant::now();
    let tick = demand().period();
    store.apply(native(now, 1, Ok(3700.)));
    store.apply(native(now + tick, 2, Ok(0.)));
    assert_eq!(store.peak(CPU_FAN), Some(3700.));
    assert_eq!(store.peak(GPU_FAN), Some(4100.));
    let zero = store.reading(CPU_FAN, now + tick, demand()).unwrap();
    assert_eq!(zero.field.numeric(), Some(0.));
    assert!(!zero.stale);
    store.apply(native(now + tick * 2, 3, Err("Permission denied".into())));
    let missing = store.reading(CPU_FAN, now + tick * 2, demand()).unwrap();
    assert!(missing.stale);
    assert_eq!(missing.field.numeric(), None);
    assert_eq!(missing.last_good_age, Some(tick));
    assert_eq!(store.trace(CPU_FAN).unwrap().back().unwrap().value, None);
    assert!(
        !store
            .reading(GPU_FAN, now + tick * 2, demand())
            .unwrap()
            .stale
    );
    assert!(
        store
            .reading(GPU_FAN, now + tick * 5, demand())
            .unwrap()
            .stale
    );
    store.apply(native(now + tick * 3, 4, Ok(3900.)));
    assert_eq!(store.peak(CPU_FAN), Some(3900.));
    assert!(
        !store
            .reading(CPU_FAN, now + tick * 3, demand())
            .unwrap()
            .stale
    );
}

#[test]
fn first_absence_one_miss_persistent_loss_and_recovery_are_distinct() {
    let now = Instant::now();
    let tick = demand().period();
    let mut store = Store::default();
    let scan = |sequence: u32, source: Scan| {
        let mut fields = Batch::default();
        gpu::sample(&source, &mut fields);
        Frame {
            group: Group::Native,
            at: now + tick * sequence,
            sequence: sequence.into(),
            fields,
        }
    };
    let no_clock = || {
        Scan::fixture(&[
            (&format!("{DGPU}/power/runtime_status"), "active"),
            (&format!("{DGPU}/hwmon/hwmon4/name"), "amdgpu"),
            (&format!("{DGPU}/hwmon/hwmon4/freq1_label"), "sclk"),
        ])
    };
    store.apply(scan(1, no_clock()));
    let absent = store.reading("rx.sclk", now + tick * 10, demand()).unwrap();
    assert!(!absent.stale && !absent.sleeping && absent.last_good_age.is_none());
    store.apply(scan(2, Scan::new(&Mode::Simulation, 2)));
    for sequence in [3, 4] {
        store.apply(scan(sequence, no_clock()));
        for _ in 0..3 {
            let reading = store
                .reading("rx.sclk", now + tick * sequence, demand())
                .unwrap();
            assert_eq!(reading.stale, sequence == 3);
            assert!(!reading.sleeping);
            assert_eq!(reading.last_good_age, Some(tick * (sequence - 2)));
            assert!(reading.field.value.is_err());
        }
    }
    store.apply(scan(5, Scan::new(&Mode::Simulation, 5)));
    let restored = store.reading("rx.sclk", now + tick * 5, demand()).unwrap();
    assert!(!restored.stale && !restored.sleeping);
    assert_eq!(restored.field.numeric(), Some(800.));
    assert_eq!(restored.last_good_age, Some(Duration::ZERO));
}

#[test]
fn missing_input_is_stale_but_loss_of_the_labeled_provider_is_offline() {
    let now = Instant::now();
    let tick = demand().period();
    let root = "/sys/devices/platform/asus-nb-wmi/hwmon/hwmon2";
    let mut store = Store::default();
    for sequence in 1u32..=5 {
        let mut files = vec![
            (format!("{root}/fan2_label"), "gpu_fan"),
            (format!("{root}/fan2_input"), "0"),
        ];
        if sequence != 4 {
            files.push((format!("{root}/fan1_label"), "cpu_fan"));
        }
        if sequence != 2 {
            files.push((format!("{root}/fan1_input"), "2900"));
        }
        let fixture: Vec<_> = files.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let scan = Scan::fixture(&fixture);
        let mut fields = Batch::default();
        asus::fans(&scan, &mut fields);
        let at = now + tick * sequence;
        store.apply(Frame {
            group: Group::Native,
            sequence: sequence.into(),
            at,
            fields,
        });
        let cpu = store.reading(CPU_FAN, at, demand()).unwrap();
        let gpu = store.reading(GPU_FAN, at, demand()).unwrap();
        assert_eq!(gpu.field.numeric(), Some(0.));
        assert!(!gpu.stale);
        assert_eq!(cpu.stale, sequence == 2);
        assert_eq!(cpu.field.numeric().is_some(), matches!(sequence, 1 | 3 | 5));
        if sequence == 4 {
            assert_eq!(cpu.last_good_age, Some(tick));
            assert_eq!(scan.calls(&format!("{root}/fan1_input")), 0);
        }
    }
}

#[test]
fn late_frames_do_not_duplicate_or_rewind_history() {
    let mut store = Store::default();
    let now = Instant::now();
    for seq in 1..=130 {
        store.apply(native(now + Duration::from_secs(seq), seq, Ok(seq as f64)));
    }
    store.apply(native(now, 3, Ok(9999.)));
    store.apply(native(now, 130, Ok(9999.)));
    let history = store.trace(CPU_FAN).unwrap();
    assert_eq!(history.len(), 120);
    assert_eq!(history.front().unwrap().value, Some(11.));
    assert_eq!(history.back().unwrap().value, Some(130.));
    assert_eq!(store.peak(CPU_FAN), Some(130.));
    assert!(store.trace("apu.fast.value").is_none());
}

#[test]
fn failed_reads_are_shared_and_can_recover_on_the_next_scan() {
    let first = Scan::fixture(&[]);
    for _ in 0..4 {
        assert!(first.read("/sensor").is_err());
    }
    assert_eq!(first.calls("/sensor"), 1);
    let second = Scan::fixture(&[("/sensor", "19")]);
    assert_eq!(second.number("/sensor"), Ok(19.));
    assert_eq!(second.integer("/sensor"), Ok(19));
    assert_eq!(second.calls("/sensor"), 1);
}

#[test]
fn invalid_values_never_become_samples() {
    let mut b = Batch::default();
    b.number("raw", "Test", "file", "W", Ok(f64::NAN));
    assert!(b.get("raw").unwrap().value.is_err());
    assert!(
        Scan::fixture(&[("/reading", "inf")])
            .number("/reading")
            .is_err()
    );
}

#[test]
fn suspension_invalidates_only_the_affected_device_until_a_fresh_detail_sample() {
    let now = Instant::now();
    let mut store = Store::default();
    let mut fields = Batch::default();
    for key in ["igpu.mode", "rx.mode"] {
        fields.text(key, "Mode", "mode", Ok("auto".into()));
    }
    store.apply(Frame {
        group: Group::Graphics,
        sequence: 1,
        at: now,
        fields,
    });
    for (i, status) in [(2, "suspended"), (3, "active")] {
        let mut fields = Batch::default();
        fields.text("rx.status", "Runtime", "status", Ok(status.into()));
        fields.text("igpu.status", "Runtime", "status", Ok("active".into()));
        store.apply(Frame {
            group: Group::Native,
            sequence: i,
            at: now,
            fields,
        });
        let mode = store.reading("rx.mode", now, demand()).unwrap();
        assert_eq!(mode.sleeping, status == "suspended");
        assert!(!mode.stale);
        assert!(!store.reading("rx.status", now, demand()).unwrap().sleeping);
        assert!(!store.reading("igpu.mode", now, demand()).unwrap().sleeping);
        assert!(
            !store
                .reading("rx.mode", now + demand().period() * 3, demand())
                .unwrap()
                .sleeping
        );
        assert!(
            store
                .reading("rx.mode", now, demand())
                .unwrap()
                .field
                .value
                .is_err()
        );
        assert!(
            store
                .reading("igpu.mode", now, demand())
                .unwrap()
                .field
                .value
                .is_ok()
        );
    }
}

#[test]
fn only_active_consumers_shorten_background_periods() {
    let mut d = Demand {
        main: None,
        quick: Some(Page::Cooling),
        hz: 2,
    };
    let (visible, background) = (Duration::from_secs(3), Duration::from_secs(15));
    assert_eq!(Group::Cooling.interval(&d), visible);
    assert_eq!(Group::Platform.interval(&d), background);
    assert_eq!(Group::Apu.interval(&d), background);
    d.quick = Some(Page::Dashboard);
    assert_eq!(Group::Apu.interval(&d), visible);
    assert_eq!(Group::Platform.interval(&d), visible);
    d.main = Some(Page::Graphics);
    assert_eq!(Group::Graphics.interval(&d), visible);
    d.quick = None;
    assert_eq!(Group::Platform.interval(&d), background);
    d.quick = Some(Page::Settings);
    assert_eq!(Group::Apu.interval(&d), background);
    assert_eq!(Group::Cooling.interval(&d), visible);
}

#[test]
fn concurrent_consumers_share_the_same_result_even_on_failure() {
    let scan = Scan::fixture(&[("/board", "FA617NT")]);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                assert_eq!(scan.read("/board").as_deref(), Ok("FA617NT"));
                assert!(scan.read("/absent").is_err());
            });
        }
    });
    assert_eq!(scan.calls("/board"), 1);
    assert_eq!(scan.calls("/absent"), 1);
}

#[test]
fn report_age_survives_a_partial_sample_and_is_not_reset_by_pmf() {
    let now = Instant::now();
    let mut store = Store::default();
    for sequence in 1..=2 {
        let mut fields = Batch::default();
        fields.number("apu.stt_min", "STT_MIN_LIMIT", "PMF", "W", Ok(145.));
        fields.number(
            "apu.core.value",
            "THM VALUE CORE",
            "RyzenAdj",
            "°C",
            Err("No core".into()),
        );
        let fast = if sequence == 1 {
            Ok(17.2)
        } else {
            Err("Missing report".into())
        };
        fields.number("apu.fast.value", "PPT VALUE FAST", "RyzenAdj", "W", fast);
        let at = now + Duration::from_secs(3 * (sequence - 1));
        store.apply(Frame {
            group: Group::Apu,
            sequence,
            at,
            fields,
        });
        assert_eq!(
            store.apu_age(at, demand()),
            Some((at.duration_since(now), sequence == 2))
        );
    }
}
