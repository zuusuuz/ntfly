//! Where things are kept on Windows, and where its libraries come from.

use std::{env, fs, path::PathBuf};

use anyhow::{Context, Result};

/// The folder for settings. It may not exist yet.
pub fn config() -> Result<PathBuf> {
    folder("APPDATA")
}

/// The folder for the history and files. Windows lets only its user into it.
pub fn data() -> Result<PathBuf> {
    let dir = folder("LOCALAPPDATA")?;
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

fn folder(variable: &str) -> Result<PathBuf> {
    let dir = env::var_os(variable).map(PathBuf::from).filter(|dir| dir.is_absolute());
    Ok(dir.with_context(|| format!("{variable} is not set"))?.join("ntfly"))
}

/// Keeps Windows from loading libraries out of the folder that the program was started in, which may hold anything.
pub fn ignore_planted_libraries() {
    // SAFETY: the text is a constant. Without success, all is as before.
    let _ = unsafe { windows::Win32::System::LibraryLoader::SetDllDirectoryW(windows::core::w!("")) };
}
