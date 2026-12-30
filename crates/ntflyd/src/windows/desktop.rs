//! What Ntfly leaves with Windows, and what it asks Windows to do.

use std::{env, fs, path::PathBuf, process::Stdio};

use anyhow::{Context, Result, bail};
use tokio::process::Command;
use windows::{
    Win32::{
        Media::{
            Audio::{PlaySoundW, SND_ALIAS, SND_NODEFAULT, SND_SYNC},
            Multimedia::mciSendStringW,
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{HSTRING, w},
};

use crate::{bus::Bus, registry, ui};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Windows notes which of those the user has turned off in the settings or the task manager.
const ALLOWED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "Ntfly";
/// The entry in the menu that Explorer shows for any file.
const SEND: &str = r"Software\Classes\*\shell\Ntfly.Send";

pub fn config_path() -> Result<PathBuf> {
    Ok(folder("APPDATA")?.join(r"ntfly\config.toml"))
}

/// The folder for the history. Windows lets only its user into it.
pub fn data_dir() -> Result<PathBuf> {
    let dir = folder("LOCALAPPDATA")?.join("ntfly");
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

fn folder(variable: &str) -> Result<PathBuf> {
    let dir = env::var_os(variable).map(PathBuf::from).filter(|dir| dir.is_absolute());
    dir.with_context(|| format!("{variable} is not set"))
}

/// A program next to this one, in quotes as a command line needs it. Names of files cannot hold quotes.
fn beside(name: &str) -> Result<String> {
    let program = env::current_exe()?.with_file_name(name);
    Ok(format!("\"{}\"", program.to_str().context("the program is in a folder with an unusual name")?))
}

pub fn starts_at_login() -> bool {
    // Odd numbers stand for "turned off".
    registry::has(RUN, NAME) && registry::first_byte(ALLOWED, NAME).is_none_or(|state| state % 2 == 0)
}

pub async fn set_start_at_login(_: &Bus, on: bool) -> Result<()> {
    if !on {
        return registry::remove(RUN, NAME);
    }
    registry::remove(ALLOWED, NAME)?;
    registry::set(RUN, NAME, &beside("ntflyd.exe")?)
}

/// Whether Explorer's menu offers to send a file.
pub fn sends_from_files() -> bool {
    registry::has(SEND, "")
}

pub fn set_send_from_files(on: bool) -> Result<()> {
    if !on {
        return registry::remove_key(SEND);
    }
    let window = beside("ntfly.exe")?;
    registry::set(SEND, "", "Send with Ntfly")?;
    registry::set(SEND, "Icon", &window)?;
    registry::set(&format!(r"{SEND}\command"), "", &format!("{window} --send \"%1\""))
}

/// Opens a link that is known to be safe.
pub async fn open_link(url: &str, _token: Option<&str>) -> Result<()> {
    if !help(&["open", url]).await? {
        bail!("no program could open the link");
    }
    Ok(())
}

/// Runs this program once more for a moment. Opening links and playing sounds loads large parts of
/// Windows, which would stay in our memory for good.
pub async fn help(arguments: &[&str]) -> Result<bool> {
    let mut command = Command::new(env::current_exe()?);
    command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Ok(command.status().await?.success())
}

/// What the program does when it was started by [`help`].
pub fn open_here(url: &str) -> Result<()> {
    if !ntfly_core::message::is_safe_link(url) {
        bail!("this kind of link is not allowed");
    }
    // SAFETY: the texts live until the call returns.
    let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    // Any number above 32 means that it worked, for historical reasons.
    if result.0 as isize <= 32 {
        bail!("no program could open the link");
    }
    Ok(())
}

/// The same for a sound file, or the usual sound for messages.
pub fn play_here(file: Option<&str>) -> Result<()> {
    // SAFETY: the texts live until the calls return, which is when the sound has ended.
    let worked = unsafe {
        match file {
            None => PlaySoundW(w!("Notification.Default"), None, SND_ALIAS | SND_SYNC | SND_NODEFAULT).as_bool(),
            Some(file) if file.contains('"') => false,
            Some(file) => {
                let mci = |command: String| mciSendStringW(&HSTRING::from(command), None, None) == 0;
                // The kind is told from the ending. For most kinds, it is this one.
                (mci(format!("open \"{file}\" alias sound"))
                    || mci(format!("open \"{file}\" type mpegvideo alias sound")))
                    && mci("play sound wait".into())
            }
        }
    };
    if !worked {
        bail!("Windows cannot play it");
    }
    Ok(())
}

/// Waits until the user or the system wants this program to end.
pub async fn told_to_end() {
    tokio::select! {
        Ok(()) = tokio::signal::ctrl_c() => {}
        () = ui::END.notified() => {}
    }
}

/// Calls `woken` whenever the computer has woken up.
pub async fn watch_sleep(woken: impl Fn()) {
    loop {
        ui::WOKEN.notified().await;
        woken();
    }
}

/// What has to come before everything else: letting the results of commands be seen in the terminal that
/// they were typed into. Programs that are made to run without a window have no connection to it at first.
pub fn prepare() {
    if env::args_os().len() < 2 {
        return;
    }
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: it takes a number. Without a terminal it fails, and then nobody is watching.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// Hands memory back that is not in use while nothing happens.
pub fn give_back() {
    use windows::Win32::System::{
        Memory::{GetProcessHeap, HEAP_FLAGS, HeapCompact},
        ProcessStatus::K32EmptyWorkingSet,
        Threading::GetCurrentProcess,
    };
    // SAFETY: both only move memory around. What is needed again comes back by itself.
    unsafe {
        if let Ok(heap) = GetProcessHeap() {
            HeapCompact(heap, HEAP_FLAGS::default());
        }
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}
