# H007 · Replaying the regressions

These are verification inputs for disposable scratch. Keep the [production workspace](../../../Latest-Build/) separate. The test driver includes the matching application source at compile time, with no additions to its normal dependency tree. Rust unit tests and Iced input regressions also live in the source tree.

Use an ordinary account. Set GUIDE to the absolute path of this document and run the extraction below in a new scratch directory. Set BUILD to the absolute path of the matched Latest-Build under Building-grounds and TEST to the Testing-Ground root. Export both. The Python scripts require Linux, NumPy and Pillow.

~~~sh
python3 - "$GUIDE" <<'PY'
import re, sys
from pathlib import Path
files = re.findall(r"^### Input ([-.a-z0-9]+)\n\n~~~[a-z]*\n(.*?)^~~~$", Path(sys.argv[1]).read_text(), re.M | re.S)
assert len(files) == 14
for name, data in files:
    with Path(name).open("x") as output:
        output.write(data)
PY
~~~

## Iced, state and simulated telemetry

Run with the existing offline Cargo cache. Use the standard target directory. Compilation stays under Building-grounds. Each invocation creates a fresh temporary fixture tree in the scratch kit. Inspect the rendered PNGs alongside the original checklist. Run the release test executables separately as described in [Verification](Verification.md).

~~~sh
set -eu
KIT=$(pwd)
(cd "$BUILD" && cargo build --workspace --release --offline)
bash compile.sh release
(cd "$TEST" && python3 "$KIT/render.py" "$BUILD/target/qa/h007/render-release") > render.log
python3 pixels.py "$(head -1 render.log)"
~~~

## Wayland, tray and restoration

In a separate empty guest scratch directory, extract and prepare the [H005 offline desktop kit](../H005/Offline-Desktop.md) through its Preparation section. Keep KIT pointing to the extracted H007 files. The loop supplies each new guest script to the original H005 packer under the name qa.sh. The older H005 log marker comes from that guest init. The final regression run used an extended outer timeout to accommodate software emulation under load. The guest has no hardware mounts, host desktop or network connection.

~~~sh
set -eu
APP="$BUILD/target/release/omaasus"
sed 's/timeout -k 2 200 /timeout -k 2 360 /' boot.sh > boot-h007.sh
for scenario in pages accepted-direct accepted-notray raised
do
    case "$scenario" in
        pages) script=qa ;;
        accepted-direct) script=direct ;;
        accepted-notray) script=notray ;;
        raised) script=cover ;;
    esac
    cp "$KIT/guest-$script.sh" qa.sh
    python3 pack.py "$APP" kwin
    bash boot-h007.sh "$TEST" > "$scenario.log" 2>&1
    if [ "$scenario" = pages ]
    then
        python3 "$KIT/guest-parse.py" pages.log > pages.txt
    else
        python3 "$KIT/guest-decode2.py" "$scenario.log"
    fi
done
python3 "$KIT/check.py"
~~~

These clicks assume the pinned fonts, resolution and centered placement. If the compositor is slow, check timing and screenshots before interpreting any failure. Confirm that the body matches the highlighted tab. Never substitute a live device for these fixtures.

### Input render.rs

~~~rust
// Test-only child of the actual application root. It uses the normal Feed, App::view,
// shell, keyboard and mouse event mapping and the real Iced Tiny Skia renderer.
use super::*;
#[path = "fixtures.rs"]
mod fixture_checks;
#[path = "processor.rs"]
mod proc_events;
use iced_runtime::{
    UserInterface,
    core::{
        Event, Point, clipboard, mouse,
        renderer::{Headless, Style},
    },
    user_interface::Cache,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use telemetry::{CPU_FAN, GPU_FAN, Store, Value};

const NATIVE: &[&str] = &[
    "cpu.tctl",
    "igpu.edge",
    "rx.edge",
    "cpu.load",
    "rx.busy",
    CPU_FAN,
    GPU_FAN,
];
fn verify_history(s: &Store) {
    let n = s.sample_number();
    assert!(n > 0);
    for k in NATIVE.iter().chain(["apu.fast.value"].iter()) {
        let times = s.trace(k).unwrap().iter().map(|p| p.at).collect::<Vec<_>>();
        if *k != "apu.fast.value" {
            assert_eq!(times.len() as u64, n.min(120), "history {k} sample {n}");
        }
        assert!(
            times.windows(2).all(|p| p[0] < p[1]),
            "history duplicate ordering in {k}"
        );
        if *k != "apu.fast.value" {
            assert!(
                s.trace("cpu.tctl")
                    .unwrap()
                    .iter()
                    .map(|p| p.at)
                    .eq(times.into_iter())
            );
        }
    }
}

fn draw(
    app: &App,
    surface: Surface,
    bounds: Size,
    renderer: &mut iced::Renderer,
    out: &Path,
    tag: &str,
    scroll: bool,
) {
    let id = if surface == Surface::Quick {
        app.quick.id
    } else {
        app.main.id
    }
    .unwrap();
    let before = app.session.telemetry.snapshot();
    let (width, height) = (bounds.width as u32, bounds.height as u32);
    let mut frame = UserInterface::build(app.view(id), bounds, Cache::default(), renderer);
    if scroll {
        let mut msgs = Vec::new();
        let events = [Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0., y: -9999. },
        })];
        let cursor = mouse::Cursor::Available(Point::new(
            if surface == Surface::Quick { 14. } else { 20. },
            bounds.height - 50.,
        ));
        let _ = frame.update(&events, cursor, renderer, &mut clipboard::Null, &mut msgs);
        assert!(msgs.is_empty(), "unexpected scroll action: {msgs:?}");
    }
    let cursor = mouse::Cursor::Unavailable;
    frame.draw(renderer, &iced::Theme::Dark, &Style::default(), cursor);
    let rgba = renderer.screenshot(Size::new(width, height), 1., ui::BACKGROUND);
    assert_eq!(rgba.len(), (width * height * 4) as usize);
    let name = format!("{surface:?}-{tag}-{width}x{height}.rgba");
    fs::write(out.join(&name), rgba).unwrap();
    assert!(
        Arc::ptr_eq(&before, &app.session.telemetry.snapshot()),
        "view changed the snapshot"
    );
    println!("DRAW {name}");
}

fn click(
    app: &mut App,
    surface: Surface,
    page: Page,
    index: usize,
    bounds: Size,
    renderer: &mut iced::Renderer,
) {
    let q = surface == Surface::Quick;
    let id = if q { app.quick.id } else { app.main.id }.unwrap();
    let other_page = if q { app.main.page } else { app.quick.page };
    let cols = if q { 3 } else { 6 };
    let pad = if q { 12. } else { 20. };
    let x = pad + (bounds.width - 2. * pad) * ((index % cols) as f32 + 0.5) / cols as f32;
    let y = if q {
        68. + 37. * (index / cols) as f32
    } else {
        75.
    };
    let events = [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ];
    let mut clicked = None;
    let mut last = vec![];
    let before = app.session.telemetry.snapshot();
    {
        let mut frame = UserInterface::build(app.view(id), bounds, Cache::default(), renderer);
        for dy in [0., -10., 10., -20., 20., -30., 30., -40., 40.] {
            let cursor = mouse::Cursor::Available(Point::new(x, y + dy));
            let mut msgs = Vec::new();
            let _ = frame.update(&events, cursor, renderer, &mut clipboard::Null, &mut msgs);
            if msgs == [Message::Navigate(surface, page)] {
                clicked = msgs.pop();
                break;
            }
            last.extend(msgs);
        }
    }
    let msg = clicked
        .unwrap_or_else(|| panic!("no click for {surface:?} {page:?} at {bounds:?}, saw {last:?}"));
    drop(app.update(msg));
    assert_eq!(if q { app.main.page } else { app.quick.page }, other_page);
    assert!(app.title(id).ends_with(page.label()));
    assert!(Arc::ptr_eq(&before, &app.session.telemetry.snapshot()));
}

async fn wait_for(app: &App, n: u64, report: usize) -> Arc<Store> {
    let end = Instant::now() + Duration::from_secs(45);
    let mut stream = app.session.telemetry.subscribe().unwrap();
    loop {
        let s = stream.borrow_and_update().clone();
        if s.sample_number() >= n
            && s.trace("apu.fast.value").is_some_and(|v| v.len() >= report)
            && s.reading("system.helper", Instant::now(), app.demand())
                .is_some()
        {
            verify_history(&s);
            return s;
        }
        assert!(
            Instant::now() < end,
            "timed out on {n}/{report}, last {}",
            s.sample_number()
        );
        tokio::time::timeout(Duration::from_secs(4), stream.changed())
            .await
            .unwrap()
            .unwrap();
    }
}

fn value(s: &Store, app: &App, k: &str) -> Option<Value> {
    s.reading(k, Instant::now(), app.demand())?
        .field
        .value
        .as_ref()
        .ok()
        .cloned()
}

#[test]
fn render_windows() {
    let out = PathBuf::from(std::env::var_os("QA_OUTPUT").unwrap());
    fs::create_dir_all(&out).unwrap();
    let case = std::env::var("QA_CASE").unwrap();
    let mode = if case == "simulation" {
        Mode::Simulation
    } else {
        let fixture = PathBuf::from(std::env::var_os("QA_FIXTURE").unwrap())
            .canonicalize()
            .unwrap();
        assert!(fixture.join("ryzenadj.txt").is_file());
        Mode::Fixture(fixture)
    };
    let mut app = App::default();
    app.session.telemetry = telemetry::Feed::new(mode);
    app.main.id = Some(window::Id::unique());
    app.started = true;
    app.tray_online = Some(true);
    let initial = app.demand();
    assert_eq!(initial.quick, None);
    let start = app.session.telemetry.start(initial).unwrap();
    assert!(app.session.telemetry.start(initial).is_none());
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async move {
        let mut r = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let task = tokio::spawn(start);
        let first = wait_for(&app, if case == "hybrid" { 4 } else { 1 }, 1).await;
        for _ in 0..50 {
            drop(app.update(Message::Redraw));
        }
        drop(app.update(Message::ToggleQuick));
        assert_eq!(app.demand().quick, Some(Page::Dashboard));
        assert!(Arc::ptr_eq(&first, &app.session.telemetry.snapshot()));
        println!("FIRST {} {case}", first.sample_number());
        if matches!(case.as_str(), "hybrid" | "simulation") {
            let target = std::env::var("QA_TARGET")
                .unwrap_or_else(|_| "8".into())
                .parse::<u64>()
                .unwrap();
            let _ = wait_for(&app, target, 2).await;
            tabs(&mut app, &mut r, &out).await;
            exercises(&mut app, &mut r, &out).await;
        } else {
            match case.as_str() {
                "missing" => {
                    assert_eq!(value(&first, &app, "rx.cap_max"), None);
                    assert_eq!(value(&first, &app, "rx.cap_min"), Some(Value::Number(93.5)));
                    assert_eq!(value(&first, &app, GPU_FAN), Some(Value::Number(0.)));
                    assert_eq!(value(&first, &app, CPU_FAN), None);
                }
                "suspended" => {
                    assert_eq!(
                        value(&first, &app, "rx.status"),
                        Some(Value::Text("suspended".into()))
                    );
                    assert_eq!(value(&first, &app, "rx.power"), None);
                }
                "integrated" | "ultimate" | "invalid" | "unlabeled" | "wronglabel" => {}
                x => panic!("unknown fixture {x}"),
            }
            for page in [Page::Graphics, Page::Cooling, Page::Asus] {
                for surface in [Surface::Main, Surface::Quick] {
                    drop(app.update(Message::Navigate(surface, page)));
                    if page == Page::Graphics && surface == Surface::Quick {
                        drop(app.update(Message::Fold(surface, "Quick RX")));
                    }
                    draw(
                        &app,
                        surface,
                        tall(surface),
                        &mut r,
                        &out,
                        &format!("{page:?}"),
                        false,
                    );
                }
            }
            fixture_checks::run(&mut app, &mut r, &out, &case).await;
        }
        // Let in-flight work complete before checking the number of fixture reads.
        next_sample(&app).await;
        tokio::time::sleep(Duration::from_millis(40)).await;
        let last = app.session.telemetry.snapshot();
        verify_history(&last);
        println!(
            "LAST {} {} {}",
            last.sample_number(),
            last.trace("cpu.tctl").unwrap().len(),
            last.trace("apu.fast.value").unwrap().len()
        );
        drop(app);
        tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .unwrap()
            .unwrap();
    });
}

