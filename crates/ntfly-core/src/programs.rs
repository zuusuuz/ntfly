//! How the window and the background service start each other, wherever they are.

use std::{env, ffi::OsString, fs, path::PathBuf};

/// The command that starts `ntfly` or `ntflyd`.
pub fn command(program: &str) -> Vec<OsString> {
    // The files of an AppImage are only there while the program that it started runs, and in another folder
    // each time. So each program is started through the AppImage. Its AppRun knows the name of the service.
    if let (Some(_), Some(file)) = (image(), env::var_os("APPIMAGE")) {
        return if program == "ntfly" { vec![file] } else { vec![file, program.into()] };
    }
    // Next to this program when run from a build folder or a package's private folder.
    let beside = env::current_exe().ok().map(|own| own.with_file_name(program)).filter(|path| path.exists());
    vec![beside.map_or_else(|| program.into(), Into::into)]
}

/// The folder with the files of the AppImage that this program is part of, if it is.
pub fn image() -> Option<PathBuf> {
    env::var_os("APPIMAGE")?;
    let folder = fs::canonicalize(env::var_os("APPDIR")?).ok()?;
    // Another AppImage, such as a terminal, may have started an installed Ntfly.
    env::current_exe().ok()?.starts_with(&folder).then_some(folder)
}
