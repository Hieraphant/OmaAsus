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
    send(&mut app, Message::SelectProfile(Profile::Performance));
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
    assert_eq!(app.session.profile, Profile::Performance);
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