fn tall(surface: Surface) -> Size {
    match surface {
        Surface::Main => Size::new(1440., 1700.),
        Surface::Quick => Size::new(560., 3100.),
    }
}

async fn next_sample(app: &App) {
    let n = app.session.telemetry.snapshot().sample_number();
    let _ = wait_for(app, n + 1, 1).await;
}

async fn tabs(app: &mut App, r: &mut iced::Renderer, out: &Path) {
    let mut count = 0;
    for surface in [Surface::Main, Surface::Quick] {
        let (default, minimum, maximum) = match surface {
            Surface::Main => (Size::new(1100., 700.), Size::new(760., 420.), None),
            Surface::Quick => (
                Size::new(460., 510.),
                Size::new(360., 300.),
                Some(Size::new(640., 1040.)),
            ),
        };
        let mut sizes = vec![tall(surface), default, minimum];
        if let Some(sz) = maximum {
            sizes.push(sz);
        }
        for bounds in sizes {
            for (i, page) in Page::ALL.into_iter().enumerate() {
                click(app, surface, page, i, bounds, r);
                if bounds == tall(surface) {
                    next_sample(app).await;
                }
                draw(app, surface, bounds, r, out, &format!("{page:?}"), false);
                if bounds == minimum {
                    draw(
                        app,
                        surface,
                        bounds,
                        r,
                        out,
                        &format!("{page:?}-Bottom"),
                        true,
                    );
                }
                count += 1;
                tokio::time::sleep(Duration::from_millis(8)).await;
            }
        }
    }
    println!("NAVIGATION {count} tab hit tests, independent Quick and Main page selection");
}

// Hit-test from the live widget tree. Probe clicks are discarded unless they
// emit exactly the requested action. All interaction stays within fixtures.
fn hit(
    app: &App,
    r: &mut iced::Renderer,
    surface: Surface,
    want: &Message,
) -> Option<(u32, u32, Message)> {
    let id = if surface == Surface::Quick {
        app.quick.id
    } else {
        app.main.id
    }
    .unwrap();
    let size = tall(surface);
    let events = [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ];
    let mut frame = UserInterface::build(app.view(id), size, Cache::default(), r);
    for y in (126..size.height as u32).step_by(15) {
        for x in (24..size.width as u32).step_by(21) {
            let mut msgs = Vec::new();
            let cursor = mouse::Cursor::Available(Point::new(x as f32, y as f32));
            let _ = frame.update(&events, cursor, r, &mut clipboard::Null, &mut msgs);
            if msgs.len() == 1 && &msgs[0] == want {
                return Some((x, y, msgs.pop().unwrap()));
            }
        }
    }
    None
}
fn press(app: &mut App, r: &mut iced::Renderer, surface: Surface, want: Message) {
    let before = app.session.telemetry.snapshot();
    let (x, y, msg) =
        hit(app, r, surface, &want).unwrap_or_else(|| panic!("no button for {surface:?} {want:?}"));
    println!("CLICK {surface:?} ({x},{y}) {want:?}");
    drop(app.update(msg));
    assert!(Arc::ptr_eq(&before, &app.session.telemetry.snapshot()));
}

async fn exercises(app: &mut App, r: &mut iced::Renderer, out: &Path) {
    use Surface::{Main, Quick};
    let page = |app: &mut App, p| {
        for surface in [Main, Quick] {
            drop(app.update(Message::Navigate(surface, p)));
        }
    };
    for (p, h, qh) in [
        (Page::Processor, 1000., 2210.),
        (Page::Graphics, 1170., 562.),
        (Page::Cooling, 740., 810.),
        (Page::Asus, 700., 940.),
        (Page::Settings, 1120., 1760.),
    ] {
        page(app, p);
        next_sample(app).await;
        draw(
            app,
            Main,
            Size::new(1440., h),
            r,
            out,
            &format!("Full{p:?}"),
            false,
        );
        draw(
            app,
            Quick,
            Size::new(560., qh),
            r,
            out,
            &format!("Full{p:?}"),
            false,
        );
    }
    page(app, Page::Processor);
    next_sample(app).await;
    let gov = "CPU · Governor";
    press(
        app,
        r,
        Quick,
        Message::Edit(gov.into(), "performance".into()),
    );
    assert_eq!(app.session.profiles.current().draft[gov], "performance");
    assert!(!app.session.profiles.current().saved.contains_key(gov));
    press(app, r, Main, Message::ClearGroup("CPU · "));
    assert!(!app.session.profiles.current().draft.contains_key(gov));
    proc_events::run(app, r, out).await;
    press(
        app,
        r,
        Quick,
        Message::Fold(Quick, "Core readings and temperature history"),
    );
    draw(app, Quick, tall(Quick), r, out, "CoreDetails", false);
    next_sample(app).await;

    page(app, Page::Graphics);
    next_sample(app).await;
    press(app, r, Quick, Message::Fold(Quick, "Quick RX"));
    draw(
        app,
        Quick,
        Size::new(560., 1040.),
        r,
        out,
        "GraphicsRX",
        false,
    );
    let group = "RX 7700S (0000:03:00.0) · ";
    let cap = format!("{group}Power cap (W)");
    let mode = format!("{group}Performance mode");
    drop(app.update(Message::Edit(cap.clone(), "110".into())));
    press(app, r, Main, Message::SaveOne(cap.clone(), "110".into()));
    assert_eq!(app.session.profiles.current().saved[&cap], "110");
    assert!(!app.session.profiles.current().saved.contains_key(&mode));
    press(app, r, Quick, Message::Edit(mode.clone(), "low".into()));
    drop(app.update(Message::Edit(cap.clone(), "111.5".into())));
    press(app, r, Quick, Message::RefreshGraphics);
    next_sample(app).await;
    assert_eq!(app.session.profiles.current().draft[&cap], "111.5");
    draw(
        app,
        Quick,
        Size::new(560., 1040.),
        r,
        out,
        "InvalidCap",
        false,
    );
    press(app, r, Quick, Message::SaveOne(mode.clone(), "low".into()));
    assert_eq!(app.session.profiles.current().saved[&cap], "110");
    press(app, r, Main, Message::LoadGroup(group));
    assert_eq!(app.session.profiles.current().draft[&cap], "110");
    assert_eq!(app.session.profiles.current().draft[&mode], "low");
    press(
        app,
        r,
        Quick,
        Message::Manage(model::Manage::ClearActive(cap.clone())),
    );
    assert!(!app.session.profiles.current().saved.contains_key(&cap));
    assert_eq!(app.session.profiles.current().draft[&cap], "110");
    press(app, r, Main, Message::Manage(model::Manage::UndoActive));
    assert_eq!(app.session.profiles.current().saved[&cap], "110");
    println!("PASS X2 Graphics per-cap Clear and Undo across windows retain the draft");
    press(app, r, Main, Message::Fold(Main, "RX thresholds"));
    draw(app, Main, tall(Main), r, out, "Thresholds", false);
    page(app, Page::Cooling);
    next_sample(app).await;
    press(app, r, Quick, Message::Fold(Quick, "GPU fan"));
    drag_curve(app, r);
    draw(app, Quick, tall(Quick), r, out, "Drag", false);
    let key = "Cooling · GPU fan";
    press(app, r, Quick, Message::SaveOne(key.into(), "Auto".into()));
    assert_eq!(app.session.profiles.current().saved[key], "Auto");
    assert!(
        !app.session
            .profiles
            .current()
            .saved
            .contains_key("Cooling · CPU fan")
    );
    press(app, r, Main, Message::Fold(Main, "GPU fan"));
    draw(app, Main, tall(Main), r, out, "Auto", false);
    page(app, Page::Asus);
    next_sample(app).await;
    press(app, r, Main, Message::RefreshAsus);
    use telemetry::GpuMode::{Hybrid, Ultimate};
    press(app, r, Quick, Message::PreviewGpu(Some((Hybrid, Ultimate))));
    draw(app, Main, tall(Main), r, out, "Preview", false);
    assert_eq!(
        app.session
            .telemetry
            .snapshot()
            .gpu_mode(Instant::now(), app.demand()),
        Some(Hybrid)
    );
    press(app, r, Main, Message::PreviewGpu(None));
    assert!(app.session.gpu_preview.is_none());
    let light = "Keyboard · Brightness";
    press(app, r, Quick, Message::Edit(light.into(), "High".into()));
    assert_eq!(app.session.profiles.current().draft[light], "High");
    press(app, r, Main, Message::ClearGroup("Keyboard · "));
    assert!(!app.session.profiles.current().draft.contains_key(light));
    page(app, Page::Settings);
    next_sample(app).await;
    draw(app, Main, tall(Main), r, out, "Profile", false);
    draw(app, Quick, tall(Quick), r, out, "Profile", false);
    press(
        app,
        r,
        Main,
        Message::Manage(model::Manage::Clear(Some(cap.clone()))),
    );
    assert!(!app.session.profiles.current().saved.contains_key(&cap));
    assert_eq!(app.session.profiles.current().draft[&cap], "110");
    press(app, r, Quick, Message::Fold(Quick, "Manage profiles"));
    press(app, r, Quick, Message::Manage(model::Manage::Undo));
    assert_eq!(app.session.profiles.current().saved[&cap], "110");
    let previous = app.session.profiles.current().name.clone();
    drop(app.update(Message::SelectProfile("Performance".into())));
    assert_eq!(app.session.profiles.current().name, "Performance");
    assert!(!app.session.profiles.current().saved.contains_key(&cap));
    drop(app.update(Message::SelectProfile(previous)));
    assert_eq!(app.session.profiles.current().saved[&cap], "110");
    press(app, r, Quick, Message::Manage(model::Manage::Duplicate));
    assert_eq!(app.session.profiles.list.len(), 4);
    assert_eq!(app.session.profiles.active, 1);
    press(app, r, Main, Message::Manage(model::Manage::Clear(None)));
    assert!(app.session.profiles.list[3].saved.is_empty());
    press(app, r, Quick, Message::Manage(model::Manage::Undo));
    assert_eq!(app.session.profiles.list[3].saved[&cap], "110");
    press(app, r, Quick, Message::Record(Quick));
    use iced::keyboard::{
        Event as K, Key, Location, Modifiers,
        key::{Code, Physical},
    };
    let combo = |id, repeat| {
        Message::Key(
            id,
            K::KeyPressed {
                key: Key::Character("d".into()),
                modified_key: Key::Character("d".into()),
                physical_key: Physical::Code(Code::KeyD),
                location: Location::Standard,
                modifiers: Modifiers::ALT,
                text: None,
                repeat,
            },
        )
    };
    let main = app.main.id.unwrap();
    let quick = app.quick.id.unwrap();
    drop(app.update(combo(main, false)));
    assert_eq!(app.session.recording.as_deref(), Some(""));
    drop(app.update(Message::Navigate(Main, Page::Dashboard)));
    drop(app.update(Message::Sources(Main)));
    assert_eq!(app.session.recording_surface, Some(Quick));
    drop(app.update(combo(quick, false)));
    drop(app.update(Message::Navigate(Main, Page::Settings)));
    assert_eq!(app.session.recording.as_deref(), Some("Alt+D"));
    draw(app, Quick, tall(Quick), r, out, "Shortcut", false);
    press(app, r, Quick, Message::AcceptKey);
    assert_eq!(app.session.quick.shortcut, "Alt+D");
    drop(app.update(combo(quick, true)));
    assert!(app.quick.id.is_some());
    press(app, r, Main, Message::Record(Main));
    drop(app.update(Message::Navigate(Quick, Page::Graphics)));
    assert_eq!(app.session.recording_surface, Some(Main));
    drop(app.update(Message::Navigate(Quick, Page::Settings)));
    press(app, r, Main, Message::CancelKey);
    println!("PASS S3 keyboard input and navigation outside the recording window preserve capture");
    assert_eq!(app.session.quick.shortcut, "Alt+D");
    press(app, r, Quick, Message::ClearKey);
    assert!(app.session.quick.shortcut.is_empty());
    press(app, r, Quick, Message::Fold(Quick, "Manage profiles"));
    press(app, r, Quick, Message::Fold(Quick, "Window size"));
    draw(app, Quick, tall(Quick), r, out, "Placement", false);
    press(app, r, Quick, Message::Fold(Quick, "Window size"));
    press(app, r, Quick, Message::Fold(Quick, "Desktop details"));
    press(app, r, Quick, Message::Fold(Quick, "Inventory"));
    press(app, r, Main, Message::Fold(Main, "Setup guide"));
    press(app, r, Quick, Message::Recheck);
    draw(app, Quick, tall(Quick), r, out, "Inventory", false);
    draw(app, Main, tall(Main), r, out, "Helper", false);
    page(app, Page::Graphics);
    // Supply a fresh sample after synchronous Settings event probes.
    next_sample(app).await;
    press(app, r, Quick, Message::Fold(Quick, "GPU details"));
    draw(app, Quick, tall(Quick), r, out, "Details", false);
    page(app, Page::Dashboard);
    next_sample(app).await;
    const PROBLEM: &str = "Simulated settings error · local file unavailable";
    app.session.error = Some(PROBLEM.into());
    for surface in [Main, Quick] {
        let size = if surface == Main {
            Size::new(1100., 700.)
        } else {
            Size::new(560., 1040.)
        };
        app.session.error = None;
        draw(app, surface, size, r, out, "DashboardBaseline", false);
        app.session.error = Some(PROBLEM.into());
        draw(app, surface, size, r, out, "DashboardError", false);
        drop(app.update(Message::Sources(surface)));
        assert_eq!(app.session.error.as_deref(), Some(PROBLEM));
        app.session.error = None;
        draw(app, surface, size, r, out, "SourcesBaseline", false);
        app.session.error = Some(PROBLEM.into());
        draw(app, surface, size, r, out, "SourcesError", false);
        assert!(app.session.error.is_some());
    }
    app.session.error = None;
    println!(
        "REQUESTS shared CPU draft and revert, cap-only save, invalid cap isolated, mode-only save, refresh, discard, thermal details, GPU fan Auto, settings"
    );
}

