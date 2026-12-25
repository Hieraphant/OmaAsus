use super::*;

fn send(app: &mut App, message: Message) {
    let _ = app.update(message);
}

fn running() -> App {
    let mut app = App::default();
    send(&mut app, Message::Start);
    send(&mut app, Message::TrayAvailable(true));
    app
}

#[test]
fn six_pages_render_in_order_in_both_windows() {
    assert_eq!(
        Page::ALL.map(Page::label),
        [
            "Dashboard",
            "Processor",
            "Graphics",
            "Cooling",
            "ASUS",
            "Settings"
        ]
    );
    let mut app = running();
    send(&mut app, Message::ToggleQuick);
    let main = app.main.id.unwrap();
    let quick = app.quick.id.unwrap();
    assert_ne!(main, quick);
    for page in Page::ALL {
        let old_main = app.main.page;
        send(&mut app, Message::Navigate(Surface::Quick, page));
        assert_eq!(app.main.page, old_main);
        assert_eq!(
            app.title(quick),
            format!("OmaAsus Quick · {}", page.label())
        );
        drop(app.view(quick));
        send(&mut app, Message::Navigate(Surface::Main, page));
        assert_eq!(app.title(main), format!("OmaAsus · {}", page.label()));
        drop(app.view(main));
    }
    assert_eq!(app.session.telemetry.snapshot().sample_number(), 0);
}

#[test]
fn focusing_main_preserves_its_page_and_only_expand_transfers_quick_selection() {
    let mut app = running();
    let main = app.main.id;
    send(&mut app, Message::ToggleQuick);
    send(&mut app, Message::Navigate(Surface::Quick, Page::Cooling));
    send(&mut app, Message::ShowMain);
    assert_eq!(app.main.page, Page::Dashboard);
    assert!(app.quick.id.is_some());
    send(&mut app, Message::ExpandQuick);
    assert_eq!(app.main.id, main);
    assert_eq!(app.main.page, Page::Cooling);
    assert!(app.quick.id.is_none());
}

#[test]
fn tray_only_session_retains_shared_state_and_can_expand_into_a_new_main() {
    let mut app = running();
    let old = app.main.id.unwrap();
    send(&mut app, Message::Close(old));
    assert!(app.main.id.is_none() && app.quick.id.is_none());
    send(&mut app, Message::SelectProfile("Performance".to_owned()));
    send(&mut app, Message::Rate(4));
    send(&mut app, Message::ToggleQuick);
    send(&mut app, Message::Navigate(Surface::Quick, Page::Graphics));
    send(&mut app, Message::ToggleQuick);
    assert!(app.quick.id.is_none());
    send(&mut app, Message::ToggleQuick);
    send(&mut app, Message::ExpandQuick);
    send(&mut app, Message::Close(old)); // a stale event cannot close a newer window
    assert_ne!(app.main.id.unwrap(), old);
    assert_eq!(app.main.page, Page::Graphics);
    assert_eq!(
        app.session.profiles.current().name,
        "Performance".to_owned()
    );
    assert_eq!(app.session.hz, 4);
}

#[test]
fn losing_the_tray_restores_access_and_last_close_keeps_a_window() {
    let mut app = running();
    let id = app.main.id.unwrap();
    send(&mut app, Message::Close(id));
    send(&mut app, Message::TrayAvailable(false));
    let restored = app.main.id.unwrap();
    assert_ne!(id, restored);
    send(&mut app, Message::Close(restored));
    assert_eq!(app.main.id, Some(restored));
    send(&mut app, Message::TrayAvailable(true));
    send(&mut app, Message::Close(restored));
    assert!(app.main.id.is_none());
}

#[test]
fn one_sampling_rate_and_two_independent_routes() {
    let mut app = running();
    assert_eq!(app.demand().period().as_millis(), 500);
    send(&mut app, Message::ToggleQuick);
    send(&mut app, Message::Navigate(Surface::Quick, Page::Processor));
    send(&mut app, Message::Rate(5));
    assert_eq!(app.demand().period().as_millis(), 200);
    assert_eq!(app.demand().main, Some(Page::Dashboard));
    assert_eq!(app.demand().quick, Some(Page::Processor));
    assert_eq!(app.session.telemetry.snapshot().sample_number(), 0);
}

#[test]
fn shortcut_start_opens_only_quick() {
    let mut app = App {
        launch: Launch::Quick,
        ..App::default()
    };
    send(&mut app, Message::Start);
    assert!(app.main.id.is_none());
    assert!(app.quick.id.is_some());
    send(&mut app, Message::ExpandQuick);
    assert!(app.main.id.is_some());
    assert!(app.quick.id.is_none());
}

