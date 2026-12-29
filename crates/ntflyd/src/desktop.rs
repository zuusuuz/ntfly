//! What Ntfly leaves with the desktop: its icon and the entry that starts it at login.

use std::{collections::HashMap, env, fs, path::PathBuf};

use anyhow::{Context, Result, bail};
use ntfly_core::{api::APP_ID, portal};
use zbus::{Connection, Variant};

use crate::base_dir;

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
        let program = env::current_exe()?;
        let program = program.to_str().context("the program is in a folder with an unusual name")?;
        format!(
            "[Desktop Entry]\nType=Application\nName=Ntfly\nComment=Shows notifications from ntfy\n\
             Exec={}\nIcon={APP_ID}\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n",
            quote(program)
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