// Locate the leftmost handle by its interaction hint. Drag it past every
// neighbor. No draft message may leave the widget until release.
fn drag_curve(app: &mut App, r: &mut iced::Renderer) {
    use iced_runtime::user_interface::State;
    let mut frame = UserInterface::build(
        app.view(app.quick.id.unwrap()),
        tall(Surface::Quick),
        Cache::default(),
        r,
    );
    let mut msgs = vec![];
    let mut origin = None;
    'scan: for x in (70..490).step_by(9) {
        for y in (210..1600).step_by(12) {
            let p = Point::new(x as f32, y as f32);
            let (state, _) = frame.update(
                &[],
                mouse::Cursor::Available(p),
                r,
                &mut clipboard::Null,
                &mut msgs,
            );
            if matches!(
                state,
                State::Updated {
                    mouse_interaction: mouse::Interaction::Grab,
                    ..
                }
            ) {
                origin = Some(p);
                break 'scan;
            }
        }
    }
    let start = origin.expect("No editable cooling curve in Quick");
    let end = Point::new(510., start.y - 230.);
    for (event, point) in [
        (mouse::Event::ButtonPressed(mouse::Button::Left), start),
        (mouse::Event::CursorMoved { position: end }, end),
    ] {
        let _ = frame.update(
            &[Event::Mouse(event)],
            mouse::Cursor::Available(point),
            r,
            &mut clipboard::Null,
            &mut msgs,
        );
        assert!(msgs.is_empty(), "early drag commit {msgs:?}");
    }
    let _ = frame.update(
        &[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))],
        mouse::Cursor::Available(end),
        r,
        &mut clipboard::Null,
        &mut msgs,
    );
    drop(frame);
    assert!(
        matches!(msgs.as_slice(),[Message::SaveOne(k,v)] if k=="Cooling · GPU fan" && v.matches("100%").count()==8),
        "{start:?} -> {end:?}, {msgs:?}"
    );
    println!("DRAG {start:?} -> {end:?}, only on release, {msgs:?}");
    drop(app.update(msgs.pop().unwrap()));
}
~~~

### Input processor.rs

~~~rust
// Real application event path, retains Iced's cache across input events, including resize.
use super::*;
use iced::keyboard::{
    Event as K, Key, Location, Modifiers,
    key::{Code, Physical},
};

fn digit(s: &str) -> Event {
    Event::Keyboard(K::KeyPressed {
        key: Key::Character(s.into()),
        modified_key: Key::Character(s.into()),
        physical_key: Physical::Code(if s == "6" { Code::Digit6 } else { Code::Digit7 }),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: Some(s.into()),
        repeat: false,
    })
}

fn slide(app: &mut App, r: &mut iced::Renderer, surface: Surface, key: &str) {
    let id = if surface == Surface::Main {
        app.main.id
    } else {
        app.quick.id
    }
    .unwrap();
    let bounds = if surface == Surface::Main {
        Size::new(1100., 700.)
    } else {
        Size::new(560., 1000.)
    };
    let y = {
        let mut frame = UserInterface::build(app.view(id), bounds, Cache::default(), r);
        let click = [
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ];
        (125..bounds.height as u32)
            .step_by(6)
            .find(|&y| {
                let mut messages = vec![];
                let _ = frame.update(
                    &click,
                    mouse::Cursor::Available(Point::new(130., y as f32)),
                    r,
                    &mut clipboard::Null,
                    &mut messages,
                );
                matches!(messages.as_slice(),[Message::Edit(k,_)] if k==key)
            })
            .unwrap_or_else(|| panic!("Slider unavailable on {surface:?} for {key}")) as f32
    };
    let mut cache = Cache::default();
    let mut path = Vec::new();
    for (step, x) in [130., 170., 335., 335.].into_iter().enumerate() {
        let point = Point::new(x, y);
        let ev = Event::Mouse(match step {
            0 => mouse::Event::ButtonPressed(mouse::Button::Left),
            3 => mouse::Event::ButtonReleased(mouse::Button::Left),
            _ => mouse::Event::CursorMoved { position: point },
        });
        let mut frame = UserInterface::build(app.view(id), bounds, cache, r);
        let mut messages = vec![];
        let _ = frame.update(
            &[ev],
            mouse::Cursor::Available(point),
            r,
            &mut clipboard::Null,
            &mut messages,
        );
        cache = frame.into_cache();
        if step == 3 {
            assert!(messages.is_empty());
            break;
        }
        let [Message::Edit(changed, raw)] = messages.as_slice() else {
            panic!("Lost first drag, {surface:?} {key} step {step} {messages:?}")
        };
        assert_eq!(changed, key);
        path.push(raw.parse::<u32>().unwrap());
        drop(app.update(messages.pop().unwrap()));
    }
    assert!(
        path.windows(2).all(|w| w[0] < w[1]),
        "{key} values {path:?}"
    );
    println!("PASS P4 {surface:?} first drag {key} y={y}, x=130→170→335: {path:?}");
    drop(app.update(Message::ClearGroup("CPU · ")));
}

// Find a textbox at the smaller user-visible size by probing actual UI controls.
// Discard probe messages. Only dispatch once the message is for the requested field.
fn focus(app: &mut App, r: &mut iced::Renderer, out: &Path, key: &str, tag: &str) {
    let id = app.quick.id.unwrap();
    let start = Size::new(560., 1000.);
    let (mut cache, p) = {
        let mut frame = UserInterface::build(app.view(id), start, Cache::default(), r);
        let mut hit = None;
        'seek: for pass in 0..3 {
            if pass != 0 {
                let mut messages = vec![];
                let _ = frame.update(
                    &[Event::Mouse(mouse::Event::WheelScrolled {
                        delta: mouse::ScrollDelta::Pixels { x: 0., y: -515. },
                    })],
                    mouse::Cursor::Available(Point::new(14., 925.)),
                    r,
                    &mut clipboard::Null,
                    &mut messages,
                );
                assert!(messages.is_empty());
            }
            for y in (200..980).step_by(11) {
                let p = Point::new(92., y as f32);
                let mut messages = vec![];
                let _ = frame.update(
                    &[
                        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                        digit("6"),
                    ],
                    mouse::Cursor::Available(p),
                    r,
                    &mut clipboard::Null,
                    &mut messages,
                );
                if messages == [Message::Edit(key.into(), "6".into())] {
                    hit = Some((p, messages.pop().unwrap()));
                    break 'seek;
                }
            }
        }
        let (p, msg) = hit.unwrap_or_else(|| panic!("Missing text input for {key}"));
        let cache = frame.into_cache();
        drop(app.update(msg));
        (cache, p)
    };
    for (idx, w) in [560., 600., 560.].into_iter().enumerate() {
        let bounds = Size::new(w, 1000.);
        if idx > 0 {
            let mut frame = UserInterface::build(app.view(id), bounds, cache, r);
            let mut messages = vec![];
            let _ = frame.update(
                &[
                    Event::Mouse(mouse::Event::CursorMoved { position: p }),
                    digit("7"),
                ],
                mouse::Cursor::Available(p),
                r,
                &mut clipboard::Null,
                &mut messages,
            );
            cache = frame.into_cache();
            let expected = if idx == 1 { "67" } else { "677" };
            assert_eq!(
                messages,
                [Message::Edit(key.into(), expected.into())],
                "Input after resize {w}"
            );
            drop(app.update(messages.pop().unwrap()));
            assert_eq!(app.session.profiles.current().draft.len(), 1);
        }
        let mut frame = UserInterface::build(app.view(id), bounds, cache, r);
        frame.draw(
            r,
            &iced::Theme::Dark,
            &Style::default(),
            mouse::Cursor::Unavailable,
        );
        let rgba = r.screenshot(Size::new(w as u32, 1000), 1., ui::BACKGROUND);
        let name = format!("Quick-Reflow{tag}{idx}-{w}x1000.rgba");
        fs::write(out.join(&name), rgba).unwrap();
        println!("DRAW {name}");
        cache = frame.into_cache();
    }
    assert_eq!(app.session.profiles.current().draft[key], "677");
    println!("PASS P1 Quick {key} {p:?} focus retained at 560→600→560 × 1000, 6→67→677");
    drop(app.update(Message::ClearGroup("RyzenAdj · ")));
}

