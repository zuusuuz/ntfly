//! What popups say. How they get on screen is up to `notifier`, which differs between systems.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};

use anyhow::Result;
use ntfly_core::{
    codes,
    config::{Markdown, Popups as Options, Topic},
    emoji,
    message::{Action, Media, Message, is_misleading, is_safe_link},
    render::{self, Target},
};

use tokio::task::AbortHandle;

use crate::{notifier::Notifier, sounds};

/// The keys of our own buttons. Those of a message have numbers.
pub const COPY: &str = "copy";
/// Opens the window, which asks for the PIN.
pub const PIN: &str = "pin";
/// A click on the popup itself.
pub const OPEN_KEY: &str = "default";
pub const SNOOZE: &str = "snooze";
/// In minutes, except for the last one.
pub const SNOOZES: [(&str, &str); 3] =
    [("snooze 15", "In 15 minutes"), ("snooze 60", "In 1 hour"), ("snooze morning", "In the morning")];
/// The same in the popup about a new version, which belongs to no topic.
pub const UPDATE: &str = "(update)";
/// Stands for the sequence of a message in the popup about a silent topic.
pub const SILENCE: &str = "(silence)";

/// The same for popups about a server, which have no topic, and about one that refuses a topic.
pub const OFFLINE: &str = "(offline)";
pub const MISSED: &str = "(missed)";
pub const REFUSED: &str = "(refused)";

/// A popup that is on screen, or in the desktop's notification list. What its buttons do is looked up
/// in the history when one is pressed, so that waiting popups cost next to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub server: String,
    pub topic: String,
    /// None for a summary of several messages.
    pub sequence: Option<String>,
    /// Lets a program opened from this popup come to the front.
    pub token: Option<String>,
}

impl Shown {
    fn new(server: &str, topic: &str, sequence: Option<&str>) -> Self {
        Self { server: server.to_owned(), topic: topic.to_owned(), sequence: sequence.map(str::to_owned), token: None }
    }
}

/// What the desktop's popups are able to do.
pub struct Abilities {
    pub markup: bool,
    pub buttons: bool,
}

pub enum Sound {
    /// Nothing is said about it.
    Usual,
    Silent,
    /// The desktop's own sound for messages.
    Desktop,
    File(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    Message,
    Warning,
    Problem,
}

/// A popup, as far as it is the same on every desktop.
pub struct Notice<'a> {
    /// The topic's name for the user.
    pub label: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub sign: Sign,
    /// A small one that stands for the topic.
    pub image: Option<&'a Path>,
    /// The one that came with the message.
    pub picture: Option<&'a Path>,
    /// Keys and texts. The key `default` stands for a click on the popup itself.
    pub buttons: &'a [(&'a str, &'a str)],
    /// From 0 to 2.
    pub urgency: u8,
    /// It stays until the user has seen it.
    pub lasting: bool,
    pub sound: Sound,
}

/// Far more than any title needs.
const MAX_TITLE: usize = 300;
const OPEN: (&str, &str) = (OPEN_KEY, "Open");

impl<'a> Notice<'a> {
    fn new(label: &'a str, title: &'a str, body: &'a str) -> Self {
        let (sign, sound) = (Sign::Message, Sound::Usual);
        Self {
            label,
            title,
            body,
            sign,
            image: None,
            picture: None,
            buttons: &[OPEN],
            urgency: 1,
            lasting: false,
            sound,
        }
    }
}

pub struct Popups {
    pub notifier: Notifier,
    pub options: RefCell<Options>,
    /// Where our own sounds are kept.
    sounds: PathBuf,
    /// Popups that wait for their picture: server, topic and sequence.
    waiting: RefCell<Vec<([String; 3], AbortHandle)>>,
}

impl Popups {
    pub fn new(notifier: Notifier, options: Options, sounds: PathBuf) -> Self {
        Self { notifier, options: RefCell::new(options), sounds, waiting: RefCell::default() }
    }

    /// Lets a sound be heard, as the settings name it.
    pub async fn play(&self, sound: &str) -> Result<()> {
        sounds::play(sounds::file(sound, &self.sounds)?.as_deref()).await
    }

