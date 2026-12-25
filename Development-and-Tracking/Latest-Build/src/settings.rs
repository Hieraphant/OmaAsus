//! Local preferences, saved overrides and read-only installation inventory.
use crate::{
    Page,
    model::{BUILTINS, Manage, Preference, Profile},
    panel::*,
};
use iced::{
    Center, Fill,
    keyboard::{Event, Key, key::Named},
    widget::{Row, column, row, slider, space, text, text_input},
};

pub fn chord(event: Event) -> Option<String> {
    let Event::KeyPressed {
        key,
        modifiers,
        repeat: false,
        ..
    } = event
    else {
        return None;
    };
    let name = match key {
        Key::Named(Named::Escape) => return Some("Escape".into()),
        Key::Named(
            Named::Tab
            | Named::Shift
            | Named::Control
            | Named::Super
            | Named::Alt
            | Named::Meta
            | Named::AltGraph,
        ) => return None,
        Key::Character(s) => s.to_uppercase(),
        Key::Named(n) => format!("{n:?}"),
        _ => return None,
    };
    if name.chars().any(char::is_control) {
        return None;
    }
    let mut parts = Vec::new();
    if modifiers.control() {
        parts.push("Ctrl");
    }
    if modifiers.alt() {
        parts.push("Alt");
    }
    if modifiers.logo() {
        parts.push("Super");
    }
    if parts.is_empty()
        && !name
            .strip_prefix('F')
            .is_some_and(|s| s.parse::<u8>().is_ok())
    {
        return None;
    }
    if modifiers.shift() {
        parts.push("Shift");
    }
    parts.push(&name);
    Some(parts.join("+"))
}
fn manage(label: &str, op: Manage) -> Tile {
    btn(label, false, Some(Message::Manage(op)))
}
fn saved_settings(profile: &Profile, active: bool) -> Tile {
    let mut body = column![].spacing(6);
    if profile.saved.is_empty() {
        return note("No saved overrides.");
    }
    for (key, value) in &profile.saved {
        let clear = if active {
            Manage::ClearActive(key.clone())
        } else {
            Manage::Clear(Some(key.clone()))
        };
        body = body.push(
            row![
                column![caption(key), text(value.clone()).size(13).color(WHITE)].width(Fill),
                manage("Clear", clear)
            ]
            .align_y(Center)
            .spacing(8),
        );
    }
    body.into()
}
fn fold(v: &View<'_>, key: &'static str, hide: &str) -> Tile {
    btn(
        if v.expanded(key) { hide } else { key },
        v.expanded(key),
        Some(Message::Fold(v.surface, key)),
    )
}

