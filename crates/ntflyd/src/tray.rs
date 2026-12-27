//! The tray icon and its menu.

use ksni::{Icon, MenuItem, ToolTip, menu::StandardItem};
use tokio::sync::mpsc::UnboundedSender;

use crate::desktop;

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

pub struct Tray {
    pub commands: UnboundedSender<Command>,
    pub topics: Vec<TopicLine>,
    /// One line per server that is not connected.
    pub problems: Vec<String>,
    pub paused: bool,
}

impl Tray {
    fn unread(&self) -> u32 {
        self.topics.iter().map(|t| t.unread).sum()
    }

    fn summary(&self) -> String {
        match (self.unread(), self.paused) {
            (_, true) => "Popups paused".into(),
            (0, _) => "No new messages".into(),
            (1, _) => "1 new message".into(),
            (n, _) => format!("{n} new messages"),
        }
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        ntfly_core::api::APP_ID.into()
    }

    fn title(&self) -> String {
        "Ntfly".into()
    }

    fn icon_name(&self) -> String {
        // The paused one is the desktop's own, which people know.
        let usual = || desktop::icon("io.github.zuusuuz.Ntfly-symbolic", "notifications");
        if self.paused { "notifications-disabled" } else { usual() }.into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        Vec::new()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip { title: "Ntfly".into(), description: self.summary(), ..Default::default() }
    }

    fn activate(&mut self, _x: i32, _y: i32, token: Option<String>) {
        let _ = self.commands.send(Command::Open { token });
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let label = |text: String| StandardItem { label: text, enabled: false, ..Default::default() }.into();
        let mut items: Vec<MenuItem<Self>> = vec![label(self.summary())];
        items.extend(self.problems.iter().cloned().map(label));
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
        for line in self.topics.iter().filter(|t| t.unread > 0) {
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
                label: if self.paused { "Resume popups" } else { "Pause popups for 1 hour" }.into(),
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
