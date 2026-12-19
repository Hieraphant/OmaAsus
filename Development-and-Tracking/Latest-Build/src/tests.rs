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
    assert_eq!(app.session.sample.number, 1);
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
    send(&mut app, Message::Tick);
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
    assert_eq!(app.session.sample, model::Sample::simulated(2));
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
fn a_tick_is_one_sample_even_with_both_windows_open() {
    let mut app = running();
    send(&mut app, Message::ToggleQuick);
    let before = app.session.sample;
    send(&mut app, Message::Tick);
    let after = app.session.sample;
    assert_eq!(SAMPLE_INTERVAL.as_millis(), 500);
    assert_eq!(after.number, before.number + 1);
    assert_ne!(after.cpu_tctl_c, before.cpu_tctl_c);
    assert_ne!(after.rx_edge_c, before.rx_edge_c);
    assert_ne!(after.cpu_fan_rpm, before.cpu_fan_rpm);
    assert_ne!(after.gpu_fan_rpm, before.gpu_fan_rpm);
    assert_ne!(after.cpu_fan_rpm, after.gpu_fan_rpm);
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
