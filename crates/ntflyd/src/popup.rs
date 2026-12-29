//! Popups, through the desktop's own notification service.

use std::{cell::RefCell, collections::HashMap, path::PathBuf};

use anyhow::Result;
use ntfly_core::{
    api::APP_ID,
    codes,
    config::{Markdown, Popups as Options, Topic},
    emoji,
    message::{Action, Message, is_safe_link},
    render::{self, Target},
};
use zbus::{Connection, Variant, proxy};

use crate::{desktop, sounds};

#[proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
pub trait Notifications {
    fn get_capabilities(&self) -> zbus::Result<Vec<String>>;
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Variant<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;
    fn close_notification(&self, id: u32) -> zbus::Result<()>;
    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;
    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
    #[zbus(signal)]
    fn activation_token(&self, id: u32, activation_token: String) -> zbus::Result<()>;
}

/// The keys of our own buttons. Those of a message have numbers.
pub const COPY: &str = "copy";
pub const SNOOZE: &str = "snooze";
/// In minutes, except for the last one.
pub const SNOOZES: [(&str, &str); 3] =
    [("snooze 15", "In 15 minutes"), ("snooze 60", "In 1 hour"), ("snooze morning", "In the morning")];
/// Stands for the sequence of a message in the popup about a silent topic.
pub const SILENCE: &str = "(silence)";

/// A popup that is on screen, or in the desktop's notification list.
#[derive(Clone)]
pub struct Shown {
    pub server: String,
    pub topic: String,
    /// None for a summary of several messages.
    pub sequence: Option<String>,
    pub click: Option<String>,
    pub actions: Vec<Action>,
    /// The login code that its button copies.
    pub code: Option<String>,
    /// Lets a program opened from this popup come to the front.
    pub token: Option<String>,
}

pub struct Popups {
    pub proxy: NotificationsProxy<'static>,
    pub options: RefCell<Options>,
    shown: RefCell<HashMap<u32, Shown>>,
    /// Where our own sounds are kept.
    sounds: PathBuf,
}

impl Popups {
    pub async fn new(bus: &Connection, options: Options, sounds: PathBuf) -> Result<Self> {
        Ok(Self {
            proxy: NotificationsProxy::new(bus).await?,
            options: RefCell::new(options),
            shown: RefCell::default(),
            sounds,
        })
    }

    /// Lets a sound be heard, as the settings name it.
    pub async fn play(&self, sound: &str) -> Result<()> {
        sounds::play(sounds::file(sound, &self.sounds)?.as_deref()).await
    }

    /// `silent` is for popups without a sound, whatever the settings say. `offer_code` adds a button for a login code.
    pub async fn show(&self, server: &str, m: &Message, topic: &Topic, silent: bool, offer_code: bool) -> Result<()> {
        let label = topic.label();
        // Asked each time, because the desktop's notification service can be replaced while we run.
        let abilities = self.proxy.get_capabilities().await?;
        let can = |what: &str| abilities.iter().any(|a| a == what);
        let options = self.options.borrow().clone();
        let target = if can("body-markup") { Target::Markup } else { Target::Plain };
        let markdown = match options.markdown {
            Markdown::Auto => m.is_markdown(),
            Markdown::Always => true,
            Markdown::Never => false,
        };

        let (icons, tags) = emoji::split(&m.tags);
        let title = if m.title.is_empty() || options.hide_text { label } else { &m.title };
        let mut summary = if options.hide_text { String::new() } else { icons.join(" ") };
        if !summary.is_empty() {
            summary.push(' ');
        }
        summary.push_str(title);

        let mut body = render::body(&m.message, markdown, target);
        let plain = |text: String| if target == Target::Markup { render::escape(&text) } else { text };
        if let Some(file) = &m.attachment {
            body.push_str(&plain(format!("\nAttachment: {}", file.name)));
        }
        if !tags.is_empty() {
            body.push_str(&plain(format!("\nTags: {}", tags.join(", "))));
        }
        if options.hide_text {
            body = "New message".into();
        }

        let click = m.click.clone().filter(|url| is_safe_link(url));
        let actions: Vec<Action> = m.actions.iter().filter(|a| is_supported(a)).cloned().collect();
        let keys: Vec<String> = (0..actions.len()).map(|i| i.to_string()).collect();
        let code = codes::find(&m.title, &m.message).filter(|_| offer_code);
        let copy =
            code.as_ref().map(|code| if options.hide_text { "Copy code".into() } else { format!("Copy {code}") });
        let mut buttons = Vec::new();
        if can("actions") {
            // Clicking the popup opens its link, or else the window.
            buttons.extend(["default", "Open"]);
        }
        if can("actions") && !options.hide_text {
            for (key, action) in keys.iter().zip(&actions) {
                buttons.extend([key.as_str(), action.label.as_str()]);
            }
        }
        if can("actions") {
            if let Some(copy) = &copy {
                buttons.extend([COPY, copy]);
            }
            if options.snooze {
                buttons.extend([SNOOZE, "Snooze"]);
            }
        }

        let priority = m.priority();
        let urgency: u8 = match priority {
            1 | 2 => 0,
            5 => 2,
            _ => 1,
        };
        let mut hints = hints(label, urgency);
        if let Some(image) = topic.icon_image.as_ref().filter(|image| image.exists()) {
            hints.insert("image-path", image.to_string_lossy().into_owned().into());
        }
        let sound = if topic.sound.is_empty() { &options.sound } else { &topic.sound };
        if silent || sound == "none" || priority < options.sound_priority {
            hints.insert("suppress-sound", true.into());
        } else {
            match sounds::file(sound, &self.sounds) {
                // The desktop knows best when to be silent, for example while its user must not be disturbed.
                Ok(None) if can("sound") => drop(hints.insert("sound-name", "message-new-instant".into())),
                Ok(Some(file)) if can("sound") => {
                    hints.insert("sound-file", file.to_string_lossy().into_owned().into());
                }
                Ok(file) => {
                    tokio::task::spawn_local(async move { sounds::play(file.as_deref()).await.ok() });
                }
                Err(e) => eprintln!("ntflyd: {e:#}"),
            }
        }

        let replaces = self.find(server, &m.topic, m.sequence()).unwrap_or(0);
        let id = self
            .proxy
            .notify("Ntfly", replaces, desktop::icon(APP_ID, "mail-message-new"), &summary, &body, &buttons, hints, -1)
            .await?;
        self.shown.borrow_mut().insert(
            id,
            Shown {
                server: server.to_owned(),
                topic: m.topic.clone(),
                sequence: Some(m.sequence().to_owned()),
                click,
                actions,
                code,
                token: None,
            },
        );
        Ok(())
    }

