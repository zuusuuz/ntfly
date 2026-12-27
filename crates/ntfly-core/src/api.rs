//! What the window asks the background service, as JSON over the desktop's session bus.
//!
//! Logins are not part of it: other programs can watch the bus, so the window puts
//! them into the keyring itself.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    config::{Popups, Server, Topic},
    emoji,
    message::{Action, is_safe_link},
    render,
    store::Stored,
};

/// The app's id, and the bus name of the background service.
pub const APP_ID: &str = "io.github.zuusuuz.Ntfly";
pub const SERVICE_PATH: &str = "/io/github/zuusuuz/Ntfly";
/// The bus name of the window, while it is open.
pub const WINDOW_NAME: &str = "io.github.zuusuuz.Ntfly.Window";
pub const WINDOW_PATH: &str = "/io/github/zuusuuz/Ntfly/Window";

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Request {
    /// Answers with [`State`].
    State,
    /// Answers with a list of [`MessageView`], newest first.
    Messages {
        server: String,
        topic: String,
        #[serde(default)]
        search: String,
        limit: u32,
    },
    /// Answers with the time the server will deliver the message at.
    Publish(Publish),
    MarkRead {
        server: String,
        topic: String,
    },
    /// Presses an `http` button of a message.
    Act {
        server: String,
        topic: String,
        sequence: String,
        index: usize,
    },
    /// The topic the user is looking at, or none. It gets no popups.
    Viewing {
        at: Option<(String, String)>,
    },
    /// Adds a server, or changes the one with the same address, but not its topics.
    SaveServer {
        server: Server,
    },
    RemoveServer {
        url: String,
    },
    /// Adds a topic, or changes the one with the same name.
    SaveTopic {
        server: String,
        topic: Topic,
    },
    RemoveTopic {
        server: String,
        topic: String,
    },
    SavePopups {
        popups: Popups,
    },
    Quit,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Publish {
    pub server: String,
    pub topic: String,
    pub title: String,
    pub message: String,
    pub tags: Vec<String>,
    /// 1 to 5. 0 leaves it to the server.
    pub priority: u8,
    /// When to deliver, in any form that ntfy understands. Empty means now.
    pub delay: String,
    pub file: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
pub struct State {
    pub servers: Vec<ServerState>,
    pub popups: Popups,
}

#[derive(Debug, Serialize)]
pub struct ServerState {
    /// Without its topics, which follow below.
    pub server: Server,
    /// Why the server is not connected.
    pub problem: Option<String>,
    pub topics: Vec<TopicState>,
}

#[derive(Debug, Serialize)]
pub struct TopicState {
    #[serde(flatten)]
    pub topic: Topic,
    pub unread: u32,
}

/// A message, ready to be shown.
#[derive(Debug, Serialize)]
pub struct MessageView {
    pub sequence: String,
    pub time: i64,
    /// With the icons of the message's tags.
    pub title: String,
    /// Tags that have no icon.
    pub tags: Vec<String>,
    pub priority: u8,
    pub html: String,
    pub sent: bool,
    pub unread: bool,
    pub click: Option<String>,
    pub file: Option<FileView>,
    pub actions: Vec<ActionView>,
}

#[derive(Debug, Serialize)]
pub struct FileView {
    pub name: String,
    pub size: Option<u64>,
    pub expires: Option<i64>,
    pub url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ActionView {
    /// Position in the message's own list.
    pub index: usize,
    /// `view`, `http` or `copy`.
    pub kind: String,
    pub label: String,
    /// The link to open or the text to copy.
    pub value: Option<String>,
}

impl From<Stored> for MessageView {
    fn from(Stored { message: m, unread, sent }: Stored) -> Self {
        let (icons, tags) = emoji::split(&m.tags);
        let title = icons.into_iter().chain(Some(m.title.as_str()).filter(|t| !t.is_empty())).collect::<Vec<_>>();
        Self {
            title: title.join(" "),
            tags: tags.into_iter().map(str::to_owned).collect(),
            priority: m.priority(),
            html: render::page(&m.message, m.is_markdown()),
            sent,
            unread,
            sequence: m.sequence().to_owned(),
            time: m.time,
            click: m.click.filter(|url| is_safe_link(url)),
            file: m.attachment.map(|a| FileView {
                name: a.name,
                size: a.size,
                expires: a.expires,
                url: Some(a.url).filter(|url| is_safe_link(url)),
            }),
            actions: m.actions.into_iter().enumerate().filter_map(|(i, a)| action_view(i, a)).collect(),
        }
    }
}

fn action_view(index: usize, a: Action) -> Option<ActionView> {
    let value = match a.action.as_str() {
        "view" => Some(a.url.filter(|url| is_safe_link(url))?),
        "http" => {
            a.url.filter(|url| is_safe_link(url))?;
            None
        }
        "copy" => Some(a.value?),
        // `broadcast` exists only on Android.
        _ => return None,
    };
    Some(ActionView { index, kind: a.action, label: a.label, value })
}
