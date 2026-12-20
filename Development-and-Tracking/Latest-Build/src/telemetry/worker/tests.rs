use super::*;
use std::collections::BTreeSet;

fn both() -> Demand {
    Demand {
        main: Some(Page::Dashboard),
        quick: Some(Page::Dashboard),
        hz: 2,
    }
}

fn deliver(engine: &mut Engine, job: Job, scan: &Arc<Scan>) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let result = rt.block_on(run(
        &job,
        Mode::Simulation,
        scan.clone(),
        engine.cpu.clone(),
    ));
    assert!(result.is_ok(), "{result:?}");
    engine.receive(Arc::new(Delivery { job, result }));
}

fn collect(engine: &mut Engine, now: Instant) -> Arc<Scan> {
    let jobs = engine.plan(now, both());
    let scan = Arc::new(Scan::new(&Mode::Simulation, engine.sequence));
    for job in jobs {
        deliver(engine, job, &scan);
    }
    scan
}

#[test]
fn one_scan_per_interval_even_with_both_windows_and_all_detail_groups() {
    let mut engine = Engine::default();
    let now = Instant::now();
    let scan = collect(&mut engine, now);
    let keys: Vec<_> = engine.store.keys().collect();
    let all: BTreeSet<_> = keys.iter().copied().collect();
    assert_eq!(
        all.len(),
        keys.len(),
        "source groups must have disjoint keys"
    );
    for quick in [false, true] {
        let mut routed = BTreeSet::new();
        for page in Page::ALL {
            let keys: Vec<_> = engine
                .store
                .sections(page, quick)
                .into_iter()
                .flat_map(|s| s.keys)
                .collect();
            let unique: BTreeSet<_> = keys.iter().copied().collect();
            assert_eq!(unique.len(), keys.len());
            assert!(!unique.is_empty());
            routed.extend(unique);
        }
        assert_eq!(
            all.difference(&routed).collect::<Vec<_>>(),
            Vec::<&&str>::new()
        );
    }
    for key in [
        CPU_FAN,
        GPU_FAN,
        "rx.power",
        "apu.fast.value",
        "cpu.tctl",
        "rx.cap_min",
        "rx.cap_max",
    ] {
        let a = engine.store.reading(key, now, both()).unwrap().field;
        let b = engine
            .store
            .reading(
                key,
                now,
                Demand {
                    main: None,
                    ..both()
                },
            )
            .unwrap()
            .field;
        assert!(std::ptr::eq(a, b));
        assert!(a.value.is_ok(), "{key} {a:?}");
    }
    for path in [
        "/proc/stat",
        "/sys/class/hwmon/hwmon1/temp1_input",
        "/ryzenadj.txt",
        "/sys/devices/platform/asus-nb-wmi/gpu_mux_mode",
        "/sys/devices/platform/asus-nb-wmi/hwmon/hwmon2/fan1_input",
        &format!("{DGPU}/power/runtime_status"),
        &format!("{IGPU}/power/runtime_status"),
        &format!("{DGPU}/hwmon/hwmon4/name"),
        &format!("{DGPU}/hwmon/hwmon4/temp1_label"),
        &format!("{DGPU}/hwmon/hwmon4/power1_cap_min"),
        &format!("{DGPU}/hwmon/hwmon4/power1_cap_max"),
    ] {
        assert_eq!(scan.calls(path), 1, "{path}");
    }
    assert!(engine.plan(now, both()).is_empty());
    let next = collect(&mut engine, now + both().period());
    assert_eq!(next.calls("/proc/stat"), 1);
    assert_eq!(next.calls("/ryzenadj.txt"), 0);
    assert_eq!(
        next.calls("/sys/devices/platform/asus-nb-wmi/gpu_mux_mode"),
        0
    );
    assert_eq!(engine.store.trace("apu.fast.value").unwrap().len(), 1);
    assert_eq!(engine.store.trace(CPU_FAN).unwrap().len(), 2);
    assert_eq!(
        engine
            .store
            .reading("cpu.load", now + both().period(), both())
            .unwrap()
            .field
            .numeric(),
        Some(30.)
    );
}

#[test]
fn missing_startup_mux_is_not_retried_and_slow_report_does_not_block_native() {
    let now = Instant::now();
    let mut engine = Engine::default();
    let jobs = engine.plan(now, both());
    let empty = Arc::new(Scan::fixture(&[]));
    for job in jobs.into_iter().filter(|job| job.lane != Lane::Apu) {
        deliver(&mut engine, job, &empty);
    }
    assert!(
        engine
            .store
            .reading("asus.mux", now, both())
            .unwrap()
            .field
            .value
            .is_err()
    );
    let jobs = engine.plan(now + Duration::from_secs(16), both());
    assert!(jobs.iter().any(|job| job.groups.contains(&Group::Native)));
    assert!(
        jobs.iter()
            .all(|job| !job.groups.contains(&Group::Startup) && job.lane != Lane::Apu)
    );
    assert!(
        engine
            .plan(now + Duration::from_secs(30), both())
            .is_empty()
    );
}

