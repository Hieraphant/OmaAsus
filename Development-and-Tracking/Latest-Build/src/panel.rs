//! Shared page chrome. Each render borrows a single snapshot, never a device.
pub(crate) use crate::{
    Message,
    ui::{AMBER, BACKGROUND, LINE, MINT, MUTED, PANEL, WHITE, action, box_style, caption},
};
use crate::{
    Page, Session, Surface,
    telemetry::{Demand, Reading, Store, Value},
};
use iced::{
    Center, Fill,
    widget::{button, column, container, row, space, text},
};
use std::{collections::BTreeSet, sync::Arc, time::Instant};

pub type Tile = iced::Element<'static, Message>;
pub fn card(body: impl Into<Tile>) -> Tile {
    container(body.into())
        .padding(12)
        .width(Fill)
        .style(|_| box_style(PANEL, LINE))
        .into()
}
pub fn tag(label: impl Into<String>) -> Tile {
    caption(label.into().to_uppercase()).color(MINT).into()
}
pub fn btn(label: impl Into<String>, active: bool, msg: Option<Message>) -> Tile {
    button(text(label.into()).size(12))
        .padding([6, 8])
        .style(action(active))
        .on_press_maybe(msg)
        .into()
}
pub fn note(label: impl Into<String>) -> Tile {
    text(label.into()).size(12).color(MUTED).into()
}
pub fn heading(label: impl Into<String>) -> Tile {
    text(label.into()).size(16).color(WHITE).into()
}
pub fn split(label: impl Into<String>, value: impl Into<String>) -> Tile {
    row![
        text(label.into())
            .size(13)
            .color(MUTED)
            .width(iced::FillPortion(5)),
        text(value.into())
            .size(13)
            .color(WHITE)
            .width(iced::FillPortion(7))
            .align_x(iced::Right)
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}
pub fn explain(v: &View<'_>, key: &str, value: Tile) -> Tile {
    use iced::widget::tooltip;
    if let Some(reason) = v.problem(key) {
        tooltip(
            value,
            container(note(reason)).max_width(260),
            tooltip::Position::Top,
        )
        .snap_within_viewport(true)
        .padding(8)
        .style(|_| box_style(PANEL, LINE))
        .into()
    } else {
        value
    }
}

pub struct View<'a> {
    pub store: &'a Arc<Store>,
    pub now: Instant,
    pub demand: Demand,
    pub quick: bool,
    pub width: f32,
    pub session: &'a Session,
    pub surface: Surface,
    pub folds: &'a BTreeSet<&'static str>,
}
impl View<'_> {
    pub fn reading(&self, key: &str) -> Option<Reading<'_>> {
        self.store.reading(key, self.now, self.demand)
    }
    pub fn problem(&self, key: &str) -> Option<String> {
        self.reading(key).and_then(|r| crate::readings::problem(&r))
    }

    /// Saved overrides live on the active profile even while Settings is
    /// inspecting a different one. Do not discard drafts when removing one.
    pub fn saved_controls(&self, prefix: &str) -> Option<Tile> {
        use crate::model::Manage;
        let profile = self.session.profiles.current();
        let undo = profile.cleared_in(prefix);
        let mut entries = profile
            .saved
            .iter()
            .filter_map(|(key, value)| {
                let label = key.strip_prefix(prefix)?;
                Some(
                    row![
                        text(format!("{label}   ·   {value}"))
                            .size(12)
                            .color(WHITE)
                            .width(Fill),
                        btn(
                            "Clear",
                            false,
                            Some(Message::Manage(Manage::ClearActive(key.clone())))
                        ),
                    ]
                    .align_y(Center)
                    .spacing(6),
                )
            })
            .peekable();
        if !undo && entries.peek().is_none() {
            return None;
        }
        let title = row![tag("Saved in active profile"), space::horizontal()]
            .align_y(Center)
            .extend(undo.then(|| {
                btn(
                    "Undo clear",
                    false,
                    Some(Message::Manage(Manage::UndoActive)),
                )
            }));
        Some(
            column![title]
                .extend(entries.map(Tile::from))
                .spacing(5)
                .into(),
        )
    }
    pub fn number(&self, key: &str) -> Option<f64> {
        self.reading(key).filter(|r| !r.stale)?.field.numeric()
    }
    pub fn string(&self, key: &str) -> Option<&str> {
        match self
            .reading(key)
            .filter(|r| !r.stale)?
            .field
            .value
            .as_ref()
            .ok()?
        {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }
    pub fn value(&self, key: &str) -> String {
        self.reading(key)
            .map(|r| crate::readings::display(key, &r).0)
            .unwrap_or_else(|| "Unavailable".into())
    }
    pub fn profile(&self) -> &str {
        &self.session.profiles.current().name
    }
    pub fn draft(&self, key: &str) -> &str {
        self.session
            .profiles
            .current()
            .draft
            .get(key)
            .map_or("", String::as_str)
    }
    pub fn saved(&self, key: &str) -> &str {
        self.session
            .profiles
            .current()
            .saved
            .get(key)
            .map_or("", String::as_str)
    }
    pub fn has_previous(&self, key: &str) -> bool {
        self.session.profiles.current().previous.contains_key(key)
    }
    pub fn previous(&self, key: &str) -> &str {
        self.session
            .profiles
            .current()
            .previous
            .get(key)
            .map_or("", String::as_str)
    }
    pub fn expanded(&self, key: &str) -> bool {
        self.folds.contains(key)
    }
}
pub fn content(
    page: Page,
    surface: Surface,
    session: &Session,
    demand: Demand,
    width: f32,
    folds: &BTreeSet<&'static str>,
) -> Tile {
    let store = session.snapshot();
    let quick = surface == Surface::Quick;
    let v = View {
        store: &store,
        now: session.frame_time(),
        demand,
        width,
        quick,
        session,
        surface,
        folds,
    };
    let mut line = row![
        text(page.label())
            .size(if quick { 19 } else { 23 })
            .color(WHITE),
        space::horizontal()
    ]
    .align_y(Center)
    .spacing(7);
    if !quick {
        line = line.push(note(format!("Helper · {}", v.value("system.helper"))));
    }
    line = line.push(btn("Sources", false, Some(Message::Sources(surface))));
    let body = column![
        line,
        row![
            note(format!(
                "{}  ·  {}",
                session.telemetry.mode().label(),
                v.profile()
            )),
            space::horizontal(),
            caption(if session.simulated() {
                "Simulated devices"
            } else {
                "Hardware read-only"
            })
            .color(AMBER)
        ]
        .spacing(6)
    ]
    .spacing(8);
    let mut info = column![].spacing(4);
    if !session.notice.is_empty() {
        info = info.push(note(&session.notice));
    }
    if session.simulated()
        && (session.busy() || session.result(true).is_some() || session.result(false).is_some())
    {
        info = info.push(outcome(session));
    }
    body.push(info)
        .push(match page {
            Page::Processor => crate::processor::view(&v),
            Page::Graphics => crate::graphics::view(&v),
            Page::Cooling => crate::cooling::view(&v),
            Page::Asus => crate::asus::view(&v),
            Page::Settings => crate::settings::view(&v),
            Page::Dashboard => unreachable!(),
        })
        .width(Fill)
        .into()
}
/// Keep the profile result available after independent, manual actions.
pub fn outcome(session: &Session) -> Tile {
    use fa617nt_execution::Outcome;
    if !session.simulated() {
        return note("Local selection only · Hardware read-only");
    }
    let mut body = column![].spacing(4);
    let mut empty = true;
    if let Some(label) = session.pending_action() {
        body = body.push(caption(format!("Applying · {label} …")).color(AMBER));
        empty = false;
    }
    for profile in [true, false] {
        let Some(run) = session.result(profile) else {
            continue;
        };
        empty = false;
        let retry = session.retry_request(run).is_some();
        let ink = if run
            .report
            .items
            .iter()
            .all(|i| i.outcome == Outcome::Applied)
        {
            MINT
        } else {
            AMBER
        };
        let mut summary = row![
            text(format!("{}  ·  {}", run.label, run.report.summary()))
                .size(12)
                .color(ink)
                .width(Fill)
        ]
        .align_y(Center)
        .spacing(5);
        if retry {
            summary = summary.push(btn(
                "Retry",
                false,
                (!session.busy()).then_some(Message::Retry(profile)),
            ));
        }
        body = body.push(summary);
        for item in &run.report.items {
            if item.outcome != Outcome::Applied {
                body = body.push(note(format!("{} · {}", item.key, item.reason)));
            }
        }
    }
    if empty {
        return note("Simulation · No settings applied");
    }
    body.into()
}