#[test]
fn outgoing_quick_keeps_its_title_until_iced_finishes_closing_it() {
    let mut app = running();
    send(&mut app, Message::ToggleQuick);
    let old = app.quick.id.unwrap();
    send(&mut app, Message::Navigate(Surface::Quick, Page::Processor));
    send(&mut app, Message::ExpandQuick);
    assert_eq!(app.title(old), "OmaAsus Quick · Processor");
    send(&mut app, Message::ToggleQuick);
    let new = app.quick.id.unwrap();
    send(&mut app, Message::Closed(old));
    assert_eq!(app.quick.id, Some(new));
    assert!(app.closing_quick.is_none());
    assert_eq!(app.title(new), "OmaAsus Quick · Processor");
}

#[test]
fn both_surfaces_build_readings_from_a_single_simulated_feed() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut app = App::default();
        app.session.telemetry = telemetry::Feed::new(Mode::Simulation);
        app.main.id = Some(window::Id::unique());
        app.quick.id = Some(window::Id::unique());
        let demand = app.demand();
        let task = tokio::spawn(app.session.telemetry.start(demand).unwrap());
        let mut snapshots = app.session.telemetry.subscribe().unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                let snapshot = snapshots.borrow_and_update().clone();
                if snapshot.sample_number() > 0
                    && snapshot.keys().any(|k| k == "apu.fast.value")
                    && snapshot.keys().any(|k| k == "system.helper")
                {
                    break;
                }
                snapshots.changed().await.unwrap();
            }
        })
        .await
        .unwrap();
        let first = app.session.telemetry.snapshot();
        for page in Page::ALL {
            for surface in [Surface::Main, Surface::Quick] {
                send(&mut app, Message::Navigate(surface, page));
                for sources in [false, true] {
                    drop(readings::content(
                        page,
                        surface,
                        &app.session,
                        app.demand(),
                        sources,
                        surface == Surface::Main,
                    ));
                }
            }
        }
        send(&mut app, Message::RefreshAsus);
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &app.session.telemetry.snapshot()
        ));
        drop(app);
        task.await.unwrap();
    });
}

#[test]
fn profile_management_never_activates_an_inspected_copy_or_crosses_drafts() {
    let mut app = App::default();
    let key = "RX 7700S (0000:03:00.0) · Power cap (W)";
    send(&mut app, Message::SaveOne(key.into(), "110".into()));
    send(&mut app, Message::Edit(key.into(), "115".into()));
    for op in [
        Manage::Duplicate,
        Manage::Name("Docked".into()),
        Manage::Rename,
        Manage::Default,
        Manage::Clear(None),
    ] {
        send(&mut app, Message::Manage(op));
    }
    let profiles = &app.session.profiles;
    assert_eq!(profiles.current().name, "Balanced");
    assert_eq!(profiles.current().saved[key], "110");
    assert_eq!(profiles.current().draft[key], "115");
    assert_eq!(profiles.fallback, 3);
    assert!(profiles.list[3].saved.is_empty());
    send(&mut app, Message::Manage(Manage::Undo));
    send(&mut app, Message::SelectProfile("Docked".into()));
    assert_eq!(app.session.profiles.current().saved[key], "110");
    assert!(app.session.profiles.current().draft.is_empty());
    send(&mut app, Message::Manage(Manage::Delete));
    assert_eq!(app.session.profiles.current().name, "Balanced");
    assert_eq!(app.session.profiles.current().draft[key], "115");
    send(&mut app, Message::Manage(Manage::Delete));
    assert_eq!(app.session.profiles.list.len(), 3);
}

#[test]
fn merging_and_resetting_local_edits_stays_with_the_requested_device() {
    let mut s = Session::default();
    s.edit("CPU · EPP".into(), "power".into());
    s.edit("CPU · SMT".into(), "Off".into());
    s.edit("RyzenAdj · PPT fast (W)".into(), "30".into());
    s.save_group("CPU · ");
    assert_eq!(s.profiles.current().saved.len(), 2);
    s.reset_group("CPU · ", false);
    s.edit("CPU · Governor".into(), "performance".into());
    s.save_group("CPU · ");
    s.save_group("RyzenAdj · ");
    s.reset_group("RyzenAdj · ", false);
    assert_eq!(s.profiles.current().draft.len(), 1);
    s.reset_group("RyzenAdj · ", true);
    let p = s.profiles.current();
    assert_eq!(p.draft["RyzenAdj · PPT fast (W)"], "30");
    assert_eq!(p.saved["CPU · SMT"], "Off");
    assert_eq!(p.saved["CPU · EPP"], "power");
    assert!(!p.saved.contains_key("CPU · Governor"));
    assert_eq!(p.saved.len(), 3);
}

