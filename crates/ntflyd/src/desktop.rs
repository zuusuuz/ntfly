//! What Ntfly leaves with the desktop: its icon and the entry that starts it at login.

use std::{
    collections::HashMap,
    env, fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::PathBuf,
    process::Stdio,
};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use ntfly_core::{api::APP_ID, portal, programs};
use tokio::{
    process::Command,
    signal::unix::{SignalKind, signal},
};
use zbus::{Connection, Variant};

/// What has to come before everything else.
pub fn prepare() {
    #[cfg(target_env = "gnu")]
    // SAFETY: there is no other thread yet. Threads that help out for a moment then share one heap
    // instead of leaving an own one behind each.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 1);
    }
}

/// Hands memory back that is not in use while nothing happens.
pub fn give_back() {
    #[cfg(target_env = "gnu")]
    // SAFETY: it only looks at memory that was freed.
    unsafe {
        libc::malloc_trim(0);
    }
}

pub fn config_path() -> Result<PathBuf> {
    Ok(base_dir("XDG_CONFIG_HOME", ".config")?.join("ntfly/config.toml"))
}

/// The folder for the history, readable only by its owner.
pub fn data_dir() -> Result<PathBuf> {
    let dir = base_dir("XDG_DATA_HOME", ".local/share")?.join("ntfly");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .and_then(|()| fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)))
        .with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

fn base_dir(variable: &str, fallback: &str) -> Result<PathBuf> {
    if let Some(dir) = env::var_os(variable).map(PathBuf::from).filter(|d| d.is_absolute()) {
        return Ok(dir);
    }
    Ok(PathBuf::from(env::var_os("HOME").context("HOME is not set")?).join(fallback))
}

/// The icons that come inside our AppImage.
pub fn own_icons() -> Option<PathBuf> {
    programs::image().map(|image| image.join("usr/share/icons"))
}

/// The name of an icon of ours if it is installed, or one that every desktop has.
pub fn icon(ours: &'static str, otherwise: &'static str) -> &'static str {
    let folder = if ours.ends_with("-symbolic") { "symbolic" } else { "scalable" };
    let place = format!("icons/hicolor/{folder}/apps/{ours}.svg");
    let shared = env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let own = base_dir("XDG_DATA_HOME", ".local/share").ok();
    let is_there = own.into_iter().chain(shared.split(':').map(PathBuf::from)).any(|dir| dir.join(&place).exists());
    if is_there { ours } else { otherwise }
}

/// Opens a link that is known to be safe.
pub async fn open_link(url: &str, token: Option<&str>) -> Result<()> {
    let mut command = Command::new("xdg-open");
    command.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(token) = token {
        command.env("XDG_ACTIVATION_TOKEN", token);
    }
    let status = command.status().await.context("cannot start xdg-open")?;
    if !status.success() {
        bail!("no program could open the link");
    }
    Ok(())
}

/// Waits until the user or the system wants this program to end.
pub async fn told_to_end() {
    let interrupted = async { tokio::signal::ctrl_c().await.ok() };
    match signal(SignalKind::terminate()) {
        Ok(mut terminate) => tokio::select! { _ = interrupted => {} _ = terminate.recv() => {} },
        Err(_) => drop(interrupted.await),
    }
}

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait LoginManager {
    #[zbus(signal)]
    fn prepare_for_sleep(&self, starting: bool) -> zbus::Result<()>;
}

/// Calls `woken` whenever the computer has woken up.
pub async fn watch_sleep(woken: impl Fn()) {
    let _: zbus::Result<()> = async {
        let bus = Connection::system().await?;
        let mut signals = LoginManagerProxy::new(&bus).await?.receive_prepare_for_sleep().await?;
        while let Some(signal) = signals.next().await {
            if !signal.args()?.starting {
                woken();
            }
        }
        Ok(())
    }
    .await;
}

pub fn in_flatpak() -> bool {
    PathBuf::from("/.flatpak-info").exists()
}

fn entry() -> Result<PathBuf> {
    // The real entry is out of sight in a Flatpak, so a note of ours says that there is one.
    Ok(if in_flatpak() {
        base_dir("XDG_DATA_HOME", ".local/share")?.join("ntfly/starts-at-login")
    } else {
        base_dir("XDG_CONFIG_HOME", ".config")?.join(format!("autostart/{APP_ID}.desktop"))
    })
}

pub fn starts_at_login() -> bool {
    entry().is_ok_and(|path| path.exists())
}

pub async fn set_start_at_login(bus: &Connection, on: bool) -> Result<()> {
    let entry = entry()?;
    let text = if in_flatpak() {
        ask_portal(bus, on).await?;
        String::new()
    } else {
        let program = programs::command("ntflyd");
        let program: Option<Vec<_>> = program.iter().map(|part| part.to_str().map(quote)).collect();
        let program = program.context("the program is in a folder with an unusual name")?.join(" ");
        format!(
            "[Desktop Entry]\nType=Application\nName=Ntfly\nComment=Shows notifications from ntfy\n\
             Exec={}\nIcon={APP_ID}\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n",
            program
        )
    };
    if on {
        fs::create_dir_all(entry.parent().context("no folder for the entry")?)?;
        fs::write(&entry, text).with_context(|| format!("cannot write {}", entry.display()))?;
    } else if entry.exists() {
        fs::remove_file(&entry).with_context(|| format!("cannot remove {}", entry.display()))?;
    }
    Ok(())
}

