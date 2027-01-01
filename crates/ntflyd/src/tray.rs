//! The tray icon and its menu.

use anyhow::Result;
use ksni::{MenuItem, ToolTip, TrayMethods, menu::StandardItem};
use tokio::sync::mpsc::UnboundedSender;

use crate::{bus::Bus, desktop};

pub enum Command {
    Open { token: Option<String> },
    MarkRead { server: String, topic: String },
    TogglePause,
    Quit,
}

pub struct TopicLine {
    pub server: String,
    pub topic: String,
    pub label: String,
    pub unread: u32,
}

/// What the tray icon tells.
#[derive(Default)]
pub struct Overview {
    pub topics: Vec<TopicLine>,
    /// One line per server that is not connected.
    pub problems: Vec<String>,
    pub paused: bool,
    /// Whether a server could not be reached for a while.
    pub offline: bool,
}

pub struct Tray(ksni::Handle<Icon>);

impl Tray {
    pub async fn start(_: &Bus, commands: UnboundedSender<Command>) -> Result<Self> {
        let icon = Icon { commands, now: Overview::default() };
        // Flatpak gives out no names like the one trays usually take. They work without it.
        let icon = icon.assume_sni_available(true).disable_dbus_name(desktop::in_flatpak());
        Ok(Self(icon.spawn().await?))
    }

    pub async fn update(&self, now: Overview) {
        self.0.update(|icon| icon.now = now).await;
    }

    pub async fn shutdown(&self) {
        self.0.shutdown().await;
    }
}

struct Icon {
    commands: UnboundedSender<Command>,
    now: Overview,
}

impl Overview {
    fn unread(&self) -> u32 {
        self.topics.iter().map(|t| t.unread).sum()
    }

    fn summary(&self) -> String {
        if self.offline {
            return "Not connected, alerts may be late".into();
        }
        match (self.unread(), self.paused) {
            (_, true) => "Popups paused".into(),
            (0, _) => "No new messages".into(),
            (1, _) => "1 new message".into(),
            (n, _) => format!("{n} new messages"),
        }
    }
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        ntfly_core::api::APP_ID.into()
    }

    fn title(&self) -> String {
        "Ntfly".into()
    }

    fn icon_name(&self) -> String {
        // The paused one is the desktop's own, which people know.
        let ours = "io.github.zuusuuz.Ntfly-symbolic";
        let usual = || if desktop::own_icons().is_some() { ours } else { desktop::icon(ours, "notifications") };
        let offline = || {
            let ours = "io.github.zuusuuz.Ntfly-offline-symbolic";
            if desktop::own_icons().is_some() { ours } else { desktop::icon(ours, "network-disconnect") }
        };
        match &self.now {
            Overview { offline: true, .. } => offline(),
            Overview { paused: true, .. } => "notifications-disabled",
            _ => usual(),
        }
        .into()
    }

    fn icon_theme_path(&self) -> String {
        desktop::own_icons().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        Vec::new()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip { title: "Ntfly".into(), description: self.now.summary(), ..Default::default() }
    }

    fn activate(&mut self, _x: i32, _y: i32, token: Option<String>) {
        let _ = self.commands.send(Command::Open { token });
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let label = |text: String| StandardItem { label: text, enabled: false, ..Default::default() }.into();
        let mut items: Vec<MenuItem<Self>> = vec![label(self.now.summary())];
        items.extend(self.now.problems.iter().cloned().map(label));
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Open Ntfly".into(),
                activate: Box::new(|tray: &mut Self, token| {
                    let _ = tray.commands.send(Command::Open { token });
                }),
                ..Default::default()
            }
            .into(),
        );
        for line in self.now.topics.iter().filter(|t| t.unread > 0) {
            let (server, topic) = (line.server.clone(), line.topic.clone());
            items.push(
                StandardItem {
                    // An underscore marks a shortcut key in menus, so it is doubled.
                    label: format!("Mark {} as read ({})", line.label.replace('_', "__"), line.unread),
                    activate: Box::new(move |tray: &mut Self, _| {
                        let _ = tray.commands.send(Command::MarkRead { server: server.clone(), topic: topic.clone() });
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(
            StandardItem {
                label: if self.now.paused { "Resume popups" } else { "Pause popups for 1 hour" }.into(),
                activate: Box::new(|tray: &mut Self, _| {
                    let _ = tray.commands.send(Command::TogglePause);
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|tray: &mut Self, _| {
                    let _ = tray.commands.send(Command::Quit);
                }),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}
