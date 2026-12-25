mod activation;
mod asus;
mod cooling;
mod dashboard;
mod graphics;
mod model;
mod panel;
mod processor;
mod readings;
mod settings;
use fa617nt_telemetry as telemetry;
mod tray;
mod ui;

use activation::Launch;
use iced::{Element, Size, Subscription, Task, window};
use model::{Manage, Page, Preference, Session};
use telemetry::{Demand, Mode};

fn main() -> iced::Result {
    let mut args = std::env::args_os().skip(1);
    let (launch, mode) = match (args.next(), args.next(), args.next()) {
        (None, None, None) => (Launch::Main, Mode::Live),
        (Some(a), None, None) if a == "toggle" => (Launch::Quick, Mode::Live),
        (Some(a), None, None) if a == "--simulate" => (Launch::Main, Mode::Simulation),
        (Some(a), Some(path), None) if a == "--fixture" => {
            let root = std::path::PathBuf::from(path)
                .canonicalize()
                .ok()
                .filter(|p| p.is_dir() && p.parent().is_some())
                .unwrap_or_else(|| {
                    eprintln!("Choose a fixture directory");
                    std::process::exit(2)
                });
            (Launch::Main, Mode::Fixture(root))
        }
        (Some(a), None, None) if a == "--help" || a == "-h" => {
            println!("Usage: omaasus [toggle | --simulate | --fixture DIR]");
            return Ok(());
        }
        _ => {
            eprintln!("Usage: omaasus [toggle | --simulate | --fixture DIR]");
            std::process::exit(2)
        }
    };
    iced::daemon(
        move || {
            let mut app = App {
                launch,
                ..App::default()
            };
            app.session.telemetry = telemetry::Feed::new(mode.clone());
            if mode == Mode::Live {
                app.session.restore();
            }
            app
        },
        App::update,
        App::view,
    )
    .title(App::title)
    .subscription(App::subscription)
    .theme(|_: &App, _| iced::Theme::Dark)
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: ui::WHITE,
    })
    .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    Main,
    Quick,
}

