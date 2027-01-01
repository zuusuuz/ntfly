//! Files that only their user may read. What is in them would help others: whoever knows a topic's name, for
//! example, can often read its messages.

use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// Replaces a file so that there is always either the old one or the whole new one, also after a power failure.
/// Makes its folder if there is none.
pub fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    // Some keep their settings elsewhere, with a link in their place.
    let real = fs::canonicalize(path);
    let path = real.as_deref().unwrap_or(path);
    if let Some(folder) = path.parent() {
        make_folder(folder)?;
    }
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    // One that is there already would keep its own permissions.
    let _ = fs::remove_file(&new);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&new)?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(new, path)
}

/// Makes a folder that only its user may look into. One that is there stays as it is.
pub fn make_folder(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// Closes a file to others that an older version left open to them.
pub fn close(path: &Path) {
    #[cfg(unix)]
    if let Ok(about) = fs::metadata(path) {
        use std::os::unix::fs::PermissionsExt;
        let mode = about.permissions().mode();
        if mode & 0o077 != 0 {
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode & 0o700));
        }
    }
    // Windows lets only the user into the folders for settings.
    #[cfg(windows)]
    let _ = path;
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn keeps_others_out() {
        let folder = std::env::temp_dir().join(format!("ntfly-private-{}", std::process::id()));
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let file = folder.join("inner/config.toml");
        write(&file, b"one").unwrap();
        assert_eq!((mode(&file), mode(file.parent().unwrap())), (0o600, 0o700));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        close(&file);
        assert_eq!(mode(&file), 0o600);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        write(&file, b"two").unwrap();
        assert_eq!((mode(&file), fs::read(&file).unwrap()), (0o600, b"two".to_vec()));
        fs::remove_dir_all(folder).unwrap();
    }
}
