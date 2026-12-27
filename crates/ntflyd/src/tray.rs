//! The tray icon and its menu.

use ksni::{Icon, MenuItem, ToolTip, menu::StandardItem};
use tokio::sync::mpsc::UnboundedSender;

pub enum Command {
    MarkRead { server: String, topic: String },
    TogglePause,
    Quit,
}

pub struct TopicLine {
    pub server: String,
    pub topic: String,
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
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        crate::APP_ID.into()
    }

    fn title(&self) -> String {
        "Ntfly".into()
    }

    fn icon_name(&self) -> String {
        if self.paused { "notifications-disabled" } else { "notifications" }.into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        Vec::new()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip { title: "Ntfly".into(), description: self.summary(), ..Default::default() }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let label = |text: String| StandardItem { label: text, enabled: false, ..Default::default() }.into();
        let mut items: Vec<MenuItem<Self>> = vec![label(self.summary())];
        items.extend(self.problems.iter().cloned().map(label));
        items.push(MenuItem::Separator);
        for line in self.topics.iter().filter(|t| t.unread > 0) {
            let (server, topic) = (line.server.clone(), line.topic.clone());
            items.push(
                StandardItem {
                    // An underscore marks a shortcut key in menus, so it is doubled.
                    label: format!("Mark {} as read ({})", line.topic.replace('_', "__"), line.unread),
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
