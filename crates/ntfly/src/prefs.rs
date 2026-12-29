//! The window's own settings, such as its theme. The QML side decides what is in them.

use std::{env, fs, io, path::PathBuf};

pub fn config_dir() -> Option<PathBuf> {
    let set = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|dir| dir.is_absolute());
    set.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))
}

fn path() -> Option<PathBuf> {
    Some(config_dir()?.join("ntfly/window.json"))
}

/// Empty if there are none yet.
pub fn load() -> String {
    path().and_then(|path| fs::read_to_string(path).ok()).unwrap_or_default()
}

pub fn save(json: &str) -> io::Result<()> {
    let path = path().ok_or(io::ErrorKind::NotFound)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("json.new");
    fs::write(&new, json)?;
    fs::rename(new, path)
}