    /// Remembers a popup that waits, so that it does not come once its message is read or gone.
    pub fn wait(&self, server: &str, m: &Message, task: AbortHandle) {
        let key = [server, &m.topic, m.sequence()].map(str::to_owned);
        self.waiting.borrow_mut().push((key, task));
    }

    /// Ends the wait for a popup, whose task calls this itself right before it shows it.
    pub fn arrived(&self, server: &str, m: &Message) {
        self.waiting.borrow_mut().retain(|([s, t, q], _)| (&**s, &**t, &**q) != (server, &m.topic, m.sequence()));
    }

    /// Forgets popups that still wait.
    pub fn stop(&self, server: &str, topic: &str, sequence: Option<&str>) {
        self.waiting.borrow_mut().retain(|([s, t, q], task)| {
            let is_it = s == server && t == topic && sequence.is_none_or(|sequence| q == sequence);
            if is_it {
                task.abort();
            }
            !is_it
        });
    }

    /// `silent` is for popups without a sound, whatever the settings say. `offer_code` adds a button for a login code.
    pub async fn show(
        &self,
        server: &str,
        m: &Message,
        topic: &Topic,
        picture: Option<&Path>,
        silent: bool,
        offer_code: bool,
    ) -> Result<()> {
        let label = topic.label();
        let can = self.notifier.abilities().await?;
        let options = self.options.borrow().clone();
        let locked = topic.hides_text();
        let hide = options.hide_text || locked;
        // The settings may have changed while it was on its way.
        let picture = picture.filter(|_| options.shows_picture(topic));
        let target = if can.markup { Target::Markup } else { Target::Plain };
        let markdown = match options.markdown {
            Markdown::Auto => m.is_markdown(),
            Markdown::Always => true,
            Markdown::Never => false,
        };

        let (icons, tags) = emoji::split(&m.tags);
        let title = if m.title.is_empty() || hide { label } else { &m.title };
        let mut summary = if hide { String::new() } else { icons.join(" ") };
        if !summary.is_empty() {
            summary.push(' ');
        }
        // Desktops show a line of it, and some take long over more.
        summary.extend(title.chars().filter(|c| !is_misleading(*c)).take(MAX_TITLE));

        // The picture or the line about the file says as much.
        let text = if m.only_names_file() { "" } else { m.text() };
        let mut body = render::body(text, markdown, target);
        let plain = |text: String| if target == Target::Markup { render::escape(&text) } else { text };
        // Not every Windows can show WebP pictures.
        let shows = picture.is_some_and(|file| !cfg!(windows) || file.extension().is_none_or(|end| end != "webp"));
        if let Some(file) = m.attachment.as_ref().filter(|_| !shows) {
            // The names of clips are often long and say little.
            body.push_str(&match file.media() {
                _ if file.is_from_giphy() => "\nGIF".into(),
                Some(Media::Video) => "\nVideo".into(),
                _ => plain(format!("\nAttachment: {}", file.shown_name())),
            });
        }
        if !tags.is_empty() {
            body.push_str(&plain(format!("\nTags: {}", tags.join(", "))));
        }
        let mut body = body.trim_start_matches('\n');
        if locked {
            body = "Notification received. Unlock to view.";
        } else if hide {
            body = "New message";
        }

        let actions = buttons(m);
        let keys: Vec<String> = (0..actions.len()).map(|i| i.to_string()).collect();
        let copy = codes::find(&m.title, &m.message).filter(|_| offer_code && !locked);
        let copy = copy.map(|code| if hide { "Copy code".into() } else { format!("Copy {code}") });
        let mut buttons = Vec::new();
        if can.buttons {
            // Clicking the popup opens its link, or else the window.
            buttons.push(OPEN);
            if locked {
                buttons.push((PIN, "Enter PIN"));
            }
            if !hide {
                buttons.extend(keys.iter().zip(&actions).map(|(key, action)| (key.as_str(), action.label.as_str())));
            }
            buttons.extend(copy.as_deref().map(|copy| (COPY, copy)));
            if options.snooze {
                buttons.push((SNOOZE, "Snooze"));
            }
        }

        let priority = m.priority();
        let urgency = match priority {
            1 | 2 => 0,
            5 => 2,
            _ => 1,
        };
        let sound = if topic.sound.is_empty() { &options.sound } else { &topic.sound };
        let sound = if silent || sound == "none" || priority < options.sound_priority {
            Sound::Silent
        } else {
            match sounds::file(sound, &self.sounds) {
                Ok(None) => Sound::Desktop,
                Ok(Some(file)) => Sound::File(file),
                Err(e) => {
                    crate::app::report(&e);
                    Sound::Usual
                }
            }
        };
        let image = topic.icon_image.as_deref().filter(|image| image.exists());
        let lasting = options.stays(topic, priority);
        let notice = Notice::new(label, &summary, body);
        let notice = Notice { image, picture, buttons: &buttons, urgency, lasting, sound, ..notice };
        self.notifier.show(Shown::new(server, &m.topic, Some(m.sequence())), &notice).await
    }