fn quick_profiles(v: &View<'_>) -> Tile {
    let p = &v.session.profiles;
    let active = p.current();
    let mut current = Row::new().spacing(4);
    let mut default = Row::new().spacing(4);
    for (i, item) in p.list.iter().enumerate() {
        current = current.push(btn(
            &item.name,
            i == p.active,
            (!v.session.busy()).then(|| Message::SelectProfile(item.name.clone())),
        ));
        default = default.push(btn(
            &item.name,
            i == p.fallback,
            Some(Message::Manage(Manage::SetDefault(i))),
        ));
    }
    let controls = row![
        btn(
            "Clear profile settings",
            false,
            (!active.saved.is_empty()).then_some(Message::Manage(Manage::ClearActiveAll))
        ),
        btn(
            "Undo",
            false,
            active
                .can_undo()
                .then_some(Message::Manage(Manage::UndoActive))
        )
    ]
    .spacing(5);
    let mut body = column![
        row![
            tag("Active profile"),
            space::horizontal(),
            fold(v, "Manage profiles", "Compact view")
        ]
        .align_y(Center),
        current.wrap(),
        tag("Saved settings"),
        saved_settings(active, true)
    ]
    .spacing(6);
    if active.can_undo() || !active.saved.is_empty() {
        body = body.push(controls);
    }
    card(body.push(tag("Default profile")).push(default.wrap()))
}
fn profiles(v: &View<'_>) -> Tile {
    let p = &v.session.profiles;
    let selected = &p.list[p.selected];
    let custom = p.selected >= BUILTINS.len();
    let mut choices = Row::new().spacing(5);
    for (i, item) in p.list.iter().enumerate() {
        choices = choices.push(btn(
            &item.name,
            i == p.selected,
            Some(Message::Manage(Manage::Inspect(i))),
        ));
    }
    let mut title = row![heading("App profiles"), space::horizontal()]
        .spacing(5)
        .align_y(Center);
    if v.quick {
        title = title.push(fold(v, "Manage profiles", "Compact"));
    }
    title = title.push(manage("+ New", Manage::New));
    let mut body = column![
        title,
        note(format!(
            "Active  ·  {}      Default  ·  {}",
            v.profile(),
            p.list[p.fallback].name
        )),
        choices.wrap(),
        row![
            text_input("Profile name", &p.editing)
                .style(crate::ui::field)
                .on_input(|s| Message::Manage(Manage::Name(s)))
                .on_submit(Message::Manage(Manage::Rename))
                .size(13)
                .padding(7)
                .width(Fill),
            manage("Rename", Manage::Rename)
        ]
        .spacing(6)
        .align_y(Center),
        row![
            tag(if custom { "Custom" } else { "Built-in" }),
            space::horizontal(),
            note(format!("{} saved settings", selected.saved.len()))
        ]
        .align_y(Center)
    ]
    .spacing(8);
    body = body.push(saved_settings(selected, false));
    let mut tools = Row::new().spacing(5);
    if p.selected != p.active {
        tools = tools.push(btn(
            "Use locally",
            false,
            (!v.session.busy()).then(|| Message::UseLocal(selected.name.clone())),
        ));
    }
    tools = tools
        .push(btn(
            "Activate",
            false,
            (v.session.simulated() && !v.session.busy())
                .then(|| Message::SelectProfile(selected.name.clone())),
        ))
        .push(manage("Duplicate", Manage::Duplicate))
        .push(btn(
            "Make default",
            false,
            (p.selected != p.fallback).then_some(Message::Manage(Manage::Default)),
        ));
    let mut clear = Row::new()
        .spacing(5)
        .push(btn(
            "Clear profile settings",
            false,
            (!selected.saved.is_empty()).then_some(Message::Manage(Manage::Clear(None))),
        ))
        .push(btn(
            "Undo",
            false,
            selected.can_undo().then_some(Message::Manage(Manage::Undo)),
        ));
    if custom {
        let key = "Confirm delete";
        clear = clear.push(btn(
            if v.expanded(key) {
                "Cancel"
            } else {
                "Delete…"
            },
            false,
            Some(Message::Fold(v.surface, key)),
        ));
        if v.expanded(key) {
            clear = clear.push(manage("Confirm deletion", Manage::Delete));
        }
    }
    body = body.push(tools.wrap()).push(clear.wrap());
    if matches!(
        v.session.telemetry.mode(),
        crate::telemetry::Mode::Fixture(_)
    ) {
        body = body.push(note("Fixture changes last until Quit."));
    }
    body.into()
}
fn apply(v: &View<'_>) -> Tile {
    use fa617nt_execution::Fault;
    let p = &v.session.profiles;
    let sim = v.session.simulated();
    let available = sim && !v.session.busy();
    let toggle = |label: &str, startup: bool, active: bool| {
        btn(
            format!("{label}  ·  {}", if active { "On" } else { "Off" }),
            active,
            available.then_some(Message::SetAuto {
                startup,
                enabled: !active,
            }),
        )
    };
    let mut body=column![
        tag("Profile behavior"),
        note(if sim {"Activate applies saved settings to simulated devices. Use locally only selects a profile."} else {"Use locally selects a profile. Execution requires simulation."}),
        toggle("Apply once at startup",true,sim&&p.startup),
        toggle("Reapply on resume or charger change",false,sim&&p.reapply),
        note("OS power mode stays independent of app profiles.")
    ].spacing(8);
    if sim {
        body = body
            .push(tag("Simulate an event"))
            .push(
                row![
                    btn(
                        "Resume",
                        false,
                        available.then_some(Message::SimulateEvent("Resume"))
                    ),
                    btn(
                        "Charger change",
                        false,
                        available.then_some(Message::SimulateEvent("Charger change"))
                    )
                ]
                .spacing(5)
                .wrap(),
            )
            .push(tag("Next device command"))
            .push(
                row![
                    btn(
                        "Fail",
                        false,
                        available.then_some(Message::Inject(Fault::Fail))
                    ),
                    btn(
                        "Mismatch",
                        false,
                        available.then_some(Message::Inject(Fault::Mismatch))
                    ),
                    btn(
                        "Unavailable",
                        false,
                        available.then_some(Message::Inject(Fault::Unavailable))
                    )
                ]
                .spacing(5)
                .wrap(),
            )
            .push(note(
                "Simulation uses separate preferences. Quitting resets simulated devices.",
            ));
    }
    body.into()
}
fn helper(v: &View<'_>) -> Tile {
    let key = "Setup guide";
    let mut list = column![
        row![
            heading("Hardware helper"),
            space::horizontal(),
            caption(v.value("system.helper")).color(
                if v.string("system.helper") == Some("Running") {
                    MINT
                } else {
                    MUTED
                }
            )
        ]
        .align_y(Center),
        note("Readings and local edits are available. This build sends no hardware commands."),
        row![
            btn(
                "Setup instructions",
                v.expanded(key),
                Some(Message::Fold(v.surface, key))
            ),
            btn("Re-check", false, Some(Message::Recheck))
        ]
        .spacing(6)
    ]
    .spacing(8);
    if v.expanded(key) {
        list=list.push(note("Run OmaAsus as your signed-in user. Follow INSTALL.md to install the helper and its matching policy, bus and service files. Reload the system manager and D-Bus as described there, then select Re-check. The bus status only reports whether the service owns its name."));
        for key in v.store.keys().filter(|k| k.starts_with("system.files.")) {
            let field = v.reading(key).unwrap().field;
            list = list
                .push(split(&field.label, v.value(key)))
                .push(caption(&field.source));
        }
    }
    card(list)
}
fn quick(v: &View<'_>) -> Tile {
    use Preference::*;
    let q = &v.session.quick;
    let mut anchors = Row::new().spacing(5);
    for (i, label) in ["Left", "Top center", "Right"].iter().enumerate() {
        anchors = anchors.push(btn(*label, q.anchor == i, Some(Message::Adjust(Anchor(i)))))
    }
    let title: Tile = if v.quick {
        row![
            tag("Window position"),
            space::horizontal(),
            fold(v, "Window size", "Hide size")
        ]
        .align_y(Center)
        .into()
    } else {
        row![
            heading("Quick mini window"),
            space::horizontal(),
            btn("Toggle Quick", false, Some(Message::ToggleQuick))
        ]
        .align_y(Center)
        .into()
    };
    let mut body = column![title, anchors.wrap()].spacing(8);
    if !v.quick || v.expanded("Window size") {
        for (label, value, low, high, step, unit, setting) in [
            (
                "Width",
                q.width,
                360,
                640,
                10,
                "px",
                Width as fn(u16) -> Preference,
            ),
            ("Max height", q.height, 390, 1600, 10, "px", Height),
            ("Margin", q.margin, 0, 64, 2, "px", Margin),
            ("Opacity", q.opacity, 50, 100, 1, "%", Opacity),
        ] {
            let show = if label == "Max height" && value == 390 {
                "Screen".into()
            } else {
                format!("{value} {unit}")
            };
            body = body.push(split(label, show)).push(
                slider(low..=high, value, move |x| Message::Adjust(setting(x)))
                    .step(step as u16)
                    .style(crate::ui::rail)
                    .height(15),
            );
        }
        body=body.push(note("Position and margins depend on the window manager. Opacity adjusts the Quick background."));
    }
    body = body.push(tag("Keyboard shortcut"));
    if v.session
        .recording_surface
        .is_some_and(|owner| owner != v.surface)
    {
        body = body.push(note("Recording a shortcut in the other window."));
    } else if let Some(combo) = &v.session.recording {
        body = body
            .push(note(
                "Press a combination with Ctrl, Alt or Super, or a function key. Esc cancels.",
            ))
            .push(heading(if combo.is_empty() {
                "Waiting for keys…"
            } else {
                combo
            }))
            .push(
                row![
                    btn("Cancel", false, Some(Message::CancelKey)),
                    btn(
                        "Use this key",
                        false,
                        (!combo.is_empty()).then_some(Message::AcceptKey)
                    )
                ]
                .spacing(5),
            );
    } else {
        body = body
            .push(split(
                "Toggle Quick",
                if q.shortcut.is_empty() {
                    "Unassigned"
                } else {
                    &q.shortcut
                },
            ))
            .push(
                row![
                    btn("Record shortcut", false, Some(Message::Record(v.surface))),
                    btn(
                        "Clear",
                        false,
                        (!q.shortcut.is_empty()).then_some(Message::ClearKey)
                    )
                ]
                .spacing(5),
            );
    }
    card(body.push(note("Works while OmaAsus has focus. For global access, bind omaasus toggle in desktop shortcuts.")))
}
fn inventory(v: &View<'_>) -> Tile {
    let key = "Inventory";
    let mut list = column![
        row![
            heading("Detected hardware"),
            space::horizontal(),
            btn(
                if v.expanded(key) { "Less" } else { "Details" },
                false,
                Some(Message::Fold(v.surface, key))
            )
        ]
        .align_y(Center),
        split("Active profile", v.profile()),
        split("Machine", v.value("system.machine")),
        split("Processor", v.value("cpu.model")),
        split("Radeon 680M", v.value("igpu.status")),
        split("RX 7700S", v.value("rx.status")),
        split("power-profiles-daemon", v.value("system.ppd"))
    ]
    .spacing(7);
    if v.expanded(key) {
        for section in v.store.sections(Page::Settings, v.quick) {
            if section.name == "Hardware helper" {
                continue;
            }
            list = list.push(tag(section.name));
            for key in section.keys {
                if matches!(
                    key,
                    "system.machine" | "cpu.model" | "igpu.status" | "rx.status" | "system.ppd"
                ) {
                    continue;
                }
                if let Some(r) = v.reading(key) {
                    list = list.push(split(&r.field.label, v.value(key)));
                }
            }
        }
    }
    card(list)
}
pub fn view(v: &View<'_>) -> Tile {
    let hz = v.session.hz;
    let wide = v.width >= 800.;
    let tray=card(column![
        heading("System tray"),
        note("Close either window to keep OmaAsus in the tray. Without a tray, the last window minimizes."),
        split("Click","Toggle Quick"),
        split("Middle-click","Show main window"),
        split("Right-click","Profiles, windows and Quit")
    ].spacing(7));
    if v.quick {
        let profiles = if v.expanded("Manage profiles") {
            card(column![profiles(v), apply(v)].spacing(9))
        } else {
            quick_profiles(v)
        };
        let mut rates = Row::new().spacing(5);
        for n in 1..=5 {
            rates = rates.push(btn(&format!("{n} Hz"), n == hz, Some(Message::Rate(n))));
        }
        let mut body = column![
            profiles,
            card(column![tag("Sensor sampling"), rates.wrap()].spacing(6)),
            quick(v),
            fold(v, "Desktop details", "Hide desktop details")
        ]
        .spacing(8);
        if v.expanded("Desktop details") {
            body = body.push(helper(v)).push(tray).push(inventory(v));
        }
        return body.into();
    }
    let cadence=card(column![
        heading("Shared telemetry"),
        split("Sensor sampling",format!("{hz} Hz · {} ms",1000/hz as u16)),
        slider(1..=5,hz,Message::Rate).style(crate::ui::rail),
        note("One CPU, GPU and fan stream for both windows. APU readings and GPU details use separate schedules.")
    ].spacing(8));
    let left = column![helper(v), tray, cadence].spacing(10).width(Fill);
    if wide {
        column![
            card(
                row![
                    iced::widget::container(profiles(v)).width(iced::FillPortion(3)),
                    iced::widget::container(apply(v)).width(iced::FillPortion(2))
                ]
                .spacing(24)
            ),
            row![left, iced::widget::container(quick(v)).width(Fill)].spacing(10),
            inventory(v)
        ]
        .spacing(10)
        .into()
    } else {
        column![
            card(profiles(v)),
            card(apply(v)),
            quick(v),
            left,
            inventory(v)
        ]
        .spacing(9)
        .into()
    }
}