impl Surface {
    fn scroll_id(self) -> &'static str {
        match self {
            Self::Main => "main-page",
            Self::Quick => "quick-page",
        }
    }
    fn top(self) -> Task<Message> {
        iced::widget::operation::snap_to(
            self.scroll_id(),
            iced::widget::operation::RelativeOffset::START,
        )
    }
    fn settings(self) -> window::Settings {
        let (size, minimum, maximum) = match self {
            Self::Main => ((1100., 700.), (760., 420.), None),
            Self::Quick => ((460., 510.), (360., 300.), Some(Size::new(640., 1040.))),
        };
        window::Settings {
            size: size.into(),
            min_size: Some(minimum.into()),
            max_size: maximum,
            position: window::Position::Centered,
            exit_on_close_request: false,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Message {
    Start,
    Redraw,
    Rate(u8),
    RefreshAsus,
    RefreshGraphics,
    Sources(Surface),
    Navigate(Surface, Page),
    ToggleQuick,
    ShowMain,
    ExpandQuick,
    Close(window::Id),
    Closed(window::Id),
    TrayAvailable(bool),
    SelectProfile(String),
    Fold(Surface, &'static str),
    PreviewGpu(Option<(telemetry::GpuMode, telemetry::GpuMode)>),
    Recheck,
    Edit(String, String),
    SaveOne(String, String),
    SaveKeyboard(Vec<(String, String)>),
    SaveGroup(&'static str),
    LoadGroup(&'static str),
    ClearGroup(&'static str),
    Manage(Manage),
    Adjust(Preference),
    Arrange,
    Placed(window::Id, Option<Size>, Size),
    Focused(window::Id),
    Unfocused(window::Id),
    CheckActivation(window::Id, Size, bool),
    Key(window::Id, iced::keyboard::Event),
    Record(Surface),
    AcceptKey,
    CancelKey,
    ClearKey,
    Quit,
}

#[derive(Default)]
struct Window {
    parked: bool,
    id: Option<window::Id>,
    page: Page,
    sources: bool,
    folds: std::collections::BTreeSet<&'static str>,
}

#[derive(Default)]
struct App {
    launch: Launch,
    started: bool,
    main: Window,
    quick: Window,
    // Iced may ask for a final title and view before the native close completes.
    closing_quick: Option<window::Id>,
    session: Session,
    tray_online: Option<bool>,
    main_focused: bool,
    activation: Option<(window::Id, Size, bool, std::time::Instant)>,
}

impl App {
    fn demand(&self) -> Demand {
        Demand {
            main: self.main.id.map(|_| self.main.page),
            quick: self.quick.id.map(|_| self.quick.page),
            hz: self.session.hz,
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let activation = Subscription::run_with(self.launch, activation::events);
        if !self.started {
            return activation;
        }
        Subscription::batch([
            activation,
            // Repaint only. The worker owns the acquisition clock.
            iced::time::every(self.demand().period()).map(|_| Message::Redraw),
            window::close_requests().map(Message::Close),
            window::close_events().map(Message::Closed),
            Subscription::run(tray::events),
            iced::event::listen_with(|event, status, id| match event {
                iced::Event::Keyboard(key) if status == iced::event::Status::Ignored => {
                    Some(Message::Key(id, key))
                }
                iced::Event::Window(window::Event::Focused) => Some(Message::Focused(id)),
                iced::Event::Window(window::Event::Unfocused) => Some(Message::Unfocused(id)),
                _ => None,
            }),
        ])
    }

    fn show(&mut self, surface: Surface) -> Task<Message> {
        let target = match surface {
            Surface::Main => &mut self.main,
            Surface::Quick => &mut self.quick,
        };
        // Winit cannot unminimize a Wayland surface. Replace only the parked
        // native window. Keep the page, drafts, folds, and single worker intact.
        let parked = if std::mem::take(&mut target.parked) {
            target.id.take()
        } else {
            None
        };
        if let Some(id) = target.id {
            // On Wayland neither a minimization query nor an ordinary focus
            // request is supported. Try compositor activation first. A single
            // fallback is armed only by an explicit request to show Main.
            if surface == Surface::Main && !self.main_focused {
                return window::is_minimized(id).then(move |state| {
                    if state.is_some() {
                        return window::minimize(id, false).chain(window::gain_focus(id));
                    }
                    window::request_user_attention(id, Some(window::UserAttention::Informational))
                        .chain(window::size(id).then(move |size| {
                            window::is_maximized(id)
                                .map(move |maximized| Message::CheckActivation(id, size, maximized))
                        }))
                });
            }
            return window::gain_focus(id);
        }
        let mut options = surface.settings();
        if surface == Surface::Quick {
            let q = &self.session.quick;
            options.transparent = true;
            options.size.width = f32::from(q.width);
            let max = q.maximum(None);
            options.max_size = Some(max);
            options.size.height = options.size.height.min(max.height);
        }
        let (id, open) = window::open(options);
        target.id = Some(id);
        let open = if surface == Surface::Quick {
            open.map(|_| Message::Arrange)
        } else {
            open.discard()
        };
        if let Some(old) = parked {
            if surface == Surface::Quick {
                self.closing_quick = Some(old);
            }
            Task::batch([open, window::close(old)])
        } else {
            open
        }
    }

    fn cancel_recording(&mut self, surface: Surface) {
        if self.session.recording_surface == Some(surface) {
            self.session.recording = None;
            self.session.recording_surface = None;
        }
    }

    fn close(&mut self, id: window::Id) -> Task<Message> {
        let quick = self.quick.id == Some(id);
        if !quick && self.main.id != Some(id) {
            return Task::none();
        }
        if !quick {
            self.main_focused = false;
            self.activation = None;
        }
        self.cancel_recording(if quick { Surface::Quick } else { Surface::Main });
        // A desktop without a tray needs a way back into the last window.
        let last = self.quick.id.is_none() || self.main.id.is_none();
        let park = last && self.tray_online != Some(true);
        if quick {
            self.quick.parked = park;
        } else {
            self.main.parked = park;
        }
        if park {
            return window::minimize(id, true);
        }
        if quick {
            self.closing_quick = self.quick.id.take();
        } else {
            self.main.id = None;
        }
        window::close(id)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        self.session.telemetry.update(self.demand());
        task
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        use Message::*;
        match message {
            Start => {
                self.started = true;
                tray::sync(&self.session.profiles);
                let open = self.show(match self.launch {
                    Launch::Main => Surface::Main,
                    Launch::Quick => Surface::Quick,
                });
                let acquisition = self
                    .session
                    .telemetry
                    .start(self.demand())
                    .map(|worker| Task::perform(worker, |()| Message::Redraw))
                    .unwrap_or_else(Task::none);
                return Task::batch([open, acquisition]);
            }
            Redraw => {
                if let Some((id, size, maximized, deadline)) = self.activation
                    && std::time::Instant::now() >= deadline
                {
                    self.activation = None;
                    if !self.main_focused && self.main.id == Some(id) {
                        let (new, open) = window::open(window::Settings {
                            size,
                            maximized,
                            ..Surface::Main.settings()
                        });
                        self.main.id = Some(new);
                        return Task::batch([open.discard(), window::close(id)]);
                    }
                }
                if let Some((from, _)) = self.session.gpu_preview {
                    if self
                        .session
                        .telemetry
                        .snapshot()
                        .gpu_mode(std::time::Instant::now(), self.demand())
                        != Some(from)
                    {
                        self.session.gpu_preview = None;
                        self.session.notice =
                            "GPU mode preview cancelled. Check the current firmware readings."
                                .into();
                    }
                }
            }
            Fold(surface, key) => {
                let folds = if surface == Surface::Quick {
                    &mut self.quick.folds
                } else {
                    &mut self.main.folds
                };
                if !folds.remove(key) {
                    folds.insert(key);
                }
            }
            PreviewGpu(pair) => {
                self.session.gpu_preview = pair;
                self.session.notice.clear();
            }
            Recheck => self.session.telemetry.refresh_inventory(),
            Edit(key, value) => self.session.edit(key, value),
            SaveGroup(group) => self.session.save_group(group),
            SaveOne(key, value) => self.session.save_one(key, value),
            SaveKeyboard(entries) => self.session.save_keyboard(entries),
            LoadGroup(group) => self.session.reset_group(group, true),
            ClearGroup(group) => self.session.reset_group(group, false),
            Manage(op) => {
                if !matches!(op, model::Manage::Name(_)) {
                    self.main.folds.remove("Confirm delete");
                    self.quick.folds.remove("Confirm delete");
                }
                let save = !matches!(op, model::Manage::Inspect(_) | model::Manage::Name(_));
                self.session.manage(op);
                if save {
                    tray::sync(&self.session.profiles);
                }
            }
            Adjust(setting) => {
                self.session.quick.adjust(setting);
                self.session.persist();
                if !matches!(setting, Preference::Opacity(_)) {
                    return self.handle(Arrange);
                }
            }
            Arrange => {
                if let Some(id) = self.quick.id {
                    return window::monitor_size(id).then(move |screen| {
                        window::size(id).map(move |size| Placed(id, screen, size))
                    });
                }
            }
            Placed(id, screen, size) if self.quick.id == Some(id) => {
                let q = &self.session.quick;
                let max = q.maximum(screen);
                let size = Size::new(f32::from(q.width), size.height.min(max.height));
                let resize = window::set_max_size(id, Some(max)).chain(window::resize(id, size));
                return match screen {
                    Some(screen) => resize.chain(window::move_to(id, q.position(screen, size))),
                    None => resize,
                };
            }
            Placed(..) => {}
            CheckActivation(id, size, maximized) => {
                if self.main.id == Some(id) && !self.main_focused && !self.main.parked {
                    let deadline =
                        std::time::Instant::now() + std::time::Duration::from_millis(600);
                    self.activation = Some((id, size, maximized, deadline));
                }
            }
            Unfocused(id) => {
                if self.main.id == Some(id) {
                    self.main_focused = false;
                }
            }
            Focused(id) => {
                if self.main.id == Some(id) {
                    self.main_focused = true;
                    self.activation = None;
                    self.main.parked = false;
                }
                if self.quick.id == Some(id) {
                    self.quick.parked = false;
                }
            }
            Record(surface) => {
                self.session.recording_surface = Some(surface);
                self.session.recording = Some(String::new());
            }
            CancelKey => {
                self.session.recording_surface = None;
                self.session.recording = None;
            }
            ClearKey => {
                self.session.recording_surface = None;
                self.session.quick.shortcut.clear();
                self.session.recording = None;
                self.session.persist();
            }
            AcceptKey => {
                self.session.recording_surface = None;
                if let Some(combo) = self.session.recording.take().filter(|s| !s.is_empty()) {
                    self.session.quick.shortcut = combo;
                    self.session.persist();
                }
            }
            Key(id, event) => {
                let owner = match self.session.recording_surface {
                    Some(Surface::Main) => self.main.id,
                    Some(Surface::Quick) => self.quick.id,
                    None => Some(id),
                };
                if owner != Some(id) {
                    return Task::none();
                }
                if let Some(combo) = settings::chord(event) {
                    if self.session.recording.is_some() {
                        if combo == "Escape" {
                            return self.handle(CancelKey);
                        }
                        self.session.recording = Some(combo);
                    } else if self.session.quick.shortcut == combo {
                        return self.handle(ToggleQuick);
                    }
                }
            }
            RefreshAsus => self.session.telemetry.refresh_platform(),
            RefreshGraphics => self.session.telemetry.refresh_graphics(),
            Rate(hz) => {
                self.session.hz = hz.clamp(1, 5);
                self.session.persist();
            }
            Sources(surface) => {
                let window = if surface == Surface::Quick {
                    &mut self.quick
                } else {
                    &mut self.main
                };
                window.sources = !window.sources;
                self.cancel_recording(surface);
                return surface.top();
            }
            Navigate(surface, page) => {
                let target = if surface == Surface::Quick {
                    &mut self.quick
                } else {
                    &mut self.main
                };
                target.folds.remove("Confirm delete");
                let leaving = target.page != page;
                target.page = page;
                target.sources = false;
                if leaving {
                    self.cancel_recording(surface);
                }
                self.session.notice.clear();
                return surface.top();
            }
            ToggleQuick => {
                return match self.quick.id {
                    Some(id) if !self.quick.parked => self.close(id),
                    _ => self.show(Surface::Quick),
                };
            }
            ShowMain => return self.show(Surface::Main),
            ExpandQuick => {
                if let Some(id) = self.quick.id {
                    if self.main.page != self.quick.page || self.quick.sources {
                        self.cancel_recording(Surface::Main);
                    }
                    self.main.page = self.quick.page;
                    self.main.sources = self.quick.sources;
                    self.main.folds = self.quick.folds.clone();
                    let show = self.show(Surface::Main);
                    return Task::batch([show, self.close(id)]);
                }
            }
            Close(id) => return self.close(id),
            Closed(id) => {
                if self.closing_quick == Some(id) {
                    self.closing_quick = None;
                }
            }
            TrayAvailable(online) => {
                self.tray_online = Some(online);
                if !online && self.main.id.is_none() && self.quick.id.is_none() {
                    return self.show(Surface::Main);
                }
            }
            SelectProfile(name) => {
                self.main.folds.remove("Confirm delete");
                self.quick.folds.remove("Confirm delete");
                self.session.select_profile(&name);
                tray::sync(&self.session.profiles);
            }
            Quit => return iced::exit(),
        }
        Task::none()
    }

    fn is_quick(&self, id: window::Id) -> bool {
        self.quick.id == Some(id) || self.closing_quick == Some(id)
    }

    fn title(&self, id: window::Id) -> String {
        if self.is_quick(id) {
            format!("OmaAsus Quick · {}", self.quick.page.label())
        } else {
            format!("OmaAsus · {}", self.main.page.label())
        }
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        let (surface, page) = if self.is_quick(id) {
            (Surface::Quick, self.quick.page)
        } else {
            (Surface::Main, self.main.page)
        };
        ui::shell(
            surface,
            page,
            &self.session,
            self.demand(),
            if surface == Surface::Quick {
                &self.quick
            } else {
                &self.main
            },
            self.tray_online == Some(false),
        )
    }
}

#[cfg(test)]
mod tests;
