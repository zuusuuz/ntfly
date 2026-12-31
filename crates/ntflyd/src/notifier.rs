//! Shows popups through the notification service of Linux desktops.

use std::{cell::RefCell, collections::HashMap};

use anyhow::{Result, bail};
use futures_util::StreamExt;
use ntfly_core::api::APP_ID;
use zbus::{Variant, proxy};

use crate::{
    bus::Bus,
    desktop,
    popup::{Abilities, Notice, Shown, Sign, Sound},
    sounds,
};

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

pub struct Notifier {
    proxy: NotificationsProxy<'static>,
    shown: RefCell<HashMap<u32, Shown>>,
}

impl Notifier {
    pub async fn new(bus: &Bus) -> Result<Self> {
        Ok(Self { proxy: NotificationsProxy::new(bus).await?, shown: RefCell::default() })
    }

    /// Asked each time, because the desktop's notification service can be replaced while we run.
    pub async fn abilities(&self) -> Result<Abilities> {
        let all = self.proxy.get_capabilities().await?;
        let can = |what: &str| all.iter().any(|a| a == what);
        Ok(Abilities { markup: can("body-markup"), buttons: can("actions") })
    }

    /// Shows a popup, in place of the one that the same message has already.
    pub async fn show(&self, shown: Shown, notice: &Notice<'_>) -> Result<()> {
        let replaces = shown.sequence.as_deref().and_then(|s| self.find(&shown.server, &shown.topic, Some(s)));
        let id = self.send(replaces.unwrap_or(0), notice).await?;
        self.shown.borrow_mut().insert(id, shown);
        Ok(())
    }

    /// Shows a popup that nothing can be done with.
    pub async fn tell(&self, notice: &Notice<'_>) -> Result<()> {
        self.send(0, notice).await.map(drop)
    }

    async fn send(&self, replaces: u32, notice: &Notice<'_>) -> Result<u32> {
        let mut hints: HashMap<&str, Variant<'_>> = HashMap::from([
            ("urgency", notice.urgency.into()),
            ("category", "im.received".into()),
            ("desktop-entry", APP_ID.into()),
            // KDE shows this beside the app name.
            ("x-kde-origin-name", notice.label.into()),
        ]);
        if let Some(image) = notice.image {
            hints.insert("image-path", image.to_string_lossy().into_owned().into());
        }
        // KDE shows a large preview of files. Elsewhere, there is only room for one picture.
        if let Some(picture) = notice.picture {
            let address = reqwest::Url::from_file_path(picture).map(String::from);
            match address {
                Ok(address) if self.proxy.get_capabilities().await?.iter().any(|a| a == "x-kde-urls") => {
                    hints.insert("x-kde-urls", vec![address].into());
                }
                _ => drop(hints.insert("image-path", picture.to_string_lossy().into_owned().into())),
            }
        }
        // The desktop knows best when to be silent, for example while its user must not be disturbed.
        let plays = matches!(notice.sound, Sound::Desktop | Sound::File(_))
            && self.proxy.get_capabilities().await?.iter().any(|a| a == "sound");
        match &notice.sound {
            Sound::Usual => {}
            Sound::Silent => drop(hints.insert("suppress-sound", true.into())),
            Sound::Desktop if plays => drop(hints.insert("sound-name", "message-new-instant".into())),
            Sound::File(file) if plays => {
                hints.insert("sound-file", file.to_string_lossy().into_owned().into());
            }
            sound => {
                let file = if let Sound::File(file) = sound { Some(file.clone()) } else { None };
                tokio::task::spawn_local(async move { sounds::play(file.as_deref()).await.ok() });
            }
        }
        let inside = desktop::own_icons().map(|icons| icons.join(format!("hicolor/scalable/apps/{APP_ID}.svg")));
        let icon = match (notice.sign, inside.as_deref().and_then(|icon| icon.to_str())) {
            (Sign::Problem, _) => "dialog-warning",
            (_, Some(inside)) => inside,
            (Sign::Message, _) => desktop::icon(APP_ID, "mail-message-new"),
            (Sign::Warning, _) => desktop::icon(APP_ID, "dialog-warning"),
        };
        let buttons: Vec<&str> = notice.buttons.iter().flat_map(|(key, text)| [*key, *text]).collect();
        let time = if notice.lasting { 0 } else { -1 };
        Ok(self.proxy.notify("Ntfly", replaces, icon, notice.title, notice.body, &buttons, hints, time).await?)
    }

    fn find(&self, server: &str, topic: &str, sequence: Option<&str>) -> Option<u32> {
        let shown = self.shown.borrow();
        let is_it = |s: &Shown| s.server == server && s.topic == topic && s.sequence.as_deref() == sequence;
        shown.iter().find(|(_, s)| is_it(s)).map(|(&id, _)| id)
    }

    async fn close_id(&self, id: u32) {
        self.shown.borrow_mut().remove(&id);
        // It may be gone already, which is what we want.
        let _ = self.proxy.close_notification(id).await;
    }

    pub async fn close(&self, server: &str, topic: &str, sequence: Option<&str>) {
        while let Some(id) = self.find(server, topic, sequence) {
            self.close_id(id).await;
        }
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

    /// Calls `clicked` with the key of every button that is pressed, for as long as the desktop runs.
    pub async fn listen(&self, clicked: impl Fn(Shown, String)) -> Result<()> {
        let mut clicks = self.proxy.receive_action_invoked().await?;
        let mut closed = self.proxy.receive_notification_closed().await?;
        let mut tokens = self.proxy.receive_activation_token().await?;
        loop {
            tokio::select! {
                // A token comes just before the click that it belongs to.
                biased;
                Some(signal) = tokens.next() => {
                    let args = signal.args()?;
                    if let Some(shown) = self.shown.borrow_mut().get_mut(&args.id) {
                        shown.token = Some(args.activation_token.clone());
                    }
                }
                Some(signal) = clicks.next() => {
                    let args = signal.args()?;
                    let shown = self.shown.borrow().get(&args.id).cloned();
                    if let Some(shown) = shown {
                        clicked(shown, args.action_key.clone());
                    }
                }
                Some(signal) = closed.next() => {
                    self.shown.borrow_mut().remove(&signal.args()?.id);
                }
                else => bail!("the desktop session ended"),
            }
        }
    }
}