pub(super) async fn run(app: &mut App, r: &mut iced::Renderer, out: &Path) {
    use Surface::{Main, Quick};
    let floor = "CPU · Frequency floor (MHz)";
    let ceiling = "CPU · Frequency ceiling (MHz)";
    for surface in [Main, Quick] {
        for key in [floor, ceiling] {
            slide(app, r, surface, key);
        }
    }
    focus(app, r, out, "RyzenAdj · PPT slow (W)", "Slow");
    focus(app, r, out, "RyzenAdj · Skin control power (W)", "Skin");
    next_sample(app).await;
    let save = Message::SaveGroup("CPU · ");
    let clear = Message::ClearGroup("CPU · ");
    let edit = |k: &str, v: &str| Message::Edit(k.into(), v.into());
    drop(app.update(edit(floor, "4200")));
    press(app, r, Main, save.clone());
    press(app, r, Quick, clear.clone());
    drop(app.update(edit(ceiling, "3000")));
    for surface in [Main, Quick] {
        assert!(hit(app, r, surface, &save).is_none());
        draw(app, surface, tall(surface), r, out, "FloorConflict", false);
    }
    drop(app.update(save.clone()));
    let profile = app.session.profiles.current();
    assert_eq!(profile.saved[floor], "4200");
    assert_eq!(profile.draft[ceiling], "3000");
    assert!(!profile.saved.contains_key(ceiling));
    println!(
        "PASS P2 both windows block 4200/3000 MHz and preserve the saved floor and pending ceiling"
    );
    press(app, r, Main, clear.clone());
    press(
        app,
        r,
        Main,
        Message::Manage(model::Manage::ClearActive(floor.into())),
    );
    next_sample(app).await;
    let gov = "CPU · Governor";
    let epp = "CPU · EPP";
    press(app, r, Main, edit(gov, "performance"));
    press(app, r, Main, save.clone());
    press(app, r, Main, clear.clone());
    press(app, r, Quick, edit(epp, "power"));
    for surface in [Main, Quick] {
        assert!(hit(app, r, surface, &save).is_none());
        draw(app, surface, tall(surface), r, out, "EppConflict", false);
    }
    assert_eq!(app.session.profiles.current().saved[gov], "performance");
    assert_eq!(app.session.profiles.current().draft[epp], "power");
    press(app, r, Quick, edit(gov, "powersave"));
    press(app, r, Quick, save);
    assert_eq!(app.session.profiles.current().saved[gov], "powersave");
    assert_eq!(app.session.profiles.current().saved[epp], "power");
    println!(
        "PASS P3 both windows block saved Performance and pending Power EPP, explicit Powersave saves both requests"
    );
    press(app, r, Main, clear);
    press(
        app,
        r,
        Quick,
        Message::Manage(model::Manage::ClearActive(epp.into())),
    );
    press(
        app,
        r,
        Main,
        Message::Manage(model::Manage::ClearActive(gov.into())),
    );
    assert!(app.session.profiles.current().saved.is_empty());
    let power = "RyzenAdj · PPT slow (W)";
    drop(app.update(edit(power, "14.125")));
    press(app, r, Quick, Message::SaveGroup("RyzenAdj · "));
    press(
        app,
        r,
        Main,
        Message::Manage(model::Manage::ClearActive(power.into())),
    );
    assert!(!app.session.profiles.current().saved.contains_key(power));
    assert_eq!(app.session.profiles.current().draft[power], "14.125");
    press(app, r, Quick, Message::Manage(model::Manage::UndoActive));
    assert_eq!(app.session.profiles.current().saved[power], "14.125");
    press(
        app,
        r,
        Quick,
        Message::Manage(model::Manage::ClearActive(power.into())),
    );
    drop(app.update(Message::ClearGroup("RyzenAdj · ")));
    println!("PASS X2 RyzenAdj per-setting Clear and Undo across windows retain the draft");
}
~~~

### Input fixtures.rs

~~~rust
// Fault injection is confined to synthetic, pre-generated read-only fixture trees.
// Run the same controls in both windows. All profile changes remain in memory.
use super::*;
use Surface::{Main, Quick};
fn page(app: &mut App, p: Page) {
    for surface in [Main, Quick] {
        drop(app.update(Message::Navigate(surface, p)));
    }
}
fn edit(k: &str, v: &str) -> Message {
    Message::Edit(k.into(), v.into())
}
pub(super) async fn run(app: &mut App, r: &mut iced::Renderer, out: &Path, case: &str) {
    let entry = |k: &str, v: &str| (k.to_owned(), v.to_owned());
    let brightness = "Keyboard · Brightness";
    let effect = "Keyboard · Effect";
    let speed = "Keyboard · Speed";
    let save = Message::SaveGroup("CPU · ");
    let smt = "CPU · SMT";
    if case == "missing" {
        page(app, Page::Asus);
        next_sample(app).await;
        for surface in [Main, Quick] {
            assert!(hit(app, r, surface, &edit(brightness, "High")).is_none());
        }
        drop(app.update(edit(brightness, "High"))); // Previously edited before max_brightness dropped out.
        press(app, r, Main, edit(effect, "Strobing"));
        press(
            app,
            r,
            Quick,
            Message::SaveKeyboard(vec![entry(effect, "Strobing")]),
        );
        let p = app.session.profiles.current();
        assert_eq!(p.draft[brightness], "High");
        assert!(!p.draft.contains_key(effect));
        assert_eq!(p.saved[effect], "Strobing");
        assert!(!p.saved.contains_key(brightness));
        println!(
            "PASS A2 both windows block High without max_brightness, animation-only save preserves the blocked brightness draft"
        );
        page(app, Page::Processor);
        next_sample(app).await;
        drop(app.update(edit("CPU · Frequency ceiling (MHz)", "3100")));
        for surface in [Main, Quick] {
            assert!(hit(app, r, surface, &save).is_none());
            draw(app, surface, tall(surface), r, out, "MissingFloor", false);
        }
        drop(app.update(Message::ClearGroup("CPU · ")));
        press(app, r, Main, edit(smt, "Off"));
        press(app, r, Quick, save.clone());
        assert_eq!(app.session.profiles.current().saved[smt], "Off");
        println!(
            "PASS P5 both windows reject a ceiling when the floor is unavailable, SMT saves independently"
        );
    }
    if matches!(case, "unlabeled" | "wronglabel") {
        let s = app.session.telemetry.snapshot();
        assert_eq!(value(&s, app, "rx.power"), None);
        assert_eq!(value(&s, app, "rx.cap_min"), Some(Value::Number(93.5)));
        assert_eq!(value(&s, app, "rx.cap_max"), Some(Value::Number(128.75)));
        page(app, Page::Graphics);
        next_sample(app).await;
        let cap = "RX 7700S (0000:03:00.0) · Power cap (W)";
        drop(app.update(edit(cap, "110")));
        for surface in [Main, Quick] {
            assert!(hit(app, r, surface, &Message::SaveOne(cap.into(), "110".into())).is_none());
            draw(app, surface, tall(surface), r, out, "Unverified", false);
        }
        println!(
            "PASS G1 {case} direct RX cap bounds retained, no verified draw or cap save in either window"
        );
        page(app, Page::Processor);
        next_sample(app).await;
        if case == "unlabeled" {
            drop(app.update(edit("CPU · Frequency ceiling (MHz)", "3100")));
            assert!(hit(app, r, Main, &save).is_none());
            drop(app.update(Message::ClearGroup("CPU · ")));
        }
        press(app, r, Quick, edit(smt, "Off"));
        press(app, r, Main, save);
        assert_eq!(app.session.profiles.current().saved[smt], "Off");
        println!("PASS P5 {case} SMT save independent of unavailable or inverted limits");
    }
    if case == "unlabeled" {
        page(app, Page::Asus);
        next_sample(app).await;
        press(app, r, Main, edit(effect, "Breathing"));
        press(app, r, Quick, edit(speed, "Medium"));
        press(
            app,
            r,
            Main,
            Message::SaveKeyboard(vec![entry(effect, "Breathing"), entry(speed, "Medium")]),
        );
        let p = app.session.profiles.current();
        assert!(!p.draft.contains_key(effect) && !p.draft.contains_key(speed));
        press(app, r, Quick, edit(brightness, "High"));
        press(
            app,
            r,
            Quick,
            Message::SaveKeyboard(vec![entry(brightness, "High")]),
        );
        let p = app.session.profiles.current();
        assert!(!p.draft.contains_key(brightness));
        assert_eq!(p.saved[brightness], "High");
        assert_eq!(p.saved[effect], "Breathing");
        assert_eq!(p.saved[speed], "Medium");
        draw(app, Main, tall(Main), r, out, "BrightnessOnly", false);
        press(
            app,
            r,
            Quick,
            Message::Manage(model::Manage::ClearActive(brightness.into())),
        );
        assert!(
            !app.session
                .profiles
                .current()
                .saved
                .contains_key(brightness)
        );
        press(app, r, Main, Message::Manage(model::Manage::UndoActive));
        assert_eq!(app.session.profiles.current().saved[brightness], "High");
        press(
            app,
            r,
            Main,
            Message::Manage(model::Manage::ClearActive(effect.into())),
        );
        press(app, r, Quick, edit(brightness, "Med"));
        press(
            app,
            r,
            Main,
            Message::SaveKeyboard(vec![entry(brightness, "Med")]),
        );
        let p = app.session.profiles.current();
        assert_eq!(p.saved[brightness], "Med");
        assert_eq!(p.saved[speed], "Medium");
        assert!(!p.saved.contains_key(effect));
        println!(
            "PASS A1/X2 no RGB readback, brightness-only save retained effect and speed, inline Clear/Undo across windows"
        );
    }
    if case == "wronglabel" {
        page(app, Page::Cooling);
        let fan = "Cooling · CPU fan";
        app.session
            .profiles
            .current_mut()
            .saved
            .insert(fan.into(), "Custom · corrupt".into());
        for surface in [Main, Quick] {
            assert!(hit(app, r, surface, &Message::Fold(surface, "Fan PWM preview")).is_none());
            draw(app, surface, tall(surface), r, out, "Malformed", false);
        }
        press(app, r, Quick, Message::SaveOne(fan.into(), String::new()));
        assert!(!app.session.profiles.current().saved.contains_key(fan));
        println!("PASS C1 malformed fan has no PWM action in Main or Quick, then cleared in Quick");
    }
}
~~~

### Input compile.sh

~~~sh
#!/bin/bash
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
cd "$BUILD"
set -o pipefail
profile=${1:-release}
case "$profile" in
  release) flags=('--release');;
  debug) flags=();;
  *) exit 2;;
esac
test "$PWD" = "$BUILD"
if [[ -n "${2:-}" ]]; then
  inputs=$(realpath "$2")
else
  inputs=$HERE/tests-$profile.json
  cargo test --workspace --offline "${flags[@]}" --no-run --message-format=json > "$inputs"
fi
mkdir -p "$BUILD/target/qa/h007"
cat > "$BUILD/target/qa/h007/render_app.rs" <<EOF
include!("$BUILD/src/main.rs");
#[path="$HERE/render.rs"]
mod offline_render;
EOF
python3 - "$inputs" "$BUILD" "$profile" <<'PY'
import json,subprocess,sys,pathlib
path=pathlib.Path(sys.argv[2])
profile=sys.argv[3]
artifacts=[json.loads(line) for line in open(sys.argv[1])]
deps,={pathlib.Path(f).parent for item in artifacts
       if item.get('target',{}).get('name')=='iced'
       for f in item['filenames'] if f.endswith('.rlib')}
assert deps.is_relative_to(path/'target') and deps.parts[-2:]==(profile,'deps'),deps
print('Using QA build dependencies from',deps,flush=True)
args=['rustc','--test','--edition=2024','-L','dependency='+str(deps),'-C','debuginfo=0']
if profile=='release':args+=['-C','opt-level=2']
wanted=set('fa617nt_telemetry iced iced_tiny_skia iced_runtime zbus ksni tokio'.split())
for data in artifacts:
 if data.get('target',{}).get('name') in wanted:
  tag=data['target']['name']
  libs=[f for f in data['filenames'] if f.endswith('.rlib') and pathlib.Path(f).parent==deps]
  if libs:
   args+=['--extern',tag+'='+libs[0]]
   wanted.remove(tag)
assert not wanted,wanted
subprocess.run(args+['target/qa/h007/render_app.rs','-o','target/qa/h007/render-'+profile],check=True)
PY
sha256sum "target/qa/h007/render-$profile"
~~~

### Input pixels.py

~~~python
"""Pixel-level content checks for the offscreen desktop and Quick captures."""
from pathlib import Path
from PIL import Image
import numpy as np,sys

