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
    engine.receive(Delivery { job, result });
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
        "/sys/devices/platform/asus-nb-wmi/dgpu_disable",
        "/sys/firmware/efi/efivars/AsusAmdAaSag-00000000-0000-0000-0000-000000000001",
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
fn dashboards_project_the_same_samples_without_advancing_either_clock() {
    let mut engine = Engine::default();
    let now = Instant::now();
    let scan = collect(&mut engine, now);
    for quick in [false, true, false, true] {
        let keys: BTreeSet<_> = engine
            .store
            .sections(Page::Dashboard, quick)
            .into_iter()
            .flat_map(|s| s.keys)
            .collect();
        for key in [
            "system.helper",
            "igpu.status",
            "rx.status",
            "cpu.tctl",
            "igpu.edge",
            "rx.edge",
            "cpu.load",
            "cpu.fastest",
            "rx.busy",
            "rx.sclk",
            CPU_FAN,
            GPU_FAN,
            "apu.core.value",
            "cpu.package",
            "apu.skin_apu.value",
            "apu.apu.value",
            "apu.skin_dgpu.value",
            "rx.power",
            "apu.stapm.limit",
            "apu.fast.value",
        ] {
            assert!(keys.contains(key), "missing {key}");
        }
        assert_eq!(keys.contains("keyboard.brightness"), quick);
        assert_eq!(keys.contains("keyboard.max_brightness"), quick);
        assert!(keys.iter().any(|k| k.starts_with("aux.")));
    }
    assert_eq!(scan.calls("/proc/stat"), 1);
    assert_eq!(scan.calls("/ryzenadj.txt"), 1);
    let reading = |key: &str| engine.store.reading(key, now, both()).unwrap().field;
    assert_ne!(reading("cpu.package").source, reading("rx.power").source);
    // Both values come from a single RyzenAdj report, in distinct rows.
    assert_eq!(
        reading("apu.apu.value").source,
        reading("apu.fast.value").source
    );
    assert_eq!(reading("apu.apu.value").label, "PPT VALUE APU");
    assert_eq!(reading("apu.fast.value").label, "PPT VALUE FAST");
    assert_eq!(reading("apu.apu.value").numeric(), Some(10.618));
    assert_eq!(reading("apu.fast.value").numeric(), Some(13.4));
    for key in [
        "apu.fast.value",
        "cpu.tctl",
        "rx.edge",
        "igpu.edge",
        "cpu.load",
        "rx.busy",
    ] {
        assert_eq!(engine.store.trace(key).unwrap().len(), 1);
    }
}

#[test]
fn missing_firmware_recovers_on_next_platform_poll_while_apu_is_busy() {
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
            .reading("asus.gpu_mode", now, both())
            .unwrap()
            .field
            .value
            .is_err()
    );
    let jobs = engine.plan(now + Duration::from_secs(16), both());
    assert!(jobs.iter().any(|job| job.groups.contains(&Group::Native)));
    assert!(jobs.iter().all(|job| job.lane != Lane::Apu));
    assert!(jobs.iter().any(|job| job.groups.contains(&Group::Platform)));
    assert!(
        engine
            .plan(now + Duration::from_secs(30), both())
            .is_empty()
    );
    let scan = Arc::new(Scan::new(&Mode::Simulation, 2));
    for job in jobs {
        deliver(&mut engine, job, &scan);
    }
    for (key, value) in [("asus.gpu_mode", "Hybrid"), ("asus.sag", "On")] {
        let r = engine
            .store
            .reading(key, now + Duration::from_secs(16), both())
            .unwrap();
        assert_eq!(r.field.value, Ok(Value::Text(value.into())));
        assert!(!r.stale);
    }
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
    let failure = Delivery {
        job,
        result: Err("Test worker failure".into()),
    };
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
        let worker = tokio::spawn(serve(Mode::Simulation, demand, publish, Arc::default()));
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