#[test]
fn first_fan_edit_has_a_clearable_previous_state_and_no_hidden_draft() {
    let mut s = Session::default();
    let key = "Cooling · CPU fan";
    s.save_one(key.into(), "Auto".into());
    assert_eq!(s.profiles.current().previous[key], "");
    assert!(!s.profiles.current().draft.contains_key(key));
    s.save_one(key.into(), String::new());
    assert!(s.profiles.current().saved.is_empty());
    assert_eq!(s.profiles.current().previous[key], "Auto");
}

#[test]
fn quick_limits_respect_screen_and_shared_settings() {
    let mut q = model::Quick::default();
    let screen = Size::new(1200., 800.);
    q.adjust(Preference::Height(390));
    q.adjust(Preference::Width(900));
    q.adjust(Preference::Opacity(30));
    assert_eq!(q.maximum(Some(screen)).height, 768.);
    assert_eq!((q.width, q.opacity), (640, 50));
    for (i, x) in [16., 280., 544.].into_iter().enumerate() {
        q.adjust(Preference::Anchor(i));
        assert_eq!(q.position(screen, Size::new(640., 510.)).x, x);
    }
}

#[test]
fn gpu_preview_cancels_without_a_verified_start_pair() {
    use telemetry::GpuMode::*;
    let mut app = App::default();
    send(&mut app, Message::PreviewGpu(Some((Hybrid, Integrated))));
    send(&mut app, Message::Redraw);
    assert!(app.session.gpu_preview.is_none());
    assert!(app.session.profiles.current().saved.is_empty());
}

#[test]
fn recording_is_owned_by_the_initiating_window() {
    for owner in [Surface::Main, Surface::Quick] {
        let mut app = running();
        send(&mut app, Message::ToggleQuick);
        let (other, other_id) = match owner {
            Surface::Main => (Surface::Quick, app.quick.id.unwrap()),
            Surface::Quick => (Surface::Main, app.main.id.unwrap()),
        };
        send(&mut app, Message::Navigate(owner, Page::Settings));
        send(&mut app, Message::Record(owner));
        send(&mut app, Message::Navigate(other, Page::Processor));
        send(&mut app, Message::Sources(other));
        send(&mut app, Message::Close(other_id));
        assert_eq!(app.session.recording.as_deref(), Some(""));
        assert_eq!(app.session.recording_surface, Some(owner));
        send(&mut app, Message::Navigate(owner, Page::Dashboard));
        assert!(app.session.recording.is_none() && app.session.recording_surface.is_none());
    }
}

#[test]
fn trayless_activation_restores_the_parked_window_and_ignores_its_old_events() {
    let mut app = running();
    send(&mut app, Message::TrayAvailable(false));
    send(&mut app, Message::ToggleQuick);
    let main = app.main.id.unwrap();
    send(&mut app, Message::Close(main));
    send(&mut app, Message::Navigate(Surface::Quick, Page::Cooling));
    let old = app.quick.id.unwrap();
    send(&mut app, Message::ToggleQuick);
    assert!(app.quick.parked);
    send(&mut app, Message::ToggleQuick);
    let new = app.quick.id.unwrap();
    assert_ne!(old, new);
    send(&mut app, Message::Closed(old));
    assert_eq!(app.quick.id, Some(new));
    assert!(!app.quick.parked);
    assert_eq!(app.quick.page, Page::Cooling);
    send(&mut app, Message::ToggleQuick);
    send(&mut app, Message::Focused(new));
    assert!(!app.quick.parked);
}

#[test]
fn compositor_activation_cancels_remap_and_ignored_activation_recovers_once() {
    let mut app = running();
    let main = app.main.id.unwrap();
    send(&mut app, Message::Navigate(Surface::Main, Page::Graphics));
    let check = Message::CheckActivation(main, Size::new(910., 550.), false);
    send(&mut app, check.clone());
    send(&mut app, Message::Focused(main));
    assert!(app.activation.is_none());
    send(&mut app, Message::Unfocused(main));
    send(&mut app, check.clone());
    app.activation.as_mut().unwrap().3 = std::time::Instant::now();
    send(&mut app, Message::Redraw);
    let new = app.main.id.unwrap();
    assert_ne!(new, main);
    send(&mut app, check);
    send(&mut app, Message::Close(main));
    send(&mut app, Message::Redraw);
    assert_eq!(app.main.id, Some(new));
    assert_eq!(app.main.page, Page::Graphics);
    assert!(app.activation.is_none());
}

#[path = "dispatch/tests.rs"]
mod simulated_actions;