root=Path(sys.argv[1])
for sub in sorted(root.glob('*-screens')):
    if sub.name not in {'hybrid-screens','simulation-screens'}:
        continue
    for window,size,top in [('Main','1440x1700',145),('Quick','560x3100',190)]:
        for page in ['Processor','Graphics','Cooling','Asus','Settings']:
            path=sub/f'{window}-{page}-{size}.png'
            im=np.asarray(Image.open(path).convert('RGB'))
            foreground=im[top:,:,1]>120
            rows=np.nonzero(foreground.sum(axis=1)>3)[0]
            assert len(rows)>55,(path,'missing body')
            print(path.name,'bright pixels',int(foreground.sum()),'last populated row',rows.max()+top)
            if foreground[-20:].any():
                print('Review bottom edge',path)
            assert not foreground[:,:6].any() and not foreground[:,-6:].any(),(path,'horizontal overflow')
            if page=='Graphics':
                for name,tint in [('Radeon','c8a7ff'),('RX','44e4d7')]:
                    if name=='RX' and window=='Quick':continue
                    color=np.array(list(bytes.fromhex(tint)),dtype='int16')
                    count=(np.max(abs(im[top:]-color),axis=2)<32).sum()
                    assert count>10,(path,name,count)
    rx=Image.open(sub/'Quick-GraphicsRX-560x1040.png')
    invalid=Image.open(sub/'Quick-InvalidCap-560x1040.png')
    assert np.any(np.asarray(rx)!=np.asarray(invalid))
    print('PASS',sub.name,'body and margin checks, separate GPU metrics, distinct invalid-cap capture')
    def rgb(name):
        return np.asarray(Image.open(sub/name).convert("RGB"), dtype=np.int16)
    # Require the alert text itself to be visible in the final window rows.
    for window,size in [('Main','1100x700'),('Quick','560x1040')]:
        for label in ['Dashboard','Sources']:
            baseline=rgb(f'{window}-{label}Baseline-{size}.png')[-70:,:,:]
            warning=rgb(f'{window}-{label}Error-{size}.png')[-70:,:,:]
            amber=np.array([242,201,141])
            changed=np.max(abs(warning-baseline),axis=2)>20
            added=(np.max(abs(warning-amber),axis=2)<40)&changed
            assert added.sum()>65,(window,label,added.sum())
            print("PASS S2",window,label,"visible warning pixels",int(added.sum()))
    # Check both compact and minimum Quick chrome against the bottom scroll result.
    for page in ['Dashboard','Processor','Graphics','Cooling','Asus','Settings']:
        top=rgb(f'Quick-{page}-360x300.png')
        bottom=rgb(f'Quick-{page}-Bottom-360x300.png')
        assert np.array_equal(top[:109],bottom[:109]),(page,'Quick header changed with scroll')
        assert (top[28:48,35:138,1]>110).sum()>18,(page,'missing helper status line')
    print("PASS Q1 all six minimum-width Quick headers retained the status line after scrolling")
    # Both expanded views must render additional data below their collapsed counterparts.
    for collapsed,expanded in [('Processor','CoreDetails'),('Settings','Placement')]:
        def end(label):
            im=rgb(f'Quick-{label}-560x3100.png')
            return np.nonzero((im[:,:,1]>120).sum(axis=1)>3)[0].max()
        a,b=end(collapsed),end(expanded)
        assert b>a+85,(collapsed,a,b)
        print("PASS Q2",collapsed,"last populated row",int(a),"expanded",int(b))
~~~

### Input render.py

~~~python
"""Fixture and simulation verification of the unmodified application root."""
from pathlib import Path
import sys, os, tempfile, hashlib, ctypes, time, subprocess, json
sys.dont_write_bytecode=True
base=Path(__file__).resolve().parent
testbranch=Path(os.environ['TEST']).resolve()
from run import make,digest,Watch,rx,ig,rh,ih,tach,cpu
from PIL import Image
assert Path.cwd().resolve()==testbranch
binary=Path(sys.argv[1]).resolve()
assert binary.is_file()
folder=Path(tempfile.mkdtemp(dir=base,prefix='render-'))
print(folder,flush=True)

def prepare(case):
    if case=='simulation':return None
    root=make(folder,case)
    def replace(field,data):
        p=root/field
        p.unlink()
        p.write_text(data+'\n')
        p.chmod(0o444)
    if case=='unlabeled':
        (root/(rh+'/power1_label')).unlink()
        (root/'sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight/kbd_rgb_mode').unlink()
        replace(cpu+'/cpufreq/policy0/cpuinfo_min_freq','0')
    if case=='wronglabel':
        replace(rh+'/power1_label','Unexpected')
        replace(cpu+'/cpufreq/policy0/scaling_min_freq','4400000')
        replace(cpu+'/cpufreq/policy0/scaling_max_freq','3100000')
    if case=='missing':
        (root/'sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight/max_brightness').unlink()
        (root/(cpu+'/cpufreq/policy0/scaling_min_freq')).unlink()
        (root/(tach+'/fan1_input')).unlink()
        replace(tach+'/fan2_input','0')
        replace(rh+'/power1_average','0')
        replace(rx+'/gpu_busy_percent','0')
        (root/(rh+'/power1_cap_max')).unlink()
        report=(root/'ryzenadj.txt').read_text()
        replace('ryzenadj.txt','\n'.join(line for line in report.splitlines() if 'PPT VALUE FAST' not in line))
    return root

def unpack(out,total):
    renders=0
    for path in out.glob('*.rgba'):
        dims=tuple(map(int,path.stem.split('-')[-1].split('x')))
        img=Image.frombytes('RGBA',dims,path.read_bytes())
        assert img.getchannel('A').getextrema()==(255,255)
        rgb=img.convert('RGB')
        assert len(rgb.getcolors(1<<18))>100,(path,'low-variation frame')
        rgb.save(path.with_suffix('.png'))
        path.unlink()
        renders+=1
    assert renders==total,(renders,total)

def run(case):
    root=prepare(case)
    out=folder/(case+'-screens')
    env=dict(os.environ, QA_CASE=case, QA_OUTPUT=str(out), TMPDIR=str(folder), XDG_CONFIG_HOME=str(folder/('config-'+case)))
    if root:
        env['QA_FIXTURE']=str(root.resolve())
        files=digest(root)
        w=Watch(root)
        wd=ctypes.CDLL(None,use_errno=True).inotify_add_watch(w.fd,os.fsencode(root),0xffe)
        assert wd>=0
        w.paths[wd]='.'
    start=time.monotonic()
    p=subprocess.Popen([str(binary),'offline_render::render_windows','--exact','--nocapture','--test-threads=1'],text=True,stdout=subprocess.PIPE,cwd=testbranch,env=env)
    samples=None
    total=0
    for line in p.stdout:
        if root:w.poll()
        if 'DRAW ' in line:
            total+=1
            continue
        if line.startswith('LAST '):
            samples,native,apu=map(int,line.split()[1:])
            assert native==min(120,samples)
        print(line.strip(),flush=True)
    status=p.wait(timeout=15)
    elapsed=time.monotonic()-start
    if root:w.close()
    unpack(out,total)
    assert status==0 and samples,(case,status,samples)
    if root:
        obs=w.opens
        (folder/(case+'.json')).write_text(json.dumps(dict(elapsed=elapsed,opens=obs,writes=w.writes,samples=samples,history=native,apu=apu),indent=2))
        assert digest(root)==files, 'contents changed'
        assert not w.writes, w.writes
        for k in ['sys/class/hwmon/hwmon1/temp2_input',ig+'/power/runtime_status',ih+'/temp1_input',cpu+'/cpufreq/policy0/scaling_cur_freq','proc/stat']:
            assert obs[k]==samples,(case,k,samples,obs[k])
        keys=[rx+'/power/runtime_status',tach+'/fan1_input',tach+'/fan2_input','ryzenadj.txt']
        for k in keys:
            path='./ryzenadj.txt' if k=='ryzenadj.txt' else k
            expected=apu if k=='ryzenadj.txt' else 0 if case=='missing' and k.endswith('fan1_input') else samples
            assert obs[path]==expected,(case,path,expected,obs[path])
        for k,v in obs.items():
            assert v<=samples,(case,k,v,samples)
            assert not any(c in k for c in ('/drm/','boot_vga','/smn')),k
            if case=='suspended':assert not k.startswith(rh+'/'),k
        for file in ['power1_average','power1_cap_default','power1_cap','power1_cap_min','power1_cap_max','temp1_input']:
            wanted=0 if case=='suspended' or (case=='missing' and file=='power1_cap_max') else samples
            assert obs[rh+'/'+file]==wanted,(case,file,wanted,obs[rh+'/'+file])
        print(f'PASS {case}, {samples} native samples, {native} native history, {apu} APU reports, {len(files)} untouched files, {sum(obs.values())} opens and no application writes in {elapsed:.3f} s',flush=True)
    else:
        print(f'PASS {case}, {samples} native samples, {native} native history, {apu} APU points in {elapsed:.3f} s',flush=True)

    assert total>=6
    if case in ['simulation','hybrid']:
        names=['Dashboard','Processor','Graphics','Cooling','Asus','Settings']
        for win in ['Main','Quick']:
            sizes=[p.stem.rsplit('-',1)[1] for p in out.glob(f'{win}-Dashboard-*.png') if '-Bottom-' not in p.name]
            assert len(sizes)>=3
            for sz in sorted(sizes):
                reads=[hashlib.sha256((out/f'{win}-{name}-{sz}.png').read_bytes()).hexdigest() for name in names]
                assert len(set(reads))==6
                if (out/f'{win}-Dashboard-Bottom-{sz}.png').is_file():
                    for i,name in enumerate(names):
                        scrolled=out/f'{win}-{name}-Bottom-{sz}.png'
                        assert reads[i]!=hashlib.sha256(scrolled.read_bytes()).hexdigest(),(win,sz,name)
                print(f'PASS {win}, {sz} all 6 tabs clickable and distinct')
    print(f'PASS {case} {total} images, {out}',flush=True)

for case in sys.argv[2:] or ['simulation','hybrid','missing','unlabeled','wronglabel','suspended','integrated','ultimate','invalid']:run(case)
~~~

### Input run.py

~~~python
from pathlib import Path
import ctypes,os,struct,time,subprocess,hashlib,sys,tempfile,collections
base=Path(__file__).resolve().parent
testbranch=base.parent/'testing'
cases=['hybrid','off','integrated','ultimate','invalid','partial','ambiguous','invalid_sag','missing_sag','short_sag','suspended','missing_max','refresh','manual','fast','slow']
asus='sys/devices/platform/asus-nb-wmi'
efi='sys/firmware/efi/efivars/AsusAmdAaSag-00000000-0000-0000-0000-000000000001'
pci='sys/bus/pci/devices'
cpu='sys/devices/system/cpu'
rx=pci+'/0000:03:00.0'
ig=pci+'/0000:78:00.0'
tach=asus+'/hwmon/hwmon9'
rh=rx+'/hwmon/hwmon7'
ih=ig+'/hwmon/hwmon3'

