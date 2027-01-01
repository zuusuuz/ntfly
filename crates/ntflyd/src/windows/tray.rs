//! The tray icon and its menu.

use std::{mem, sync::LazyLock};

use anyhow::Result;
use tokio::sync::mpsc::UnboundedSender;
use windows::{
    Win32::{
        Foundation::{HWND, POINT},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, w},
};

use crate::{
    bus::Bus,
    ui::{self, RETRY, TRAY, Ui},
};

/// The icon was chosen with the keyboard. Windows defines it as a flag on top of the other.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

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

/// The way to the icon, which is on the window's thread.
pub struct Tray;

impl Tray {
    pub async fn start(_: &Bus, commands: UnboundedSender<Command>) -> Result<Self> {
        ui::run(move |ui| {
            ui.tray = Some(TrayIcon { commands, now: Overview::default(), icon: HICON::default(), shown: None });
            TrayIcon::add(ui);
        })
        .await?;
        Ok(Self)
    }

    pub async fn update(&self, now: Overview) {
        let _ = ui::run(move |ui| {
            if let Some(tray) = &mut ui.tray {
                tray.now = now;
                tray.show(ui.window, NIM_MODIFY);
            }
        })
        .await;
    }

    pub async fn shutdown(&self) {
        // Without this, the icon stays until the mouse moves over it.
        let _ = ui::run(|ui| ui.tray.take().map(|tray| tray.remove(ui.window))).await;
    }
}

const USUAL: &[u8] = include_bytes!("../../../../data/windows/ntfly.ico");
const OFFLINE: &[u8] = include_bytes!("../../../../data/windows/ntfly-offline.ico");
const PAUSED: &[u8] = include_bytes!("../../../../data/windows/ntfly-paused.ico");

pub struct TrayIcon {
    commands: UnboundedSender<Command>,
    now: Overview,
    icon: HICON,
    /// What the taskbar shows now: whether it is the icon for no connection or the paused one, and the text.
    shown: Option<(bool, bool, String)>,
}

impl TrayIcon {
    /// The message that every window gets when there is a new taskbar.
    pub fn taskbar_message() -> u32 {
        // SAFETY: the name is a constant.
        static MESSAGE: LazyLock<u32> = LazyLock::new(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
        *MESSAGE
    }

    /// Puts the icon into the taskbar, and tries again later if that does not work yet.
    pub fn add(ui: &mut Ui) {
        let Some(tray) = &mut ui.tray else { return };
        tray.shown = None;
        // SAFETY: the window belongs to this thread.
        unsafe {
            if tray.show(ui.window, NIM_ADD) {
                let _ = KillTimer(Some(ui.window), RETRY);
            } else {
                SetTimer(Some(ui.window), RETRY, 5000, None);
            }
        }
    }

    fn data(window: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: window, uID: 1, ..Default::default() }
    }

    fn show(&mut self, window: HWND, how: NOTIFY_ICON_MESSAGE) -> bool {
        let now = (self.now.offline, self.now.paused, format!("Ntfly: {}", self.now.summary()));
        if self.shown.as_ref() == Some(&now) {
            return true;
        }
        let mut data = Self::data(window);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = TRAY;
        // The last one stays 0, which ends the text.
        let space = data.szTip.len() - 1;
        for (to, from) in data.szTip[..space].iter_mut().zip(now.2.encode_utf16()) {
            *to = from;
        }
        let icon = load(if now.0 {
            OFFLINE
        } else if now.1 {
            PAUSED
        } else {
            USUAL
        })
        .unwrap_or_default();
        data.hIcon = icon;
        // SAFETY: the data is complete. The icon that was replaced is not in use anymore.
        unsafe {
            let done = Shell_NotifyIconW(how, &data).as_bool();
            if how == NIM_ADD && done {
                data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            }
            let _ = DestroyIcon(mem::replace(&mut self.icon, icon));
            if done {
                self.shown = Some(now);
            }
            done
        }
    }