const SEND: &str = "Send with Ntfly";

/// The file managers whose menus can be extended by a file of ours: the program, the file, and its text.
/// Each of them gets the way to our window, first as desktop entries want it and then as a shell does.
type Extension = (&'static str, PathBuf, fn(&str, &str) -> String);

fn file_menus() -> Result<Vec<Extension>> {
    let data = base_dir("XDG_DATA_HOME", ".local/share")?;
    let config = base_dir("XDG_CONFIG_HOME", ".config")?;
    let script: fn(&str, &str) -> String =
        |_, shell| format!("#!/bin/sh\n# Added by Ntfly's settings.\n[ -f \"$1\" ] && exec {shell} --send \"$1\"\n");
    Ok(vec![
        ("dolphin", data.join(format!("kio/servicemenus/{APP_ID}.desktop")), |entry, _| {
            format!(
                "[Desktop Entry]\nType=Service\nX-KDE-ServiceTypes=KonqPopupMenu/Plugin\n\
                 MimeType=application/octet-stream;\nX-KDE-RequiredNumberOfUrls=1\nX-KDE-Protocol=file\n\
                 X-KDE-Priority=TopLevel\nActions=send\n\n\
                 [Desktop Action send]\nName={SEND}\nIcon={APP_ID}\nExec={entry} --send %f\n"
            )
        }),
        ("thunar", data.join(format!("Thunar/sendto/{APP_ID}.desktop")), |entry, _| {
            format!("[Desktop Entry]\nType=Application\nName=Ntfly\nIcon={APP_ID}\nExec={entry} --send %f\n")
        }),
        ("nautilus", data.join(format!("nautilus/scripts/{SEND}")), script),
        ("caja", config.join(format!("caja/scripts/{SEND}")), script),
        ("nemo", data.join(format!("nemo/actions/{APP_ID}.nemo_action")), |entry, _| {
            format!(
                "[Nemo Action]\nName={SEND}\nIcon-Name={APP_ID}\nExec={entry} --send %F\n\
                 Selection=s\nExtensions=nodirs;\nQuote=double\n"
            )
        }),
    ])
}

/// Whether the menus of file managers offer to send a file.
pub fn sends_from_files() -> bool {
    file_menus().is_ok_and(|menus| menus.iter().any(|(_, file, _)| file.exists()))
}

/// Adds that to the file managers that are installed, or removes it from all.
pub fn set_send_from_files(on: bool) -> Result<()> {
    if on && in_flatpak() {
        bail!("inside a Flatpak, Ntfly cannot reach the file manager");
    }
    if !on {
        for (_, file, _) in file_menus()?.iter().filter(|(_, file, _)| file.exists()) {
            fs::remove_file(file).with_context(|| format!("cannot remove {}", file.display()))?;
        }
        return Ok(());
    }
    let window = PathBuf::from(programs::command("ntfly").remove(0));
    let window = window.to_str().context("the program is in a folder with an unusual name")?;
    let (entry, shell) = (quote(window), format!("'{}'", window.replace('\'', r"'\''")));
    let paths = env::var_os("PATH").unwrap_or_default();
    let is_installed = |program: &str| env::split_paths(&paths).any(|dir| dir.join(program).is_file());
    let mut found = false;
    for (_, file, text) in file_menus()?.iter().filter(|(program, ..)| is_installed(program)) {
        fs::create_dir_all(file.parent().context("no folder for the menu")?)?;
        fs::write(file, text(&entry, &shell))
            // KDE runs entries of the user only if they are marked as programs, and scripts need it anyway.
            .and_then(|()| fs::set_permissions(file, fs::Permissions::from_mode(0o755)))
            .with_context(|| format!("cannot write {}", file.display()))?;
        found = true;
    }
    if !found {
        bail!("this works with Dolphin, Files (Nautilus), Thunar, Nemo and Caja, and none of them is installed");
    }
    Ok(())
}

/// As the rules for desktop entries want it, so that any folder name works.
fn quote(program: &str) -> String {
    let mut quoted = String::from('"');
    for c in program.chars() {
        match c {
            // Escaped once for the quotes and once more for the file.
            '"' | '`' | '$' => quoted.extend(["\\\\", c.encode_utf8(&mut [0; 4])]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted + "\""
}

/// Inside a Flatpak, only the desktop can start us at login, and it may ask the user first.
async fn ask_portal(bus: &Connection, on: bool) -> Result<()> {
    let request = portal::Request::new(bus).await?;
    let options: HashMap<&str, Variant<'_>> = HashMap::from([
        ("handle_token", request.token.as_str().into()),
        ("reason", "Show notifications while the window is closed".into()),
        ("autostart", on.into()),
        ("commandline", vec!["ntflyd"].into()),
    ]);
    let place = Some("org.freedesktop.portal.Background");
    bus.call_method(Some(portal::NAME), portal::PATH, place, "RequestBackground", &("", options)).await?;
    let results = request.answer().await?.unwrap_or_default();
    let granted = results.get("autostart").and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
    if on && !granted {
        bail!("the desktop did not allow it");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn quotes_for_desktop_entries() {
        assert_eq!(super::quote("/usr/bin/ntflyd"), r#""/usr/bin/ntflyd""#);
        assert_eq!(super::quote(r#"/a b/$x"100%"#), r#""/a b/\\$x\\"100%%""#);
    }
}