def make(folder,case):
    root=folder/case
    def put(path,v):
        p=root/path
        p.parent.mkdir(parents=True,exist_ok=True)
        p.write_bytes(v if isinstance(v,bytes) else (str(v)+'\n').encode())
        p.chmod(0o444)
    def link(path,dest):
        p=root/path
        p.parent.mkdir(parents=True,exist_ok=True)
        p.symlink_to(os.path.relpath(root/dest,p.parent))
    def putset(d,src):
        for k,v in src.items():
            put(f'{d}/{k}',v)
    put('services/helper','Offline')
    put('services/ppd','Running')
    putset('sys/class/dmi/id',dict(board_name='FA617NT',product_name='ASUS TUF Gaming A16 FA617NT_FA617NT',bios_version='FA617NT.422'))
    put('proc/sys/kernel/osrelease','7.0.0-qa')
    put('proc/cpuinfo','\n\n'.join(f'processor : {i}\nmodel name : AMD Ryzen 7 7735HS\nphysical id : 0\ncore id : {i}\ncpu cores : 2' for i in (0,1)))
    put('proc/stat','cpu 20 0 0 180 0 0 0 0\ncpu0 8 0 0 92 0 0 0 0\ncpu1 12 0 0 88 0 0 0 0')
    putset(cpu,{'online':'0-1','cpufreq/boost':1,'smt/active':1,'smt/control':'on','amd_pstate/status':'active'})
    putset(cpu+'/cpufreq/policy0',dict(scaling_cur_freq=4466000,scaling_governor='powersave',scaling_available_governors='powersave performance',scaling_driver='amd-pstate-epp',energy_performance_preference='balance_performance',energy_performance_available_preferences='performance balance_performance balance_power power',cpuinfo_max_freq=4800000,cpuinfo_min_freq=400000,scaling_max_freq=4700000,scaling_min_freq=600000,amd_pstate_prefcore_ranking=173,boost=1))
    for i in (0,1):
        link(f'{cpu}/cpu{i}/cpufreq',cpu+'/cpufreq/policy0')
    putset('sys/class/hwmon/hwmon1',dict(name='k10temp',temp1_label='Tdie',temp1_input=62100,temp2_label='Tctl',temp2_input=48125))
    putset('sys/class/hwmon/hwmon2',dict(name='nvme',temp1_label='Composite',temp1_input=43500))
    putset('sys/class/power_supply/BAT0',dict(type='Battery',capacity=78,status='Charging',charge_control_end_threshold=90))
    putset('sys/class/power_supply/AC0',dict(type='Mains',online=1))
    putset(asus,dict(panel_od=1,throttle_thermal_policy=1))
    putset(asus+'/leds/asus::kbd_backlight',dict(brightness=2,max_brightness=3,kbd_rgb_mode='0 10 0 0 0 2'))
    putset(tach,dict(name='asus',fan1_label='cpu_fan',fan2_label='gpu_fan',fan1_input=3340,fan2_input=3910))
    curve=asus+'/hwmon/hwmon12'
    putset(curve,dict(name='asus_custom_fan_curve',pwm1_enable=2,pwm2_enable=1))
    for i in (1,2):
        for j in range(1,9):
            put(curve+f'/pwm{i}_auto_point{j}_temp',20+j*8)
            put(curve+f'/pwm{i}_auto_point{j}_pwm',int(255*(j-1)/7))
    for d in (tach,curve,ih,rh):link('sys/class/hwmon/'+d.split('/')[-1],d)
    for device,hwmon,edge in [(ig,ih,44),(rx,rh,46)]:
        dg=device==rx
        putset(device,dict(gpu_busy_percent=8,mem_info_vram_used=306708480,mem_info_vram_total=8589934592,power_dpm_force_performance_level='high' if dg else 'auto',current_link_speed='16.0 GT/s PCIe',current_link_width=8,max_link_speed='16.0 GT/s PCIe',max_link_width=8,vcn_busy_percent=0,d3cold_allowed=1))
        for m in ['gtt_total','gtt_used','vis_vram_total','vis_vram_used']:put(device+'/mem_info_'+m,1073741824)
        put(device+'/power/runtime_status','suspended' if dg and case=='suspended' else 'active')
        for clk in ('sclk','mclk','socclk','fclk','dclk','vclk'):put(device+'/pp_dpm_'+clk,'0: 800Mhz *\n1: 1800Mhz')
        putset(hwmon,dict(name='amdgpu',freq1_label='sclk',freq1_input=870000000,power1_label='PPT',power1_input=20400000,power1_average=21500000 if dg else 19125000,temp1_label='edge',temp1_input=edge*1000,in0_label='vddgfx',in0_input=1100))
        if dg:
            putset(device,dict(smartshift_apu_power='17%',smartshift_dgpu_power='4%',mem_info_vram_vendor='Samsung',mem_busy_percent=12))
            putset(hwmon,dict(power1_cap=111000000,power1_cap_min=93500000,power1_cap_default=100000000,temp2_label='junction',temp2_input=52000,temp3_label='mem',temp3_input=49000,freq2_label='mclk',freq2_input=1124000000))
            if case!='missing_max':put(hwmon+'/power1_cap_max',128750000)
            for n in (1,2,3):
                put(hwmon+f'/temp{n}_crit',100000)
                put(hwmon+f'/temp{n}_crit_hyst',-273150)
                put(hwmon+f'/temp{n}_emergency',110000)
        else:
            putset(hwmon,dict(in1_label='vddnb',in1_input=975))
            put(device+'/pp_od_clk_voltage','OD_SCLK:\n0: 200MHz\n1: 2200MHz')
        # Pre-existing obsolete files act as canaries. They must never be opened.
        put(device+'/boot_vga',int(dg))
        putset(device+'/drm/card1/card1-eDP-1',dict(status='connected',enabled='enabled',dpms='On'))
    put('sys/kernel/ryzen_smu_drv/pm_table_version',bytes.fromhex('05 00 45 00'))
    put('sys/kernel/ryzen_smu_drv/smn',b'')
    put('sys/bus/platform/drivers/amd-pmf/AMDI0102:00/status',1)
    put('sys/kernel/debug/amd_pmf/current_power_limits','spl:174000 stt_min:145250 stt[APU]:53')
    report='CPU Family: Rembrandt\nPM Table Version: 450005\nSMU BIOS Interface Version: 18\nRyzenAdj Version: 0.19.0\n'
    for prefix,tag,limit,value in [('STAPM','',174,18.2),('PPT',' FAST',174,18.375),('PPT',' SLOW',145,17.75),('PPT',' APU',80,10.6),('THM',' CORE',95,43.6),('STT',' APU',53,36.7),('STT',' dGPU',53,40.8),('TDC',' VDD',65,13),('TDC',' SOC',15,3.5),('EDC',' VDD',140,88),('EDC',' SOC',20,2)]:
        report+=f'| {prefix} LIMIT{tag} | {limit} |\n| {prefix} VALUE{tag} | {value} |\n'
    put('ryzenadj.txt',report+'PM Table Dump of Version: 450005\n| 0x0A80 | 0x3f800000 |\n| 0x0A84 | 0x40a00000 |')
    def firmware(key):
        d,m={'integrated':(1,1),'ultimate':(0,0),'invalid':(1,0)}.get(key,(0,1))
        sag={'off':0,'partial':0,'ultimate':0,'invalid_sag':3}.get(key,1)
        return dict(dgpu_disable=d,gpu_mux_mode=m,efi=bytes([0xff,0,0,0,sag]))
    sources={'dgpu_disable':asus+'/dgpu_disable','gpu_mux_mode':asus+'/gpu_mux_mode','efi':efi}
    if case in ('manual','refresh'):
        for key in ['hybrid','ultimate','integrated']:putset('samples/'+key,firmware(key))
        link('current','samples/hybrid')
        for k,dest in sources.items():link(dest,'current/'+k)
    else:
        for k,v in firmware(case).items():
            if case=='partial' and k=='dgpu_disable' or case=='missing_sag' and k=='efi':continue
            if k=='efi' and case=='short_sag':v=v[:4]
            put(sources[k],v)
        if case=='ambiguous':put(efi[:-1]+'2',bytes([7,0,0,0,0]))
    return root.resolve()

def digest(root):
    return {str(p.relative_to(root)):(p.stat().st_mode,p.stat().st_mtime_ns,hashlib.sha256(p.read_bytes()).hexdigest()) for p in root.rglob('*') if p.is_file() and not p.is_symlink()}

class Watch:
    def __init__(self,folder):
        lib=ctypes.CDLL(None,use_errno=True)
        self.fd=lib.inotify_init1(os.O_NONBLOCK|os.O_CLOEXEC)
        assert self.fd>=0,ctypes.get_errno()
        self.paths={}
        for p in folder.rglob('*'):
            if not p.is_dir() or p.is_symlink():continue
            wd=lib.inotify_add_watch(self.fd,os.fsencode(p),0xffe)
            assert wd>=0,ctypes.get_errno()
            self.paths[wd]=str(p.relative_to(folder))
        self.opens=collections.Counter()
        self.writes=[]
    def poll(self):
        while True:
            try:buf=os.read(self.fd,65536)
            except BlockingIOError:break
            pos=0
            while pos<len(buf):
                wd,mask,cookie,n=struct.unpack_from('iIII',buf,pos)
                pos+=16
                name=buf[pos:pos+n].rstrip(b'\0').decode()
                pos+=n
                assert not mask & 0x4000,'inotify queue overflow'
                if mask&0x40000000:continue
                path=self.paths[wd]+'/'+name
                if mask&0x20:self.opens[path]+=1
                if mask&~0x30:self.writes.append((path,mask))
    def close(self):
        self.poll()
        os.close(self.fd)
~~~

### Input guest-qa.sh

~~~sh
#!/bin/sh
# Guest driver. Xvfb is the capture target for nested KWin, never a host display.
set -eu
[ "$(id -u)" -eq 1000 ]
echo "H005 BEGIN"
id
export DISPLAY=:42 QT_QPA_PLATFORM=xcb KWIN_COMPOSE=Q QT_QUICK_BACKEND=software
export XKB_DEFAULT_LAYOUT=us XDG_CURRENT_DESKTOP=KDE LC_ALL=C.UTF-8 LANG=C.UTF-8
export QT_PLUGIN_PATH=/usr/lib/x86_64-linux-gnu/qt6/plugins XCURSOR_THEME=default
export RUST_BACKTRACE=1 RUST_LOG=warn

wait_for() {
    count=0
    until [ -e "$1" ]; do
        if [ "$count" -ge 25 ]; then
            echo "Timeout waiting for $1"
            tail -15 "$2"
            exit 2
        fi
        sleep .5
        count=$((count+1))
    done
}

Xvfb :42 -screen 0 1320x860x24 -nolisten tcp -noreset -extension GLX >/tmp/x.log 2>&1 &
wait_for /tmp/.X11-unix/X42 /tmp/x.log
xwininfo -root | head
/watch &
if [ -x /usr/bin/kwin_wayland ]; then
    export XDG_SESSION_TYPE=wayland
    kwin_wayland --x11-display :42 --no-lockscreen --width 1300 --height 840 \
        --socket qa-wayland >/tmp/kwin.log 2>&1 &
    wait_for "$XDG_RUNTIME_DIR/qa-wayland" /tmp/kwin.log
    tail -10 /tmp/kwin.log
    export WAYLAND_DISPLAY=qa-wayland WINIT_UNIX_BACKEND=wayland
    echo "WAYLAND session"
else
    export WINIT_UNIX_BACKEND=x11 XDG_SESSION_TYPE=x11
    echo "X11 session"
fi

app() {
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        unset DISPLAY
        export WAYLAND_DEBUG=client
    fi
    exec omaasus "$@"
}
call() {
    dest=$1 path=$2 method=$3
    shift 3
    gdbus call --session --dest "$dest" --object-path "$path" --method "$method" "$@"
}
owner() {
    call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus.GetConnectionUnixProcessID io.github.Hieraphant.OmaAsus
}
check_windows() {
    kill -0 "$pid"
    result=$(owner)
    echo "Owner $result"
    [ "$result" = "(uint32 $pid,)" ]
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        opened=$(grep -cE 'xdg_surface#[0-9]+\.get_toplevel' /tmp/app.log || :)
        closed=$(grep -cE 'xdg_toplevel#[0-9]+\.destroy' /tmp/app.log || :)
        actual=$((opened-closed))
        grep -E 'set_title|xdg_toplevel#[0-9]+\.destroy|damage_buffer' /tmp/app.log | tail -5
    else
        xwininfo -root -tree > /tmp/windows
        head -15 /tmp/windows
        actual=$(grep -c 'OmaAsus' /tmp/windows || :)
    fi
    echo "Open windows $actual expected $1"
    [ "$actual" -eq "$1" ]
}
item() {
    call "$tray" /StatusNotifierItem "org.kde.StatusNotifierItem.$1" 0 0
}
menu() {
    call "$tray" /MenuBar com.canonical.dbusmenu.GetLayout 0 1 "['label']" | tee /tmp/menu
}
select_menu() {
    entry=$(sed -n "s/.*(\\([0-9][0-9]*\\), {['\"]label['\"]: <['\"]$1['\"]>}.*/\\1/p" /tmp/menu)
    [ -n "$entry" ]
    echo "Menu $entry $1"
    call "$tray" /MenuBar com.canonical.dbusmenu.Event "$entry" clicked "<0>" 0
}