    fn remove(self, window: HWND) {
        // SAFETY: the icon is not used after this.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &Self::data(window));
            let _ = DestroyIcon(self.icon);
        }
    }

    /// Reacts to the mouse or the keyboard.
    pub fn pressed(window: HWND, event: u32) {
        match event {
            NIN_SELECT | NIN_KEYSELECT => {
                ui::with(|ui| ui.tray.as_ref().map(|tray| tray.commands.send(Command::Open { token: None })));
            }
            WM_CONTEXTMENU => {
                // The state must be free while the menu is open, because messages still arrive then.
                let Some((lines, commands)) =
                    ui::with(|ui| ui.tray.as_ref().map(|t| (t.menu(), t.commands.clone()))).flatten()
                else {
                    return;
                };
                if let Some(command) = choose(window, lines) {
                    let _ = commands.send(command);
                }
            }
            _ => {}
        }
    }

    /// The texts of the menu, and what they do. Those that do nothing are grey, and an empty one is a line.
    fn menu(&self) -> Vec<(String, Option<Command>)> {
        let now = &self.now;
        let mut lines = vec![(now.summary(), None)];
        lines.extend(now.problems.iter().map(|problem| (problem.clone(), None)));
        lines.push((String::new(), None));
        lines.push(("Open Ntfly".into(), Some(Command::Open { token: None })));
        lines.extend(now.topics.iter().filter(|t| t.unread > 0).map(|t| {
            let command = Command::MarkRead { server: t.server.clone(), topic: t.topic.clone() };
            // The mark for a shortcut key in menus is doubled to show it.
            (format!("Mark {} as read ({})", t.label.replace('&', "&&"), t.unread), Some(command))
        }));
        let pause = if now.paused { "Resume popups" } else { "Pause popups for 1 hour" };
        lines.push((pause.into(), Some(Command::TogglePause)));
        lines.push(("Quit".into(), Some(Command::Quit)));
        lines
    }
}

/// Shows a menu at the mouse and waits for the user's choice.
fn choose(window: HWND, mut lines: Vec<(String, Option<Command>)>) -> Option<Command> {
    // SAFETY: the menu is ours, and removed at the end.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (i, (text, command)) in lines.iter().enumerate() {
            let kind = match command {
                _ if text.is_empty() => MF_SEPARATOR,
                None => MF_STRING | MF_GRAYED,
                Some(_) => MF_STRING,
            };
            let _ = AppendMenuW(menu, kind, i + 1, &HSTRING::from(text));
        }
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Or else the menu stays open when the user clicks elsewhere.
        let _ = SetForegroundWindow(window);
        let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, how, at.x, at.y, None, window, None).0 as usize;
        let _ = DestroyMenu(menu);
        lines.get_mut(chosen.checked_sub(1)?)?.1.take()
    }
}

/// Takes the picture that fits the taskbar best out of an icon file.
fn load(file: &[u8]) -> Option<HICON> {
    // SAFETY: only asks for a number.
    let wanted = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let number = |at: usize, length: usize| {
        file.get(at..at + length).map(|bytes| bytes.iter().rev().fold(0, |sum, &byte| sum << 8 | usize::from(byte)))
    };
    // Each of them has 16 bytes after the first 6: the width first, and the length and the place last.
    let pictures = (0..number(4, 2)?).map(|i| 6 + 16 * i);
    let best = pictures.min_by_key(|&at| {
        let width = i32::from(file[at]);
        // Shrinking looks better than stretching.
        if width >= wanted { width - wanted } else { 1000 + wanted - width }
    })?;
    let (length, place) = (number(best + 8, 4)?, number(best + 12, 4)?);
    let picture = file.get(place..place + length)?;
    // SAFETY: the picture is one of our own files.
    unsafe { CreateIconFromResourceEx(picture, true, 0x0003_0000, wanted, wanted, LR_DEFAULTCOLOR) }.ok()
}
