mod activation;
mod model;
mod tray;
mod ui;

use activation::Launch;
use iced::{Element, Size, Subscription, Task, window};
use model::{Page, Profile, SAMPLE_INTERVAL, Session};

fn main() -> iced::Result {
    let mut args = std::env::args_os().skip(1);
    let launch = match (args.next(), args.next()) {
        (None, None) => Launch::Main,
        (Some(arg), None) if arg == "toggle" => Launch::Quick,
        (Some(arg), None) if arg == "--help" || arg == "-h" => {
            println!("Usage: omaasus [toggle]");
            return Ok(());
        }
        _ => {
            eprintln!("Usage: omaasus [toggle]");
            std::process::exit(2);
        }
    };
    iced::daemon(
        move || App {
            launch,
            ..App::default()
        },
        App::update,
        App::view,
    )
    .title(App::title)
    .subscription(App::subscription)
    .theme(|_: &App, _| iced::Theme::Dark)
    .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    Main,
    Quick,
}

impl Surface {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Message {
    Start,
    Tick,
    Navigate(Surface, Page),
    ToggleQuick,
    ShowMain,
    ExpandQuick,
    Close(window::Id),
    Closed(window::Id),
    TrayAvailable(bool),
    SelectProfile(Profile),
    Quit,
}

#[derive(Default)]
struct Window {
    id: Option<window::Id>,
    page: Page,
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
}

impl App {
    fn subscription(&self) -> Subscription<Message> {
        let activation = Subscription::run_with(self.launch, activation::events);
        if !self.started {
            return activation;
        }
        Subscription::batch([
            activation,
            iced::time::every(SAMPLE_INTERVAL).map(|_| Message::Tick),
            window::close_requests().map(Message::Close),
            window::close_events().map(Message::Closed),
            Subscription::run(tray::events),
        ])
    }

    fn show(&mut self, surface: Surface) -> Task<Message> {
        let target = match surface {
            Surface::Main => &mut self.main,
            Surface::Quick => &mut self.quick,
        };
        if let Some(id) = target.id {
            return window::minimize(id, false).chain(window::gain_focus(id));
        }
        let (id, open) = window::open(surface.settings());
        target.id = Some(id);
        open.discard()
    }

    fn close(&mut self, id: window::Id) -> Task<Message> {
        let quick = self.quick.id == Some(id);
        if !quick && self.main.id != Some(id) {
            return Task::none();
        }
        // A desktop without a tray needs a way back into the last window.
        let last = self.quick.id.is_none() || self.main.id.is_none();
        if last && self.tray_online != Some(true) {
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
        use Message::*;
        match message {
            Start => {
                self.started = true;
                return self.show(match self.launch {
                    Launch::Main => Surface::Main,
                    Launch::Quick => Surface::Quick,
                });
            }
            Tick => self.session.tick(),
            Navigate(Surface::Main, page) => self.main.page = page,
            Navigate(Surface::Quick, page) => self.quick.page = page,
            ToggleQuick => {
                return match self.quick.id {
                    Some(id) => self.close(id),
                    None => self.show(Surface::Quick),
                };
            }
            ShowMain => return self.show(Surface::Main),
            ExpandQuick => {
                if let Some(id) = self.quick.id {
                    self.main.page = self.quick.page;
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
            SelectProfile(profile) => self.session.profile = profile,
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
            self.tray_online == Some(false),
        )
    }
}

#[cfg(test)]
mod tests;