# XTest on the private Xvfb target supplies input to nested KWin. The
# application itself runs on Wayland with no DISPLAY in its environment.
page() {
    echo "Navigate $1 $2 at $3 $4"
    /snap click "$3" "$4"
    # Allow the release, title change and compositor presentation to complete.
    count=0
    until grep 'set_title' /tmp/app.log | tail -1 | grep -F " · $2"; do
        count=$((count+1))
        if [ "$count" -ge 24 ]; then tail -15 /tmp/app.log; exit 21; fi
        sleep .5
    done
    sleep 6
    kill -0 "$pid"
    grep 'set_title' /tmp/app.log | tail -2
    echo "Capture $1 $2"
    /snap
}

app --simulate >/tmp/app.log 2>&1 &
pid=$!
echo "Started PID $pid"
wait_for /tmp/tray /tmp/app.log
tray=$(head -1 /tmp/tray)
# Allow several telemetry intervals for the charts to populate.
sleep 15
check_windows 1
call "$tray" /StatusNotifierItem org.freedesktop.DBus.Properties.Get \
    org.kde.StatusNotifierItem Id | grep 'omaasus-fa617nt'
menu
if [ "$XDG_SESSION_TYPE" = wayland ]; then
    echo "Capture Main Dashboard"
    /snap
    page Main Processor 382 167
    page Main Graphics 560 167
    page Main Cooling 739 167
    page Main ASUS 916 167
    page Main Settings 1095 167
else
    echo "Capture Main Dashboard"
    /snap
fi
echo "CLI toggle"
(app toggle) >/tmp/toggle.log 2>&1
sleep 3
check_windows 2
if [ "$XDG_SESSION_TYPE" = wayland ]; then
    sleep 3
    echo "Capture Quick Dashboard"
    /snap
    page Quick Processor 650 251
    page Quick Graphics 797 251
    page Quick Cooling 503 289
    page Quick ASUS 650 289
    page Quick Settings 797 289
else
    echo "Capture Quick Dashboard"
    /snap
fi
echo "Activating tray to close Quick"
item Activate
sleep 2
check_windows 1
if [ "$XDG_SESSION_TYPE" = wayland ]; then
    echo "Create local profile in Settings"
    /snap click 702 291
    sleep 2
    menu
    grep -q "New profile" /tmp/menu
    select_menu "New profile"
    sleep 2
    call "$tray" /MenuBar com.canonical.dbusmenu.GetLayout 0 1 "['label', 'toggle-state']" | tee /tmp/menuchecked
    grep -E 'New profile[^}]*toggle-state[^}]*<1>|toggle-state[^}]*<1>[^}]*New profile' /tmp/menuchecked
fi
echo "Closing main"
if [ "$XDG_SESSION_TYPE" = wayland ]; then /snap key; else /close; fi
sleep 2
check_windows 0
echo "Tray secondary to restore main"
item SecondaryActivate
sleep 2
check_windows 1
echo "Second instance main"
(app --simulate) >/tmp/second.log 2>&1
check_windows 1
if [ "$XDG_SESSION_TYPE" = wayland ]; then
    echo "Expand Quick with ASUS selected"
    item Activate
    sleep 5
    check_windows 2
    /snap click 650 289
    sleep 5
    grep 'set_title' /tmp/app.log | tail -1 | grep -F "Quick · ASUS"
    /snap click 761 211
    sleep 6
    check_windows 1
    grep 'set_title' /tmp/app.log | tail -1 | grep -F "OmaAsus · ASUS"
    echo "Expand confirmed"
fi
menu
select_menu "Quit OmaAsus"
sleep 2
if kill -0 "$pid" 2>/dev/null; then
    echo "Still alive"
    tail -15 /tmp/app.log
    exit 13
fi
wait "$pid"
if owner >/tmp/owner 2>&1; then exit 14; fi
grep -q 'NameHasNoOwner' /tmp/owner
echo "H005 END"
~~~

### Input guest-direct.sh

~~~sh
#!/bin/sh
# Guest driver. Xvfb is the capture target for nested KWin, never a host display.
set -eu
[ "$(id -u)" -eq 1000 ]
echo "H005 BEGIN"
id
export DISPLAY=:42 QT_QPA_PLATFORM=xcb KWIN_COMPOSE=Q QT_QUICK_BACKEND=software
export XKB_DEFAULT_LAYOUT=us XDG_CURRENT_DESKTOP=KDE LC_ALL=C.UTF-8 LANG=C.UTF-8
export QT_PLUGIN_PATH=/usr/lib/x86_64-linux-gnu/qt6/plugins XCURSOR_THEME=default
export RUST_BACKTRACE=1 RUST_LOG=warn

wait_for() {
    count=0
    until [ -e "$1" ]; do
        if [ "$count" -ge 25 ]; then
            echo "Timeout waiting for $1"
            tail -15 "$2"
            exit 2
        fi
        sleep .5
        count=$((count+1))
    done
}

Xvfb :42 -screen 0 1320x860x24 -nolisten tcp -noreset -extension GLX >/tmp/x.log 2>&1 &
wait_for /tmp/.X11-unix/X42 /tmp/x.log
xwininfo -root | head
/watch &

if [ -x /usr/bin/kwin_wayland ]; then
    export XDG_SESSION_TYPE=wayland
    kwin_wayland --x11-display :42 --no-lockscreen --width 1300 --height 840 \
        --socket qa-wayland >/tmp/kwin.log 2>&1 &
    wait_for "$XDG_RUNTIME_DIR/qa-wayland" /tmp/kwin.log
    tail -10 /tmp/kwin.log
    export WAYLAND_DISPLAY=qa-wayland WINIT_UNIX_BACKEND=wayland
    echo "WAYLAND session"
else
    export WINIT_UNIX_BACKEND=x11 XDG_SESSION_TYPE=x11
    echo "X11 session"
fi

app() {
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        unset DISPLAY
        unset WAYLAND_DEBUG
    fi
    exec omaasus "$@"
}
call() {
    dest=$1 path=$2 method=$3
    shift 3
    gdbus call --session --dest "$dest" --object-path "$path" --method "$method" "$@"
}
owner() {
    call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus.GetConnectionUnixProcessID io.github.Hieraphant.OmaAsus
}
check_windows() { kill -0 "$pid"; owner; }
item() {
    call "$tray" /StatusNotifierItem "org.kde.StatusNotifierItem.$1" 0 0
}
menu() {
    call "$tray" /MenuBar com.canonical.dbusmenu.GetLayout 0 1 "['label']" | tee /tmp/menu
}
select_menu() {
    entry=$(sed -n "s/.*(\\([0-9][0-9]*\\), {['\"]label['\"]: <['\"]$1['\"]>}.*/\\1/p" /tmp/menu)
    [ -n "$entry" ]
    echo "Menu $entry $1"
    call "$tray" /MenuBar com.canonical.dbusmenu.Event "$entry" clicked "<0>" 0
}

# XTest on the private Xvfb target supplies input to nested KWin. The
# application itself runs on Wayland with no DISPLAY in its environment.
page() {
    echo "Navigate $1 $2 at $3 $4"
    /snap click "$3" "$4"
    # Allow the release, title change and compositor presentation to complete.
    sleep 5
    grep 'set_title' /tmp/app.log | tail -1 | grep -F " · $2"
    kill -0 "$pid"
    grep 'set_title' /tmp/app.log | tail -2
    echo "Capture $1 $2"
    /snap
}

app --simulate >/tmp/app.log 2>&1 &
pid=$!
echo "Started PID $pid"
wait_for /tmp/tray /tmp/app.log
tray=$(head -1 /tmp/tray)
sleep 10
check_windows 1
item Activate
sleep 7
check_windows 2
echo "Quick visible"
/snap
echo "Direct click to Main Processor"
/snap click 380 168
sleep 7
/snap
echo "Now Graphics"
/snap click 560 168
sleep 6
/snap
echo "Toggle off Quick"
item Activate
sleep 6
/snap
echo "Calling Quit"
menu
select_menu "Quit OmaAsus"
sleep 5
if kill -0 "$pid" 2>/dev/null; then echo "Quit not processed";tail -8 /tmp/app.log;else echo "Exit OK";fi
echo "H005 END"
~~~

### Input guest-notray.sh

~~~sh
#!/bin/sh
# Guest driver. Xvfb is the capture target for nested KWin, never a host display.
set -eu
[ "$(id -u)" -eq 1000 ]
echo "H005 BEGIN"
id
export DISPLAY=:42 QT_QPA_PLATFORM=xcb KWIN_COMPOSE=Q QT_QUICK_BACKEND=software
export XKB_DEFAULT_LAYOUT=us XDG_CURRENT_DESKTOP=KDE LC_ALL=C.UTF-8 LANG=C.UTF-8
export QT_PLUGIN_PATH=/usr/lib/x86_64-linux-gnu/qt6/plugins XCURSOR_THEME=default
export RUST_BACKTRACE=1 RUST_LOG=warn

wait_for() {
    count=0
    until [ -e "$1" ]; do
        if [ "$count" -ge 25 ]; then
            echo "Timeout waiting for $1"
            tail -15 "$2"
            exit 2
        fi
        sleep .5
        count=$((count+1))
    done
}

Xvfb :42 -screen 0 1320x860x24 -nolisten tcp -noreset -extension GLX >/tmp/x.log 2>&1 &
wait_for /tmp/.X11-unix/X42 /tmp/x.log
xwininfo -root | head

if [ -x /usr/bin/kwin_wayland ]; then
    export XDG_SESSION_TYPE=wayland
    kwin_wayland --x11-display :42 --no-lockscreen --width 1300 --height 840 \
        --socket qa-wayland >/tmp/kwin.log 2>&1 &
    wait_for "$XDG_RUNTIME_DIR/qa-wayland" /tmp/kwin.log
    tail -10 /tmp/kwin.log
    export WAYLAND_DISPLAY=qa-wayland WINIT_UNIX_BACKEND=wayland
    echo "WAYLAND session"
else
    export WINIT_UNIX_BACKEND=x11 XDG_SESSION_TYPE=x11
    echo "X11 session"
fi

app() {
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        unset DISPLAY
        export WAYLAND_DEBUG=client
    fi
    exec omaasus "$@"
}
call() {
    dest=$1 path=$2 method=$3
    shift 3
    gdbus call --session --dest "$dest" --object-path "$path" --method "$method" "$@"
}
owner() {
    call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus.GetConnectionUnixProcessID io.github.Hieraphant.OmaAsus
}
check_windows() {
    kill -0 "$pid"
    result=$(owner)
    echo "Owner $result"
    [ "$result" = "(uint32 $pid,)" ]
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        opened=$(grep -cE 'xdg_surface#[0-9]+\.get_toplevel' /tmp/app.log || :)
        closed=$(grep -cE 'xdg_toplevel#[0-9]+\.destroy' /tmp/app.log || :)
        actual=$((opened-closed))
        grep -E 'set_title|xdg_toplevel#[0-9]+\.destroy|damage_buffer' /tmp/app.log | tail -5
    else
        xwininfo -root -tree > /tmp/windows
        head -15 /tmp/windows
        actual=$(grep -c 'OmaAsus' /tmp/windows || :)
    fi
    echo "Open windows $actual expected $1"
    [ "$actual" -eq "$1" ]
}
item() {
    call "$tray" /StatusNotifierItem "org.kde.StatusNotifierItem.$1" 0 0
}
menu() {
    call "$tray" /MenuBar com.canonical.dbusmenu.GetLayout 0 1 "['label']" | tee /tmp/menu
}
select_menu() {
    entry=$(sed -n "s/.*(\\([0-9][0-9]*\\), {['\"]label['\"]: <['\"]$1['\"]>}.*/\\1/p" /tmp/menu)
    [ -n "$entry" ]
    echo "Menu $entry $1"
    call "$tray" /MenuBar com.canonical.dbusmenu.Event "$entry" clicked "<0>" 0
}

