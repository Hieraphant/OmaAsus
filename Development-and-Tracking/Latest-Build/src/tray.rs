//! Session-bus adapter. The tray sends the same messages as the windows.
use iced::futures::{SinkExt, Stream, StreamExt, channel::mpsc};
use ksni::{
    MenuItem, Tray, TrayMethods,
    menu::{RadioGroup, RadioItem, StandardItem},
};

use super::{Message, model::Profiles};
use std::sync::OnceLock;
use tokio::sync::watch;

type Menu = (Vec<String>, usize);
fn state() -> &'static watch::Sender<Menu> {
    static STATE: OnceLock<watch::Sender<Menu>> = OnceLock::new();
    STATE.get_or_init(|| watch::channel(Profiles::default().menu()).0)
}
pub fn sync(profiles: &Profiles) {
    let next = profiles.menu();
    state().send_if_modified(|menu| {
        if *menu != next {
            *menu = next;
            true
        } else {
            false
        }
    });
}

struct Item {
    tx: mpsc::UnboundedSender<Message>,
    profiles: Menu,
}

impl Item {
    fn send(&self, message: Message) {
        let _ = self.tx.unbounded_send(message);
    }

    fn action(label: &str, message: Message) -> MenuItem<Self> {
        StandardItem {
            label: label.into(),
            activate: Box::new(move |item: &mut Self| item.send(message.clone())),
            ..Default::default()
        }
        .into()
    }
}

impl Tray for Item {
    fn id(&self) -> String {
        "omaasus-fa617nt".into()
    }

    fn title(&self) -> String {
        "OmaAsus · Read-only".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        // Three monitor bars in network-order ARGB, no icon-theme dependency.
        let mut data = vec![0; 32 * 32 * 4];
        for (start, top) in [(4, 14), (13, 4), (22, 9)] {
            for y in top..28 {
                for x in start..start + 6 {
                    let offset = (y * 32 + x) * 4;
                    data[offset..offset + 4].copy_from_slice(&[255, 119, 216, 177]);
                }
            }
        }
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data,
        }]
    }

    fn activate(&mut self, _: i32, _: i32) {
        self.send(Message::ToggleQuick);
    }

    fn secondary_activate(&mut self, _: i32, _: i32) {
        self.send(Message::ShowMain);
    }

    fn watcher_online(&self) {
        self.send(Message::TrayAvailable(true));
    }

    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        self.send(Message::TrayAvailable(false));
        true
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            Self::action("Show main window", Message::ShowMain),
            Self::action("Toggle Quick", Message::ToggleQuick),
            MenuItem::Separator,
            StandardItem {
                label: "App profiles · Local only".into(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            RadioGroup {
                selected: self.profiles.1,
                options: self
                    .profiles
                    .0
                    .iter()
                    .map(|p| RadioItem {
                        label: p.clone(),
                        ..Default::default()
                    })
                    .collect(),
                select: Box::new(|item: &mut Self, index| {
                    if let Some(p) = item.profiles.0.get(index) {
                        item.send(Message::SelectProfile(p.clone()));
                    }
                }),
            }
            .into(),
            MenuItem::Separator,
            Self::action("Quit OmaAsus", Message::Quit),
        ]
    }
}

pub fn events() -> impl Stream<Item = Message> {
    iced::stream::channel(8, async move |mut output| {
        let (tx, mut events) = mpsc::unbounded();
        let mut changes = state().subscribe();
        let item = Item {
            tx,
            profiles: changes.borrow_and_update().clone(),
        };
        // A missing watcher reports offline during spawn. Queue initial readiness
        // first, and forward nothing until registration itself succeeds.
        item.send(Message::TrayAvailable(true));
        match item.assume_sni_available(true).spawn().await {
            Ok(handle) => loop {
                tokio::select! {
                  event=events.next()=>{let Some(event)=event else{break};if output.send(event).await.is_err(){return;}},
                  changed=changes.changed()=>{
                      if changed.is_err(){break}
                      let profiles=changes.borrow_and_update().clone();
                      if handle.update(move|tray|tray.profiles=profiles).await.is_none(){break}
                  }
                }
            },
            Err(error) => eprintln!("Tray unavailable: {error}"),
        }
        let _ = output.send(Message::TrayAvailable(false)).await;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_menu_use_the_app_message_channel() {
        let (tx, mut rx) = mpsc::unbounded();
        let mut item = Item {
            tx,
            profiles: Profiles::default().menu(),
        };
        item.activate(0, 0);
        item.secondary_activate(0, 0);
        assert_eq!(rx.try_recv(), Ok(Message::ToggleQuick));
        assert_eq!(rx.try_recv(), Ok(Message::ShowMain));
        for entry in item.menu() {
            match entry {
                MenuItem::RadioGroup(group) => (group.select)(&mut item, 2),
                MenuItem::Standard(action) if action.label == "Quit OmaAsus" => {
                    (action.activate)(&mut item)
                }
                _ => (),
            }
        }
        assert_eq!(
            rx.try_recv(),
            Ok(Message::SelectProfile("Performance".into()))
        );
        assert_eq!(rx.try_recv(), Ok(Message::Quit));
    }
}
