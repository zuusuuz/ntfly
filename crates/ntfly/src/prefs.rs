//! The window's own settings, such as its theme. The QML side decides what is in them.

use std::{
    env, fs, io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

/// Where programs keep their settings.
#[cfg(unix)]
pub fn config_dir() -> Option<PathBuf> {
    let set = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|dir| dir.is_absolute());
    set.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))
}

#[cfg(windows)]
pub fn config_dir() -> Option<PathBuf> {
    env::var_os("APPDATA").map(PathBuf::from).filter(|dir| dir.is_absolute())
}

#[cfg(windows)]
pub fn data_dir() -> Option<PathBuf> {
    ntfly_core::folders::data().ok()
}

#[cfg(unix)]
pub fn data_dir() -> Option<PathBuf> {
    let set = env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|dir| dir.is_absolute());
    let data = set.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")))?;
    Some(data.join("ntfly"))
}

/// A file that does not exist yet, in the folder where the service looks for topic icons.
pub fn new_icon() -> Option<PathBuf> {
    let folder = data_dir()?.join("icons");
    fs::create_dir_all(&folder).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    Some(folder.join(format!("{}.png", now.as_micros())))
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