#[test]
fn demand_combines_surfaces_without_forcing_extra_polls() {
    let mut engine = Engine::default();
    let now = Instant::now();
    collect(&mut engine, now);
    let graphics = Demand {
        main: Some(Page::Graphics),
        quick: Some(Page::Asus),
        hz: 5,
    };
    assert_eq!(graphics.period(), Duration::from_millis(200));
    assert!(
        engine
            .plan(now + Duration::from_millis(100), graphics)
            .is_empty()
    );
    let groups: Vec<_> = engine
        .plan(now + Duration::from_secs(3), graphics)
        .into_iter()
        .flat_map(|j| j.groups)
        .collect();
    assert_eq!(
        groups,
        vec![
            Group::Native,
            Group::Graphics,
            Group::Platform,
            Group::Services
        ]
    );
    let hidden = Demand {
        main: None,
        quick: None,
        hz: 1,
    };
    assert_eq!(Group::Apu.interval(&hidden), Duration::from_secs(15));
    assert_eq!(Group::Graphics.interval(&hidden), Duration::from_secs(15));
    assert_eq!(Group::Native.interval(&hidden), Duration::from_secs(1));
}

#[test]
fn package_prefers_actual_energy_delta_and_keeps_rx_and_ppt_fast_separate() {
    let mut cpu = cpu::Cpu::default();
    let now = Instant::now();
    let path = "/sys/class/powercap/amd-rapl:0/energy_uj";
    let scan = |v: &str| {
        Scan::fixture(&[
            (path, v),
            (&format!("{IGPU}/power/runtime_status"), "active"),
            (&format!("{IGPU}/hwmon/hwmon7/name"), "amdgpu"),
            (&format!("{IGPU}/hwmon/hwmon7/power1_label"), "PPT"),
            (&format!("{IGPU}/hwmon/hwmon7/power1_average"), "18300000"),
        ])
    };
    let a = native(&scan("10000000"), &mut cpu, now);
    assert_eq!(a.get("cpu.package").unwrap().numeric(), Some(18.3));
    let b = native(&scan("40000000"), &mut cpu, now + Duration::from_secs(1));
    assert_eq!(b.get("cpu.package").unwrap().numeric(), Some(30.));
    assert_eq!(b.get("cpu.package").unwrap().source, path);
    assert_eq!(b.get("igpu.power_average").unwrap().numeric(), Some(18.3));
    assert!(b.get("rx.power").unwrap().value.is_err());
    assert!(b.get("apu.fast.value").is_none());
}

#[test]
fn obsolete_delivery_cannot_release_a_newer_job() {
    let mut engine = Engine::default();
    let now = Instant::now();
    let jobs = engine.plan(now, both());
    let job = jobs.into_iter().find(|j| j.lane == Lane::Native).unwrap();
    let failure = Arc::new(Delivery {
        job,
        result: Err("Test worker failure".into()),
    });
    engine.receive(failure.clone());
    assert!(
        engine
            .store
            .reading("error.Native", now, both())
            .unwrap()
            .field
            .value
            .is_err()
    );
    let next = engine.plan(now + both().period(), both());
    assert_eq!(next.len(), 1);
    engine.receive(failure);
    assert!(engine.plan(now + Duration::from_secs(2), both()).is_empty());
}

#[test]
fn collection_continues_without_ui_messages_or_a_snapshot_consumer() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (control, demand) = watch::channel(Demand { hz: 5, ..both() });
        let (publish, latest) = watch::channel(Arc::new(Store::default()));
        let worker = tokio::spawn(serve(Mode::Simulation, demand, publish));
        // No GUI tick or receiver acknowledgement. Holding a snapshot must
        // neither freeze polling nor mutate the snapshot in the reader.
        let old = latest.borrow().clone();
        tokio::time::sleep(Duration::from_millis(850)).await;
        let current = latest.borrow().clone();
        assert_eq!(old.sample_number(), 0);
        assert!(current.trace(CPU_FAN).unwrap().len() >= 2);
        assert_eq!(current.trace("apu.fast.value").unwrap().len(), 1);
        drop(control);
        timeout(Duration::from_secs(2), worker)
            .await
            .unwrap()
            .unwrap();
    });
}
