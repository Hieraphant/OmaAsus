//! Exercise the same App messages as both surfaces against the production
//! simulation feed. Complete jobs under test control instead of sleeping.
use crate::{
    App, Fault, Page, Surface,
    telemetry::{Feed, GpuMode, Value},
};
use crate::{Message, Mode};
use Message::*;
use std::time::Duration;

const CPU: &str = "CPU · ";
const BOOST: &str = "CPU · Core boost";
const POWER: &str = "RyzenAdj · ";
const LIMIT: &str = "RyzenAdj · PPT fast (W)";
const RX: &str = "RX 7700S (0000:03:00.0) · ";
const MODE: &str = "RX 7700S (0000:03:00.0) · Performance mode";
const CAP: &str = "RX 7700S (0000:03:00.0) · Power cap (W)";
const FAN: &str = "Cooling · CPU fan";
const BRIGHTNESS: &str = "Keyboard · Brightness";

fn send(app: &mut App, m: Message) {
    let _ = app.update(m);
}
// The app generates a new completion token for each accepted job.
// Drive tokens in order independently of the private execution state.
fn completions() -> impl FnMut(&mut App) {
    let mut token = 0;
    move |app| {
        token += 1;
        assert!(app.session.busy());
        send(app, Finish(token));
        assert!(!app.session.busy());
    }
}
async fn simulated() -> App {
    let mut app = App::default();
    app.main.id = Some(iced::window::Id::unique());
    app.quick.id = Some(iced::window::Id::unique());
    app.session.telemetry = Feed::new(Mode::Simulation);
    let demand = app.demand();
    tokio::spawn(app.session.telemetry.start(demand).unwrap());
    let mut feed = app.session.telemetry.subscribe().unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let current = feed.borrow_and_update().clone();
            if current.sample_number() > 0 && current.keys().any(|k| k == "apu.fast.limit") {
                break;
            }
            feed.changed().await.unwrap();
        }
    })
    .await
    .unwrap();
    app.started = true;
    app.session.publish();
    app
}
fn check(app: &App, profile: bool, summary: &str) {
    let run = app.session.result(profile).unwrap();
    assert_eq!(run.report.summary(), summary, "{:?}", run.report);
}
fn n(app: &App, key: &str) -> Option<f64> {
    app.session
        .snapshot()
        .reading(key, app.session.frame_time(), app.demand())?
        .field
        .numeric()
}

#[test]
fn live_and_fixture_reject_every_execution_entry_point() {
    for mode in [Mode::Live, Mode::Fixture("never-opened".into())] {
        let mut app = App::default();
        app.session.telemetry = Feed::new(mode);
        for m in [
            SetAuto {
                startup: true,
                enabled: true,
            },
            SetAuto {
                startup: false,
                enabled: true,
            },
            SelectProfile("Performance".into()),
            SimulateEvent("Resume"),
            Edit(BOOST.into(), "On".into()),
            ApplyGroup(CPU),
            SaveOne(FAN.into(), "Auto".into()),
            Brightness("High"),
            Panel(false),
            SetOs("performance"),
            Inject(Fault::Fail),
            Retry(false),
            Retry(true),
            PreviewGpu(Some((GpuMode::Hybrid, GpuMode::Ultimate))),
            ApplyGpu(GpuMode::Hybrid, GpuMode::Ultimate),
            Restart,
            Finish(0),
        ] {
            send(&mut app, m);
            assert!(!app.session.busy());
        }
        assert!(!app.session.profiles.reapply && !app.session.profiles.startup);
        assert!(app.session.simulation.engine.overlay().is_empty());
        assert!(!app.session.telemetry.simulate(&Default::default()));
    }
}

#[tokio::test(flavor = "current_thread")]
async fn verified_cpu_save_and_power_draft_are_independent() {
    let mut app = simulated().await;
    let mut finish = completions();
    let before = app.session.snapshot();
    send(&mut app, Edit(LIMIT.into(), "89.125".into()));
    send(&mut app, Edit(BOOST.into(), "Off".into()));
    send(&mut app, ApplyGroup(CPU));
    send(&mut app, Navigate(Surface::Quick, Page::Processor));
    finish(&mut app);
    check(&app, false, "1 applied");
    assert!(app.session.just_applied_cpu());
    assert!(
        !app.session
            .simulation
            .engine
            .overlay()
            .contains_key("cpu.smt")
    );
    send(&mut app, SaveGroup(CPU));
    assert_eq!(app.session.profiles.current().saved[BOOST], "Off");
    assert!(!app.session.profiles.current().saved.contains_key(LIMIT));
    send(&mut app, ClearGroup(CPU));
    send(&mut app, ApplyGroup(POWER));
    finish(&mut app);
    check(&app, false, "1 applied");
    assert_eq!(n(&app, "apu.fast.limit"), Some(89.125));
    assert_eq!(app.session.profiles.current().draft[LIMIT], "89.125");
    let after = app.session.snapshot();
    assert_eq!(before.sample_number(), after.sample_number());
    assert_eq!(
        before.trace("cpu.tctl").unwrap().len(),
        after.trace("cpu.tctl").unwrap().len()
    );
}

