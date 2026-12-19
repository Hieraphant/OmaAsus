//! Keep one UI and one sampler per desktop session. Only window actions are
//! exposed on this bus name. This service has no device or helper interface.
use iced::futures::{SinkExt, Stream, StreamExt, channel::mpsc};
use zbus::{Connection, Error, fdo::RequestNameFlags};

use crate::Message;

const NAME: &str = "io.github.Hieraphant.OmaAsus";
const PATH: &str = "/io/github/Hieraphant/OmaAsus";

#[derive(Debug, Clone, Copy, Default, Hash, PartialEq, Eq)]
pub enum Launch {
    #[default]
    Main,
    Quick,
}

struct Windows(mpsc::UnboundedSender<Message>);

#[zbus::interface(name = "io.github.Hieraphant.OmaAsus")]
impl Windows {
    fn show(&self) {
        let _ = self.0.unbounded_send(Message::ShowMain);
    }

    fn toggle(&self) {
        let _ = self.0.unbounded_send(Message::ToggleQuick);
    }
}

async fn register(windows: Windows) -> zbus::Result<Connection> {
    zbus::connection::Builder::session()?
        .serve_at(PATH, windows)?
        .build()
        .await
}

pub fn events(&launch: &Launch) -> impl Stream<Item = Message> + use<> {
    iced::stream::channel(8, async move |mut output| {
        let (tx, mut events) = mpsc::unbounded();
        if let Ok(bus) = register(Windows(tx)).await {
            match bus
                .request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into())
                .await
            {
                Ok(_) => {
                    let _ = output.send(Message::Start).await;
                    while let Some(event) = events.next().await {
                        if output.send(event).await.is_err() {
                            break;
                        }
                    }
                    return;
                }
                Err(Error::NameTaken) => {
                    let method = match launch {
                        Launch::Main => "Show",
                        Launch::Quick => "Toggle",
                    };
                    if let Err(error) = bus
                        .call_method(Some(NAME), PATH, Some(NAME), method, &())
                        .await
                    {
                        eprintln!("Could not contact the running window: {error}");
                    }
                    let _ = output.send(Message::Quit).await;
                    return;
                }
                Err(error) => eprintln!("Session registration unavailable: {error}"),
            }
        }
        // Still usable on a desktop without a session bus.
        let _ = output.send(Message::Start).await;
    })
}
