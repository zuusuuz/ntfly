//! Copies text without a window. The desktop's clipboard belongs to programs with one, so others must help.

use std::{env, process::Stdio};

use anyhow::{Result, bail};
use tokio::{io::AsyncWriteExt, process::Command};
use zbus::Connection;

pub async fn copy(bus: &Connection, text: &str) -> Result<()> {
    // Plasma has a clipboard manager that takes text from anyone.
    const KLIPPER: &str = "org.kde.klipper";
    let place = Some("org.kde.klipper.klipper");
    if bus.call_method(Some(KLIPPER), "/klipper", place, "setClipboardContents", &(text,)).await.is_ok() {
        return Ok(());
    }
    let tools: &[&[&str]] = if env::var_os("WAYLAND_DISPLAY").is_some() {
        &[&["wl-copy"]]
    } else {
        &[&["xclip", "-selection", "clipboard"], &["xsel", "--clipboard", "--input"]]
    };
    for tool in tools {
        if pipe(tool, text).await.is_ok_and(|worked| worked) {
            return Ok(());
        }
    }
    bail!("copying needs the program {}, which is not installed", tools[0][0]);
}

/// Through its input, because everybody can read the arguments of a program.
async fn pipe(tool: &[&str], text: &str) -> Result<bool> {
    let mut command = Command::new(tool[0]);
    command.args(&tool[1..]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut program = command.spawn()?;
    if let Some(mut input) = program.stdin.take() {
        input.write_all(text.as_bytes()).await?;
    }
    Ok(program.wait().await?.success())
}