#[tokio::test(flavor = "current_thread")]
async fn auto_runs_once_then_only_for_enabled_events_and_saved_fields() {
    let mut app = simulated().await;
    let mut finish = completions();
    assert!(!app.session.profiles.reapply && !app.session.profiles.startup);
    send(
        &mut app,
        SetAuto {
            startup: true,
            enabled: true,
        },
    );
    send(&mut app, SaveOne(BOOST.into(), "Off".into()));
    send(&mut app, Edit(BOOST.into(), "On".into()));
    send(&mut app, Redraw);
    finish(&mut app);
    check(&app, true, "1 applied");
    assert_eq!(n(&app, "cpu.core.0.boost"), Some(0.0));
    assert_eq!(app.session.profiles.current().draft[BOOST], "On");
    for m in [
        RefreshAsus,
        ToggleQuick,
        ToggleQuick,
        Redraw,
        Start,
        SimulateEvent("Resume"),
    ] {
        send(&mut app, m);
        assert!(!app.session.busy());
    }
    send(
        &mut app,
        SetAuto {
            startup: false,
            enabled: true,
        },
    );
    for event in ["Resume", "Charger change"] {
        send(&mut app, SimulateEvent(event));
        finish(&mut app);
        check(&app, true, "1 applied");
        assert_eq!(app.session.result(true).unwrap().label, event);
    }
    let saved = app.session.profiles.current().saved.clone();
    send(&mut app, SetOs("performance"));
    finish(&mut app);
    check(&app, false, "1 unverified");
    assert_eq!(app.session.profiles.current().name, "Balanced");
    assert_eq!(app.session.profiles.current().saved, saved);
    assert!(
        app.session.result(false).unwrap().report.items[0]
            .value
            .is_empty()
    );
    send(&mut app, Manage(crate::Manage::ClearActiveAll));
    send(&mut app, SimulateEvent("Resume"));
    finish(&mut app);
    check(&app, true, "No settings requested");
    assert_eq!(app.session.profiles.current().draft[BOOST], "On");
    assert_eq!(n(&app, "cpu.core.0.boost"), Some(0.0));
}

#[tokio::test(flavor = "current_thread")]
async fn selective_retry_after_fan_failure_rechecks_the_saved_request() {
    let mut app = simulated().await;
    let mut finish = completions();
    // The simulation initially has boost enabled. Reproduce the Balanced
    // startup used by the desktop driver before requesting an increase.
    send(&mut app, Edit(BOOST.into(), "Off".into()));
    send(&mut app, ApplyGroup(CPU));
    finish(&mut app);
    assert_eq!(n(&app, "cpu.core.0.boost"), Some(0.0));
    for (k, v) in [
        (FAN, "Auto"),
        (BOOST, "On"),
        (CAP, "110"),
        ("RyzenAdj · PROCHOT recovery (raw)", "5"),
    ] {
        app.session
            .profiles
            .current_mut()
            .saved
            .insert(k.into(), v.into());
    }
    send(&mut app, Inject(Fault::Fail));
    send(&mut app, SelectProfile("Balanced".into()));
    finish(&mut app);
    check(
        &app,
        true,
        "1 applied · 1 skipped · 1 failed · 1 unverified",
    );
    assert!(app.session.issue_for(FAN).is_some());
    send(&mut app, SaveOne(BOOST.into(), "Off".into()));
    send(&mut app, Retry(true));
    send(&mut app, Finish(2)); // old timer cannot consume the retry
    finish(&mut app);
    check(&app, true, "3 applied · 1 unverified");
    assert_eq!(n(&app, "cpu.core.0.boost"), Some(0.0));
    assert!(app.session.issue_for(FAN).is_none());
    send(&mut app, Retry(true));
    assert!(!app.session.busy());
    send(&mut app, Inject(Fault::Unavailable));
    send(&mut app, SaveOne(FAN.into(), "Auto".into()));
    finish(&mut app);
    check(&app, false, "1 skipped");
    assert_eq!(app.session.profiles.current().saved[FAN], "Auto");
    send(&mut app, SaveOne(FAN.into(), String::new()));
    send(&mut app, Retry(false));
    assert!(!app.session.busy());
}

#[tokio::test(flavor = "current_thread")]
async fn mode_only_never_sends_a_cap_even_if_the_bounds_change() {
    let mut app = simulated().await;
    let mut finish = completions();
    send(&mut app, Edit(MODE.into(), "high".into()));
    send(&mut app, Edit(CAP.into(), "110".into()));
    send(&mut app, ApplyMode(RX));
    finish(&mut app);
    check(&app, false, "1 applied");
    assert_eq!(
        app.session.simulation.engine.overlay().get("rx.mode"),
        Some(&Value::Text("high".into()))
    );
    assert!(
        !app.session
            .simulation
            .engine
            .overlay()
            .contains_key("rx.cap")
    );
    send(&mut app, ApplyGroup(RX));
    finish(&mut app);
    check(&app, false, "2 applied");
    assert_eq!(n(&app, "rx.cap"), Some(110.0));
}