    /// One popup for many messages, after a time without connection.
    pub async fn show_summary(&self, server: &str, topic: &str, label: &str, count: usize) -> Result<()> {
        let summary = format!("{count} new messages in {label}");
        let id = self
            .proxy
            .notify(
                "Ntfly",
                0,
                desktop::icon(APP_ID, "mail-message-new"),
                &summary,
                "",
                &["default", "Open"],
                hints(label, 1),
                -1,
            )
            .await?;
        let shown = Shown {
            server: server.to_owned(),
            topic: topic.to_owned(),
            sequence: None,
            click: None,
            actions: Vec::new(),
            code: None,
            token: None,
        };
        self.shown.borrow_mut().insert(id, shown);
        Ok(())
    }

    /// Asks when a message should come back, in place of its popup.
    pub async fn ask_when(&self, shown: Shown, label: &str, title: &str) -> Result<()> {
        let mut buttons = vec!["default", "Open"];
        for (key, name) in SNOOZES {
            buttons.extend([key, name]);
        }
        let text = "When should this come back?";
        let mut hints = hints(label, 1);
        hints.insert("suppress-sound", true.into());
        let icon = desktop::icon(APP_ID, "mail-message-new");
        let id = self.proxy.notify("Ntfly", 0, icon, title, text, &buttons, hints, -1).await?;
        self.shown.borrow_mut().insert(id, shown);
        Ok(())
    }

    /// Warns that a topic was silent for too long. This stays until the user has seen it.
    pub async fn show_silence(&self, server: &str, topic: &str, label: &str, text: &str) -> Result<()> {
        self.close(server, topic, SILENCE).await;
        let (summary, icon) = (format!("No news from {label}"), desktop::icon(APP_ID, "dialog-warning"));
        let id = self.proxy.notify("Ntfly", 0, icon, &summary, text, &["default", "Open"], hints(label, 1), 0).await?;
        let shown = Shown {
            server: server.to_owned(),
            topic: topic.to_owned(),
            sequence: Some(SILENCE.into()),
            click: None,
            actions: Vec::new(),
            code: None,
            token: None,
        };
        self.shown.borrow_mut().insert(id, shown);
        Ok(())
    }

    /// Tells the user about a problem with something they clicked.
    pub async fn show_problem(&self, topic: &str, text: &str) -> Result<()> {
        self.proxy.notify("Ntfly", 0, "dialog-warning", text, "", &[], hints(topic, 1), -1).await?;
        Ok(())
    }

    fn find(&self, server: &str, topic: &str, sequence: &str) -> Option<u32> {
        let shown = self.shown.borrow();
        shown
            .iter()
            .find(|(_, s)| s.server == server && s.topic == topic && s.sequence.as_deref() == Some(sequence))
            .map(|(&id, _)| id)
    }

    pub async fn close(&self, server: &str, topic: &str, sequence: &str) {
        if let Some(id) = self.find(server, topic, sequence) {
            self.close_id(id).await;
        }
    }

    pub async fn close_id(&self, id: u32) {
        self.shown.borrow_mut().remove(&id);
        // It may be gone already, which is what we want.
        let _ = self.proxy.close_notification(id).await;
    }

    pub async fn close_topic(&self, server: &str, topic: &str) {
        let ids: Vec<u32> = {
            let shown = self.shown.borrow();
            shown.iter().filter(|(_, s)| s.server == server && s.topic == topic).map(|(&id, _)| id).collect()
        };
        for id in ids {
            self.close_id(id).await;
        }
    }

    pub fn get(&self, id: u32) -> Option<Shown> {
        self.shown.borrow().get(&id).cloned()
    }

    pub fn forget(&self, id: u32) {
        self.shown.borrow_mut().remove(&id);
    }

    pub fn set_token(&self, id: u32, token: String) {
        if let Some(shown) = self.shown.borrow_mut().get_mut(&id) {
            shown.token = Some(token);
        }
    }
}

fn hints(topic: &str, urgency: u8) -> HashMap<&'static str, Variant<'static>> {
    HashMap::from([
        ("urgency", urgency.into()),
        ("category", "im.received".into()),
        ("desktop-entry", APP_ID.into()),
        // KDE shows this beside the app name.
        ("x-kde-origin-name", topic.to_owned().into()),
    ])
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