# XTest on the private Xvfb target supplies input to nested KWin. The
# application itself runs on Wayland with no DISPLAY in its environment.
page() {
    echo "Navigate $1 $2 at $3 $4"
    /snap click "$3" "$4"
    # Allow the release, title change and compositor presentation to complete.
    sleep 5
    grep 'set_title' /tmp/app.log | tail -1 | grep -F " · $2"
    kill -0 "$pid"
    grep 'set_title' /tmp/app.log | tail -2
    echo "Capture $1 $2"
    /snap
}

app --simulate >/tmp/app.log 2>&1 &
pid=$!
echo "Started PID $pid"
sleep 11
check_windows 1
echo "Opening Quick through IPC"
(app toggle) >/tmp/toggle.log 2>&1
sleep 6
check_windows 2
(app --simulate) >/tmp/second.log 2>&1
sleep 5
/snap click 380 168
sleep 5
/snap key
sleep 8
check_windows 1
grep -E "set_title|set_minimized|xdg_toplevel.*destroy" /tmp/app.log |tail -12
echo "Quick only"
/snap
for i in 1 2; do
  echo "Toggle $i"
  (app toggle) >/tmp/toggle.log 2>&1
  sleep 4
  check_windows 1
  grep 'set_minimized' /tmp/app.log || true
  /snap
done
echo "Restore main"
(app --simulate) >/tmp/main.log 2>&1
sleep 5
check_windows 2
/snap
echo "H005 END"
~~~

### Input guest-cover.sh

~~~sh
#!/bin/sh
# Guest driver. Xvfb is the capture target for nested KWin, never a host display.
set -eu
[ "$(id -u)" -eq 1000 ]
echo "H005 BEGIN"
id
export DISPLAY=:42 QT_QPA_PLATFORM=xcb KWIN_COMPOSE=Q QT_QUICK_BACKEND=software
export XKB_DEFAULT_LAYOUT=us XDG_CURRENT_DESKTOP=KDE LC_ALL=C.UTF-8 LANG=C.UTF-8
export QT_PLUGIN_PATH=/usr/lib/x86_64-linux-gnu/qt6/plugins XCURSOR_THEME=default
export RUST_BACKTRACE=1 RUST_LOG=warn

wait_for() {
    count=0
    until [ -e "$1" ]; do
        if [ "$count" -ge 25 ]; then
            echo "Timeout waiting for $1"
            tail -15 "$2"
            exit 2
        fi
        sleep .5
        count=$((count+1))
    done
}

Xvfb :42 -screen 0 1320x860x24 -nolisten tcp -noreset -extension GLX >/tmp/x.log 2>&1 &
wait_for /tmp/.X11-unix/X42 /tmp/x.log
xwininfo -root | head
/watch &

if [ -x /usr/bin/kwin_wayland ]; then
    export XDG_SESSION_TYPE=wayland
    kwin_wayland --x11-display :42 --no-lockscreen --width 1300 --height 840 \
        --socket qa-wayland >/tmp/kwin.log 2>&1 &
    wait_for "$XDG_RUNTIME_DIR/qa-wayland" /tmp/kwin.log
    tail -10 /tmp/kwin.log
    export WAYLAND_DISPLAY=qa-wayland WINIT_UNIX_BACKEND=wayland
    echo "WAYLAND session"
else
    export WINIT_UNIX_BACKEND=x11 XDG_SESSION_TYPE=x11
    echo "X11 session"
fi

app() {
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        unset DISPLAY
        export WAYLAND_DEBUG=client
    fi
    exec omaasus "$@"
}
call() {
    dest=$1 path=$2 method=$3
    shift 3
    gdbus call --session --dest "$dest" --object-path "$path" --method "$method" "$@"
}
owner() {
    call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus.GetConnectionUnixProcessID io.github.Hieraphant.OmaAsus
}
check_windows() {
    kill -0 "$pid"
    result=$(owner)
    echo "Owner $result"
    [ "$result" = "(uint32 $pid,)" ]
    if [ "$XDG_SESSION_TYPE" = wayland ]; then
        opened=$(grep -cE 'xdg_surface#[0-9]+\.get_toplevel' /tmp/app.log || :)
        closed=$(grep -cE 'xdg_toplevel#[0-9]+\.destroy' /tmp/app.log || :)
        actual=$((opened-closed))
        grep -E 'set_title|xdg_toplevel#[0-9]+\.destroy|damage_buffer' /tmp/app.log | tail -5
    else
        xwininfo -root -tree > /tmp/windows
        head -15 /tmp/windows
        actual=$(grep -c 'OmaAsus' /tmp/windows || :)
    fi
    echo "Open windows $actual expected $1"
    [ "$actual" -eq "$1" ]
}
item() {
    call "$tray" /StatusNotifierItem "org.kde.StatusNotifierItem.$1" 0 0
}
menu() {
    call "$tray" /MenuBar com.canonical.dbusmenu.GetLayout 0 1 "['label']" | tee /tmp/menu
}
select_menu() {
    entry=$(sed -n "s/.*(\\([0-9][0-9]*\\), {['\"]label['\"]: <['\"]$1['\"]>}.*/\\1/p" /tmp/menu)
    [ -n "$entry" ]
    echo "Menu $entry $1"
    call "$tray" /MenuBar com.canonical.dbusmenu.Event "$entry" clicked "<0>" 0
}

# XTest on the private Xvfb target supplies input to nested KWin. The
# application itself runs on Wayland with no DISPLAY in its environment.
page() {
    echo "Navigate $1 $2 at $3 $4"
    /snap click "$3" "$4"
    # Allow the release, title change and compositor presentation to complete.
    sleep 5
    grep 'set_title' /tmp/app.log | tail -1 | grep -F " · $2"
    kill -0 "$pid"
    grep 'set_title' /tmp/app.log | tail -2
    echo "Capture $1 $2"
    /snap
}

app --simulate >/tmp/app.log 2>&1 &
pid=$!
echo "Started PID $pid"
wait_for /tmp/tray /tmp/app.log
tray=$(head -1 /tmp/tray)
sleep 10
check_windows 1
item Activate
sleep 7
check_windows 2
echo "Quick visible"
/snap
echo "Raise Main using tray"
item SecondaryActivate
sleep 6
/snap click 380 168
sleep 7
echo "Main in front"
/snap
/snap click 560 168
count=0
until grep "set_title" /tmp/app.log | tail -1 | grep -F "OmaAsus · Graphics"; do count=$((count+1)); [ "$count" -le 22 ]; sleep .5; done
sleep 6
echo "Switch to Graphics"
grep 'set_title' /tmp/app.log|tail -3
check_windows 2
/snap
echo "Minimize Main to reveal Quick"
/snap click 1108 69
sleep 6
check_windows 2
grep 'set_title' /tmp/app.log|tail -3
/snap
echo "Closing Quick using tray"
item Activate
sleep 7
check_windows 1
item SecondaryActivate
sleep 7
check_windows 1
/snap
menu
select_menu "Quit OmaAsus"
sleep 4
if kill -0 "$pid" 2>/dev/null; then echo "Quit not processed";tail -8 /tmp/app.log;else echo "Exit OK";fi
echo "H005 END"
~~~

### Input guest-parse.py

~~~python
"""Decode Xvfb screen captures and verify both window lifecycles."""
import base64
from pathlib import Path
import re
import sys
import zlib
from PIL import Image

source = Path(sys.argv[1])
log = source.read_bytes().decode('utf8', errors='replace').replace('\r', '')
wayland = 'WAYLAND session' in log
pages = ('Dashboard','Processor','Graphics','Cooling','ASUS','Settings') if wayland else ('Dashboard',)
expected = [(surface,page) for surface in ('Main','Quick') for page in pages]
labels = re.findall(r'^Capture (Main|Quick) (\w+)$', log, re.MULTILINE)
captures = []
issues = []
frame = r'IMAGE (\d+) (\d+) (\d+) (\d+)\n([A-Za-z0-9+/=\n]+)ENDIMAGE'


def capture(match):
    width, height, stride, size = map(int, match.groups()[:4])
    raw = base64.b64decode(match[5])
    if len(raw) != size or (width, height, stride) != (1320, 860, 5280):
        raise ValueError('Unexpected or incomplete capture')
    data = zlib.decompress(raw)
    image = Image.frombytes('RGB', (width, height), data, 'raw', 'BGRX', stride)
    if len(image.convert('L').getcolors(256)) < 20:
        raise ValueError('Blank or incomplete window')
    surface,page = labels[len(captures)]
    out = source.with_name(f'{source.stem}-{surface.lower()}-{page.lower()}.png')
    if wayland:
        # Check highlighted nav geometry independently from live telemetry,
        # which can change even when a click failed to switch tabs.
        index = pages.index(page)
        if surface == 'Main':
            x,y = (204,382,560,739,916,1095)[index],167
        else:
            x,y = ((501,251),(650,251),(797,251),(503,289),(650,289),(797,289))[index]
        r,g,b = image.getpixel((x-60,y))
        if abs(r-119)>10 or abs(g-216)>10 or abs(b-177)>10:
            issues.append(f'Check active {surface} {page} tab at {x-60},{y} in {out}')
    image.save(out)
    captures.append(data)
    return f'Saved {out}'


print(re.sub(frame, capture, log))
if labels != expected or len(captures) != len(expected):
    raise SystemExit(f'Expected all pages in order, got {labels}, {len(captures)} captures')
if len(set(captures)) != len(expected):
    issues.append('Identical captures found')
if 'H005 END' not in log or 'H005 VM SESSION COMPLETED 0' not in log:
    raise SystemExit('Guest did not complete the desktop test')
if re.findall(r'Open windows (\d+) expected', log) != list('12101121' if wayland else '121011'):
    raise SystemExit('Incorrect window lifecycle')
if issues:
    raise SystemExit('\n'.join(issues))
print('Desktop run passed. Inspect the PNGs for layout.')
~~~

### Input guest-decode2.py

~~~python
import re,zlib,base64,sys
from pathlib import Path
from PIL import Image
s=Path(sys.argv[1]).read_text(errors="replace")
for i,block in enumerate(re.findall(r"IMAGE 1320 860 5280 \d+\n([A-Za-z0-9+/=\n]+)ENDIMAGE",s)):
 im=Image.frombytes('RGB',(1320,860),zlib.decompress(base64.b64decode(block)),'raw','BGRX',5280)
 im.save(sys.argv[1]+str(i)+'.png')
 print(i,im.getbbox())
~~~

### Input check.py

~~~python
from pathlib import Path
import re
from PIL import Image
vm=Path.cwd()
def accepted(name):
    log=(vm/(name+'.log')).read_text(errors='ignore')
    assert 'H005 VM SESSION COMPLETED 0' in log
    if name!='accepted-notray':assert 'Exit OK' in log
    return log
def sample(name,i):return Image.open(vm/(name+'.log'+str(i)+'.png'))
def tab(img,x,y):
    pix=img.getpixel((x-60,y))
    assert max(abs(a-b) for a,b in zip((119,216,177),pix))<11,(img.filename,pix)
for name in ['raised','accepted-direct','accepted-notray']:
    trace=accepted(name)
    if name=='accepted-notray':
        assert 'set_minimized' in trace and re.findall(r'Open windows (\d+) expected',trace)==list('121112')
        assert sample(name,1).getbbox() is None
        for i in [0,2]:tab(sample(name,i),501,251)
        tab(sample(name,3),382,167)
    else:
        for i,x in [(1,382),(2,560),(4 if name=='raised' else 3,560)]:tab(sample(name,i),x,167)
assert 'Desktop run passed' in (vm/'pages.txt').read_text()
print('Native activation, redraw, trayless restore and exit passed.')
~~~