#[tokio::test(flavor = "current_thread")]
async fn firmware_preview_restart_and_temporary_animation_are_shared() {
    use GpuMode::*;
    let mut app = simulated().await;
    let mut finish = completions();
    let initial = n(&app, "keyboard.effect");
    send(&mut app, Brightness("High"));
    finish(&mut app);
    assert_eq!(app.session.profiles.current().draft[BRIGHTNESS], "High");
    assert_eq!(n(&app, "keyboard.brightness"), Some(3.));
    send(
        &mut app,
        Edit("Keyboard · Effect".into(), "Strobing".into()),
    );
    finish(&mut app);
    assert_eq!(n(&app, "keyboard.effect"), Some(10.));
    send(&mut app, Inject(Fault::Mismatch));
    send(&mut app, Panel(true));
    finish(&mut app);
    check(&app, false, "1 mismatched");
    send(&mut app, Retry(false));
    finish(&mut app);
    assert_eq!(n(&app, "asus.panel_od"), Some(1.0));
    send(&mut app, ApplyGpu(Hybrid, Ultimate));
    assert!(!app.session.busy());
    send(&mut app, PreviewGpu(Some((Hybrid, Ultimate))));
    send(&mut app, ApplyGpu(Hybrid, Ultimate));
    finish(&mut app);
    check(&app, false, "1 pending");
    assert!(app.session.pending_restart().is_some());
    let read = |a: &App| {
        a.session
            .snapshot()
            .gpu_mode(a.session.frame_time(), a.demand())
    };
    assert_eq!(read(&app), Some(Hybrid));
    send(&mut app, Restart);
    finish(&mut app);
    assert_eq!(read(&app), Some(Ultimate));
    assert_eq!(n(&app, "keyboard.effect"), initial);
    send(&mut app, PreviewGpu(Some((Ultimate, Integrated))));
    send(&mut app, ApplyGpu(Ultimate, Integrated));
    finish(&mut app);
    send(&mut app, Restart);
    finish(&mut app);
    assert_eq!(read(&app), Some(Integrated));
    let store = app.session.snapshot();
    assert!(
        store
            .reading("rx.cap", app.session.frame_time(), app.demand())
            .unwrap()
            .sleeping
    );
    assert_eq!(n(&app, "rx.cap"), None);
}

#[test]
fn isolated_simulation_configuration_survives_reopen_and_rolls_back_failure() {
    use std::{env, fs, process::Command};
    const CHILD: &str = "FA617NT_ISOLATED_CONFIG_TEST";
    // A child process lets this test exercise the actual XDG path without
    // mutating environment variables shared with other test threads.
    if env::var_os(CHILD).is_none() {
        let root = env::temp_dir().join(format!("fa617nt-simulation-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let out = Command::new(env::current_exe().unwrap())
            .arg("isolated_simulation_configuration_survives_reopen_and_rolls_back_failure")
            .env(CHILD, &root)
            .env("HOME", &root)
            .env("XDG_CONFIG_HOME", &root)
            .output()
            .unwrap();
        fs::remove_dir_all(&root).unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        return;
    }
    let dir = std::path::PathBuf::from(env::var_os(CHILD).unwrap());
    assert!(dir.is_absolute() && dir.parent() == Some(env::temp_dir().as_path()));
    assert_eq!(
        env::var_os("XDG_CONFIG_HOME").as_deref(),
        Some(dir.as_os_str())
    );
    assert!(!dir.join("omaasus").exists());
    let mut live = crate::Session::default();
    live.restore();
    live.save_one(BOOST.into(), "On".into());
    let original = dir.join("omaasus/fa617nt-v1.tsv");
    let bytes = fs::read(&original).unwrap();
    let open = || {
        let mut session = crate::Session::default();
        session.telemetry = Feed::new(Mode::Simulation);
        session.restore();
        session
    };
    let mut sim = open();
    assert!(sim.profiles.current().saved.is_empty());
    assert!(!sim.profiles.startup && !sim.profiles.reapply);
    sim.set_auto(true, true);
    let mut sim = open();
    assert!(sim.profiles.startup && !sim.profiles.reapply);
    sim.set_auto(false, true);
    let mut sim = open();
    assert!(sim.profiles.startup && sim.profiles.reapply);
    let file = dir.join("omaasus/simulation/fa617nt-v1.tsv");
    fs::write(&file, b"incomplete").unwrap();
    sim.set_auto(true, false);
    assert!(sim.error.is_some() && sim.profiles.startup);
    assert_eq!(fs::read(file).unwrap(), b"incomplete");
    assert_eq!(fs::read(original).unwrap(), bytes);
}
