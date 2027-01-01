//! What the window asks the background service, as JSON over the desktop's session bus.
//!
//! Logins are not part of it: other programs can watch the bus, so the window puts
//! them into the keyring itself.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    codes,
    config::{Codes, Effect, History, Lock, Popups, Quiet, Rule, Server, Topic},
    emoji,
    message::Message,
    message::{Action, Media, is_safe_link},
    page::{Page, Part},
    render::{self, Target},
    store::Stored,
};

/// The app's id, and the bus name of the background service.
pub const APP_ID: &str = "io.github.zuusuuz.Ntfly";
pub const SERVICE_PATH: &str = "/io/github/zuusuuz/Ntfly";
/// What the window should open at is in this variable, as JSON with the server, the topic and the search. Unlike
/// arguments, other users of the computer cannot read it.
pub const OPEN_VARIABLE: &str = "NTFLY_OPEN";
/// The bus name of the window, while it is open.
pub const WINDOW_NAME: &str = "io.github.zuusuuz.Ntfly.Window";
pub const WINDOW_PATH: &str = "/io/github/zuusuuz/Ntfly/Window";

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Request {
    /// Answers with [`State`].
    State,
    /// Answers with a list of [`MessageView`], newest first. Without a topic, of all topics.
    Messages {
        #[serde(default)]
        server: String,
        #[serde(default)]
        topic: String,
        #[serde(default)]
        search: String,
        limit: u32,
        /// Those that the user deleted, instead of the others.
        #[serde(default)]
        deleted: bool,
        /// Only from this time on, and before that one, in seconds since 1970.
        #[serde(default)]
        from: Option<i64>,
        #[serde(default)]
        to: Option<i64>,
        /// Only between these times of any day, in minutes since midnight.
        #[serde(default)]
        clock: Option<(u16, u16)>,
        #[serde(default)]
        pinned: bool,
    },
    /// Looks in all topics, and answers with a list of [`Found`], newest first.
    Find {
        search: String,
        limit: u32,
    },
    /// Opens the window at a topic, with this in its search field.
    Show {
        server: String,
        topic: String,
        search: String,
        /// Lets the window come to the front.
        token: String,
    },
    /// Keeps a message at the top of its topic, or no longer.
    Pin {
        server: String,
        topic: String,
        sequence: String,
        on: bool,
    },
    /// Shows a message's popup again at this time, in seconds since 1970, or not without one.
    Snooze {
        server: String,
        topic: String,
        sequence: String,
        until: Option<i64>,
    },
    /// Answers with the time the server will deliver the message at.
    Publish(Publish),
    /// Without a topic, all of them.
    MarkRead {
        #[serde(default)]
        server: String,
        #[serde(default)]
        topic: String,
    },
    /// Puts a message, or all of a topic's messages, away with the deleted ones. The server
    /// keeps them. Answers with a number that brings back exactly these.
    Delete {
        server: String,
        topic: String,
        sequence: Option<String>,
    },
    /// Brings back a deleted message, those of one deletion, or all of a topic's.
    Restore {
        server: String,
        topic: String,
        sequence: Option<String>,
        deletion: Option<i64>,
    },
    /// Removes a deleted message for good, or all of a topic's. Without a topic, all of them.
    Purge {
        #[serde(default)]
        server: String,
        #[serde(default)]
        topic: String,
        sequence: Option<String>,
    },
    /// Answers with a local copy of the picture, video or sound that came with a message, as [`Copy`].
    File {
        server: String,
        topic: String,
        sequence: String,
        /// Fetch it even if it is not on the ntfy server.
        #[serde(default)]
        anywhere: bool,
        /// The user asked for this very file. Otherwise, it is not fetched from computers in the home network,
        /// unless its topic has [`Topic::always_pictures`].
        #[serde(default)]
        asked: bool,
    },
    /// Saves the file that came with a message, of whatever kind.
    SaveFile {
        server: String,
        topic: String,
        sequence: String,
        to: PathBuf,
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
    /// Checks a login, then saves the server with it, like `SaveServer`. The secret waits in the keyring
    /// at [`pending_login`]. A password is only used to get an access token, which is kept in its place.
    /// Answers with an [`Account`].
    SignIn {
        server: Server,
    },
    /// Forgets the login of a server, there as well if it was made for this app.
    SignOut {
        url: String,
    },
    /// Asks the server about the user who is signed in. Answers with an [`Account`].
    Account {
        url: String,
    },
    /// Asks the server what it allows. Answers with [`Limits`].
    Limits {
        url: String,
    },
    RemoveServer {
        url: String,
    },
    /// Adds a topic, or changes the one with the same name. `was` is its name so far, if that changes.
    SaveTopic {
        server: String,
        topic: Topic,
        #[serde(default)]
        was: Option<String>,
    },
    /// Puts the topics of a server into this order, given by their names. Any others follow after them.
    OrderTopics {
        server: String,
        topics: Vec<String>,
    },
    RemoveTopic {
        server: String,
        topic: String,
    },
    SavePopups {
        popups: Popups,
    },
    SaveHistory {
        history: History,
    },
    SaveQuiet {
        quiet: Quiet,
    },
    SaveRules {
        rules: Vec<Rule>,
    },
    SaveCodes {
        codes: Codes,
    },
    SaveLock {
        lock: Lock,
    },
    /// Sets the PIN for locked topics, or changes it, which takes the proof of the `old` one. Locked topics
    /// are open after this. A proof is what the window makes of the PIN and the salt with a slow hash, so
    /// that the PIN itself is never on the bus or in a file.
    SetPin {
        salt: String,
        proof: String,
        #[serde(default)]
        old: Option<String>,
    },
    /// Unlocks all topics for good.
    RemovePin {
        proof: String,
    },
    /// For a PIN that was forgotten: removes it, and the messages of all locked topics for good.
    ResetPin,
    /// Opens the locked topics for a minute.
    Unlock {
        proof: String,
    },
    /// Keeps them open for another minute, if they are.
    StayUnlocked,
    Lock,
    /// Adds "Send with Ntfly" to the menus of the file managers that are installed, or removes it.
    SendFromFiles {
        on: bool,
    },
    /// Lets the user hear a sound, named as in [`Popups::sound`].
    PlaySound {
        sound: String,
    },
    StartAtLogin {
        on: bool,
    },
    /// Writes all settings and topics to a file, with those of the window, which only the window understands.
    /// Logins and the PIN are not in it. Answers with the names of sound files that had to be left out.
    Export {
        to: PathBuf,
        window: serde_json::Value,
        /// With the messages, except those of locked topics.
        #[serde(default)]
        messages: bool,
        /// With the pictures, videos and sounds that came with these messages, as far as they are here.
        #[serde(default)]
        attachments: bool,
    },
    /// Answers with how large such a file would be, as [`Size`](crate::transfer::Size).
    MeasureExport {
        window: serde_json::Value,
    },
    /// Answers with what an import would do, as [`Preview`](crate::transfer::Preview).
    PreviewImport {
        from: PathBuf,
    },
    /// Adds what is in the file: `topics` with their servers, `settings`, and `messages` of topics that are here
    /// then. Answers with why messages are missing, if some are.
    Import {
        from: PathBuf,
        topics: bool,
        settings: bool,
        #[serde(default)]
        messages: bool,
    },
    SaveUpdates {
        check: bool,
    },
    /// Asks GitHub for the newest version now. It is in [`State`] afterwards.
    CheckForUpdates,
    SaveLog {
        on: bool,
    },
    DeleteLog,
    Quit,
}

impl Request {
    /// What kind of request it is, without anything that it is about.
    pub fn name(&self) -> String {
        struct Start(String);
        impl std::fmt::Write for Start {
            fn write_str(&mut self, part: &str) -> std::fmt::Result {
                self.0 += part;
                // The name comes first, and the rest need not be made.
                Err(std::fmt::Error)
            }
        }
        let mut start = Start(String::new());
        let _ = std::fmt::Write::write_fmt(&mut start, format_args!("{self:?}"));
        start.0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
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
    /// The address of a file that stays where it is, instead of `file`.
    pub attach: Option<Link>,
    /// The user wants to see the popup, although the message comes from here.
    pub test: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Link {
    pub url: String,
    pub name: String,
}

/// Where in the keyring a login waits until the server has accepted it.
pub fn pending_login(url: &str) -> String {
    format!("{url} (signing in)")
}

/// What a server says about a user, as far as the window shows it.
#[derive(Debug, Default, Serialize)]
pub struct Account {
    pub username: String,
    /// The plan, on servers that sell some.
    pub tier: Option<String>,
    /// Messages sent today, and how many may be.
    pub messages: u64,
    pub messages_limit: u64,
    /// Bytes of files that are on the server, and how many may be.
    pub files: u64,
    pub files_limit: u64,
    /// The topics on this server that the user follows on other devices.
    pub topics: Vec<AccountTopic>,
}

/// What a server allows this user, or everyone at this address. It leaves out what it does not know.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Limits {
    /// Bytes in one file.
    pub file_size: Option<u64>,
    /// Seconds that files and messages stay on the server.
    pub file_expiry: Option<u64>,
    pub message_expiry: Option<u64>,
    /// Bytes of files that are on the server, and how many may be.
    pub files: Option<u64>,
    pub files_total: Option<u64>,
    /// Bytes that may be sent and fetched in a day.
    pub bandwidth: Option<u64>,
    /// Messages sent today, and how many may be. Those that arrive do not count.
    pub messages: Option<u64>,
    pub messages_total: Option<u64>,
    /// When that starts over, in seconds since 1970. Older servers do not say it.
    pub resets_at: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct AccountTopic {
    pub name: String,
    pub display_name: String,
}

#[derive(Debug, Serialize)]
pub struct State {
    /// The version of the service, which stays the old one after an update until it is started again.
    pub version: &'static str,
    pub servers: Vec<ServerState>,
    pub popups: Popups,
    pub history: History,
    pub quiet: Quiet,
    pub codes: Codes,
    pub rules: Vec<Rule>,
    pub lock: LockState,
    pub updates: UpdateState,
    pub log: LogState,
    pub starts_at_login: bool,
    /// Whether the file managers offer to send files.
    pub send_from_files: bool,
    /// How many messages can be brought back.
    pub deleted: u32,
    /// The folder with the history and pictures. A Flatpak has one of its own.
    pub data: String,
}

#[derive(Debug, Serialize)]
pub struct UpdateState {
    /// Whether it is done every day.
    pub check: bool,
    /// The newest version, or an empty text before the first check.
    pub latest: String,
    /// When that was found out, or 0.
    pub checked: i64,
}

#[derive(Debug, Serialize)]
pub struct LogState {
    pub on: bool,
    /// Where the log is. There is none before it was first turned on.
    pub file: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
pub struct LockState {
    #[serde(flatten)]
    pub settings: Lock,
    /// Whether there is a PIN, and what belongs into its proof.
    pub pin: bool,
    pub salt: String,
    /// Whether the PIN was entered, so that locked topics can be read.
    pub open: bool,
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
    /// Whether it is muted now, for a while or for good.
    pub quiet: bool,
    pub unread: u32,
    /// Nothing came for longer than the user expects, since this time.
    pub silent_since: Option<i64>,
    /// Its messages can only be read once the PIN is entered.
    pub closed: bool,
    /// The server does not let the user read it. The other topics are not affected.
    pub refused: bool,
}

/// A message that a search found, for other programs to list.
#[derive(Debug, Deserialize, Serialize)]
pub struct Found {
    pub server: String,
    pub topic: String,
    pub title: String,
    /// The topic's name and when it came.
    pub about: String,
}

/// A local copy of a file.
#[derive(Debug, Serialize)]
pub struct Copy {
    pub path: PathBuf,
    /// Whether it is a picture that moves.
    pub moves: bool,
    /// For a document, the kinds whose program may open it, best first.
    pub kinds: &'static [&'static str],
}

/// The colour of a highlight that names none.
const MARK: &str = "#e5a50a";

/// A message, ready to be shown.
#[derive(Debug, Serialize)]
pub struct MessageView {
    pub server: String,
    pub topic: String,
    pub sequence: String,
    pub time: i64,
    /// The icons of the message's tags.
    pub icons: String,
    pub title: String,
    /// Tags that have no icon.
    pub tags: Vec<String>,
    pub priority: u8,
    /// The text, in pieces that are drawn one below the other.
    pub parts: Vec<Part>,
    /// The text as it was sent, if it looks very different in `parts`.
    pub raw: Option<String>,
    /// All of it in a line.
    pub brief: String,
    pub sent: bool,
    pub unread: bool,
    pub pinned: bool,
    /// When its popup comes back, in seconds since 1970.
    pub snoozed: Option<i64>,
    /// When it will be deleted by itself.
    pub expires: Option<i64>,
    /// A login code in it.
    pub code: Option<String>,
    /// The colour that a rule marks it with, or empty.
    pub highlight: String,
    pub click: Option<String>,
    pub file: Option<FileView>,
    pub actions: Vec<ActionView>,
}

#[derive(Debug, Serialize)]
pub struct FileView {
    pub name: String,
    /// What to call it on this computer.
    pub save_name: String,
    pub size: Option<u64>,
    pub expires: Option<i64>,
    pub url: Option<String>,
    /// What it can be shown as.
    pub media: Option<Media>,
    /// It can be fetched and opened in another program.
    pub opens: bool,
    /// The ntfy server keeps it, so that showing it tells nobody else.
    pub on_server: bool,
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
    /// Where an `http` button sends its request. The sender chose its label, which may say anything.
    pub address: Option<String>,
}

/// A message in a single line.
pub fn brief(m: &Message) -> String {
    let text = render::body(m.text(), m.is_markdown(), Target::Plain);
    let first = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("A file");
    if m.title.is_empty() { first.to_owned() } else { format!("{}: {first}", m.title) }
}

/// The colour that a message is highlighted in, if one of the rules says so.
pub fn highlight<'a>(rules: &'a [Rule], server: &str, m: &Message) -> Option<&'a str> {
    let rule = rules.iter().find(|rule| rule.effect == Effect::Highlight && rule.fits(server, m))?;
    Some(if rule.color.is_empty() { MARK } else { &rule.color })
}

impl MessageView {
    pub fn new(stored: Stored, rules: &[Rule]) -> Self {
        let Stored { server, message: m, unread, sent, pinned, snoozed, expires } = stored;
        let highlight = highlight(rules, &server, &m).map(str::to_owned);
        let (icons, tags) = emoji::split(&m.tags);
        // The file itself says as much.
        let Page { parts, raw } =
            if m.only_names_file() { Page::default() } else { Page::new(m.text(), m.is_markdown()) };
        Self {
            icons: icons.join(" "),
            tags: tags.into_iter().map(str::to_owned).collect(),
            priority: m.priority(),
            brief: brief(&m),
            parts,
            raw,
            sent,
            unread,
            pinned,
            snoozed,
            expires,
            code: codes::find(&m.title, &m.message),
            highlight: highlight.unwrap_or_default(),
            sequence: m.sequence().to_owned(),
            time: m.time,
            title: m.title,
            topic: m.topic,
            click: m.click.filter(|url| is_safe_link(url)),
            file: m.attachment.map(|a| FileView {
                media: a.media(),
                opens: a.document().is_some() && a.on_server(&server).is_some(),
                on_server: a.on_server(&server).is_some(),
                save_name: a.file_name(),
                name: a.shown_name(),
                size: a.size,
                expires: a.expires,
                url: Some(a.url).filter(|url| is_safe_link(url)),
            }),
            actions: m.actions.into_iter().enumerate().filter_map(|(i, a)| action_view(i, a)).collect(),
            server,
        }
    }
}

fn action_view(index: usize, a: Action) -> Option<ActionView> {
    let mut address = None;
    let value = match a.action.as_str() {
        "view" => Some(a.url.filter(|url| is_safe_link(url))?),
        "http" => {
            address = Some(a.url.filter(|url| is_safe_link(url))?);
            None
        }
        "copy" => Some(a.text_to_copy()?),
        // `broadcast` exists only on Android.
        _ => return None,
    };
    Some(ActionView { index, kind: a.action, label: a.label, value, address })
}