    /// One popup for many messages, after a time without connection.
    pub async fn show_summary(&self, server: &str, topic: &str, label: &str, count: usize) -> Result<()> {
        let title = format!("{count} new messages in {label}");
        self.notifier.show(Shown::new(server, topic, None), &Notice::new(label, &title, "")).await
    }

    /// Asks when a message should come back, in place of its popup. It stays if that one did.
    pub async fn ask_when(&self, shown: Shown, label: &str, title: &str, lasting: bool) -> Result<()> {
        let [a, b, c] = SNOOZES;
        let notice = Notice::new(label, title, "When should this come back?");
        let notice = Notice { buttons: &[OPEN, a, b, c], lasting, sound: Sound::Silent, ..notice };
        self.notifier.show(shown, &notice).await
    }

    /// Warns that a topic was silent for too long. This stays until the user has seen it.
    pub async fn show_silence(&self, server: &str, topic: &str, label: &str, text: &str) -> Result<()> {
        self.close(server, topic, SILENCE).await;
        let title = format!("No news from {label}");
        let notice = Notice { sign: Sign::Warning, lasting: true, ..Notice::new(label, &title, text) };
        self.notifier.show(Shown::new(server, topic, Some(SILENCE)), &notice).await
    }

    /// Warns of something that keeps messages from coming, in place of an earlier warning of the same kind.
    pub async fn warn(&self, server: &str, topic: &str, kind: &str, title: &str, text: &str) -> Result<()> {
        let can = self.notifier.abilities().await?;
        let text = if can.markup { render::escape(text) } else { text.to_owned() };
        let notice = Notice { sign: Sign::Warning, lasting: true, ..Notice::new("Ntfly", title, &text) };
        self.notifier.show(Shown::new(server, topic, Some(kind)), &notice).await
    }

    /// Tells that there is a newer version. A click opens its page.
    pub async fn show_update(&self, version: &str) -> Result<()> {
        let title = format!("Ntfly {version} is available");
        let notice = Notice::new("Ntfly", &title, "Open its page for what is new and the files to install.");
        self.notifier.show(Shown::new("", "", Some(UPDATE)), &notice).await
    }

    /// Tells the user about a problem with something they clicked.
    pub async fn show_problem(&self, topic: &str, text: &str) -> Result<()> {
        let notice = Notice { sign: Sign::Problem, buttons: &[], ..Notice::new(topic, text, "") };
        self.notifier.tell(&notice).await
    }

    pub async fn close(&self, server: &str, topic: &str, sequence: &str) {
        self.stop(server, topic, Some(sequence));
        self.notifier.close(server, topic, Some(sequence)).await;
    }

    pub async fn close_topic(&self, server: &str, topic: &str) {
        self.stop(server, topic, None);
        self.notifier.close_topic(server, topic).await;
    }
}

/// The buttons of a message that work here, in the order of their keys.
pub fn buttons(m: &Message) -> Vec<&Action> {
    m.actions.iter().filter(|a| is_supported(a)).collect()
}

/// `broadcast` exists only on Android.
fn is_supported(action: &Action) -> bool {
    match action.action.as_str() {
        "view" => action.url.as_deref().is_some_and(is_safe_link),
        "http" => action.url.as_deref().is_some_and(|u| is_safe_link(u) && !u.starts_with("mailto")),
        "copy" => action.value.is_some(),
        _ => false,
    }
}