#[test]
fn platform_refresh_coalesces_and_survives_a_busy_lane() {
    let mut engine = Engine::default();
    let at = Instant::now();
    let request = Refresh::default();
    let d = Demand {
        main: Some(Page::Asus),
        quick: Some(Page::Asus),
        hz: 2,
    };
    let jobs = engine.poll(at, d, &request);
    for _ in 0..200 {
        request.platform.store(true, Ordering::Relaxed);
    }
    assert!(engine.poll(at + d.period(), d, &request).is_empty());
    let scan = Arc::new(Scan::new(&Mode::Simulation, 1));
    for job in jobs {
        deliver(&mut engine, job, &scan);
    }
    let next = at + d.period() * 2;
    let mut jobs = engine.poll(next, d, &request);
    assert_eq!(jobs.len(), 1);
    let job = jobs.pop().unwrap();
    assert_eq!(job.groups, [Group::Native, Group::Platform]);
    let scan = Arc::new(Scan::new(&Mode::Simulation, 3));
    deliver(&mut engine, job, &scan);
    let jobs = engine.poll(next + d.period(), d, &request);
    assert_eq!(jobs[0].groups, [Group::Native]);
    for job in jobs {
        deliver(&mut engine, job, &Arc::new(Scan::new(&Mode::Simulation, 4)));
    }
    request.graphics.store(true, Ordering::Relaxed);
    let jobs = engine.poll(next + d.period() * 2, d, &request);
    assert_eq!(jobs[0].groups, [Group::Native, Group::Graphics]);
    assert_eq!(engine.store.gpu_mode(next, d), Some(GpuMode::Hybrid));
    assert_eq!(
        engine.store.gpu_mode(next + Duration::from_secs(7), d),
        None
    );
}

#[test]
fn platform_projection_is_identical_in_both_windows_and_private_to_asus() {
    let mut engine = Engine::default();
    let now = Instant::now();
    let scan = collect(&mut engine, now);
    let keys = |page, quick| {
        engine
            .store
            .sections(page, quick)
            .into_iter()
            .flat_map(|section| section.keys)
            .collect::<Vec<_>>()
    };
    let expected = [
        "asus.gpu_mode",
        "asus.sag",
        "asus.panel_od",
        "keyboard.brightness",
        "keyboard.max_brightness",
        "keyboard.effect",
        "keyboard.speed",
        "keyboard.persistence",
    ];
    for quick in [false, true] {
        assert_eq!(keys(Page::Asus, quick), expected);
        for page in Page::ALL.into_iter().filter(|page| *page != Page::Asus) {
            assert!(keys(page, quick).iter().all(|k| !k.starts_with("asus.")));
        }
        assert_eq!(
            keys(Page::Dashboard, quick).contains(&"keyboard.max_brightness"),
            quick
        );
        for key in ["rx.mode", "igpu.mode", "fan.cpu.mode", "fan.gpu.mode"] {
            assert!(keys(Page::Settings, quick).contains(&key));
        }
    }
    assert_eq!(
        scan.calls("/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight/max_brightness"),
        1
    );
    assert_eq!(
        engine
            .store
            .reading("apu.stt_min", now, both())
            .unwrap()
            .field
            .numeric(),
        Some(145.)
    );
}

#[test]
fn public_subscribers_share_snapshots_and_shutdown_with_the_feed() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut feed = Feed::new(Mode::Simulation);
        assert!(feed.subscribe().is_none());
        let task = tokio::spawn(feed.start(both()).unwrap());
        assert!(feed.start(both()).is_none());
        let mut main = feed.subscribe().unwrap();
        let quick = feed.subscribe().unwrap();
        timeout(Duration::from_secs(3), async {
            while main.borrow_and_update().sample_number() == 0 {
                main.changed().await.unwrap();
            }
        })
        .await
        .unwrap();
        let first = feed.snapshot();
        assert!(Arc::ptr_eq(&first, &main.borrow()));
        assert!(Arc::ptr_eq(&first, &quick.borrow()));
        drop(feed);
        timeout(Duration::from_secs(2), task)
            .await
            .unwrap()
            .unwrap();
        assert!(main.has_changed().is_err());
    });
}

#[test]
fn recheck_from_two_settings_views_only_reschedules_inventory_and_bus() {
    let mut engine = Engine::default();
    let at = Instant::now();
    collect(&mut engine, at);
    let d = Demand {
        main: Some(Page::Settings),
        quick: Some(Page::Settings),
        hz: 2,
    };
    let feed = Feed::default();
    feed.refresh_inventory();
    feed.refresh_inventory();
    let jobs = engine.poll(at + d.period(), d, &feed.refresh);
    let groups: Vec<_> = jobs.into_iter().flat_map(|job| job.groups).collect();
    assert_eq!(groups, [Group::Native, Group::Inventory, Group::Services]);
}
