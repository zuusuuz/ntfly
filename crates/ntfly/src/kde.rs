//! The colours that the user chose in KDE's settings.

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

use crate::prefs;

/// By their group and name, such as `Window/BackgroundNormal`. Empty on other desktops.
pub fn colors() -> BTreeMap<String, String> {
    // Inside a Flatpak, our own settings are elsewhere than those of the desktop.
    let desktop = if Path::new("/.flatpak-info").exists() {
        let set = env::var_os("HOST_XDG_CONFIG_HOME").map(PathBuf::from);
        set.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))
    } else {
        prefs::config_dir()
    };
    let file = desktop.map(|dir| dir.join("kdeglobals"));
    file.and_then(|file| fs::read_to_string(file).ok()).map(|text| read(&text)).unwrap_or_default()
}

fn read(text: &str) -> BTreeMap<String, String> {
    let mut colors = BTreeMap::new();
    let mut group = None;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[') {
            // `[Colors:Header][Inactive]` and other parts of a group are left out.
            let name = name.strip_suffix(']').filter(|name| !name.contains(']'));
            group = name.and_then(|name| name.strip_prefix("Colors:").or((name == "WM").then_some(name)));
        } else if let (Some(group), Some((name, value))) = (group, line.split_once('='))
            && let Ok([r, g, b]) =
                value.split(',').map(|n| n.trim().parse::<u8>()).collect::<Result<Vec<_>, _>>().as_deref()
        {
            colors.insert(format!("{group}/{}", name.trim()), format!("#{r:02x}{g:02x}{b:02x}"));
        }
    }
    colors
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_colors() {
        let text = "[Colors:Header]\nBackgroundNormal=47,52,63\n[Colors:Header][Inactive]\nBackgroundNormal=1,2,3\n\
                    [General]\nBackgroundNormal=4,5,6\n[WM]\nactiveBackground=7,8,9\nfont=a,b,c";
        let colors = super::read(text);
        assert_eq!(colors.len(), 2);
        assert_eq!((&*colors["Header/BackgroundNormal"], &*colors["WM/activeBackground"]), ("#2f343f", "#070809"));
    }
}
