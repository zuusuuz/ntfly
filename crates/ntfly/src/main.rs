//! Ntfly's window. It shows what the background service knows, and exits when closed.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod backend;
#[cfg_attr(windows, path = "browser_windows.rs")]
mod browser;
mod cli;
mod kde;
mod pin;
mod prefs;
#[cfg_attr(windows, path = "service_windows.rs")]
mod service;
mod talk;

use std::{env, process::ExitCode};

use cli::Command;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use ntfly_core::api::{APP_ID, OPEN_VARIABLE};

fn main() -> ExitCode {
    #[cfg(windows)]
    {
        ntfly_core::folders::ignore_planted_libraries();
        prepare();
    }
    // Programs that are started from here have no use for it.
    let place = env::var(OPEN_VARIABLE).ok();
    // SAFETY: there is no other thread yet.
    unsafe { env::remove_var(OPEN_VARIABLE) };
    let fail = |e: anyhow::Error| {
        eprintln!("ntfly: {e:#}");
        ExitCode::FAILURE
    };
    let [server, topic, file, search] = match cli::read(env::args_os().skip(1)) {
        Err(e) => return fail(e),
        Ok(Command::Help) => {
            println!("{}", cli::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Command::Version) => {
            println!("ntfly {}", ntfly_core::VERSION);
            return ExitCode::SUCCESS;
        }
        Ok(Command::Send { to, publish }) => {
            return cli::send(&to, *publish).map_or_else(fail, |done| {
                println!("{done}");
                ExitCode::SUCCESS
            });
        }
        // The window may be open already, in another folder.
        Ok(Command::Choose(file)) => match std::path::absolute(file) {
            Ok(file) => [String::new(), String::new(), file.to_string_lossy().into_owned(), String::new()],
            Err(e) => return fail(e.into()),
        },
        Ok(Command::Open { server, topic, search }) if server.is_empty() => {
            let [server, topic, search] =
                place.and_then(|place| serde_json::from_str(&place).ok()).unwrap_or([server, topic, search]);
            [server, topic, String::new(), search]
        }
        Ok(Command::Open { server, topic, search }) => [server, topic, String::new(), search],
    };
    backend::prepare_log();
    match service::first_window(&server, &topic, &file, &search) {
        Ok(true) => {}
        Ok(false) => return ExitCode::SUCCESS,
        Err(e) => return fail(e),
    }

    backend::qobject::use_little_memory();
    let mut app = QGuiApplication::new();
    QGuiApplication::set_desktop_file_name(&QString::from(APP_ID));
    backend::qobject::use_native_text();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        // Qt looks here by itself only since 6.5.
        engine.as_mut().add_import_path(&QString::from("qrc:/qt/qml"));
        backend::qobject::let_gifs_loop(engine.as_mut());
        engine.as_mut().load(&QUrl::from("qrc:/qt/qml/io/github/zuusuuz/ntfly/qml/Main.qml"));
        backend::qobject::listen_to_keys(engine.as_mut());
    }
    if !service::is_started() {
        // Qt has already printed the details.
        eprintln!("ntfly: the window could not be loaded; a Qt Quick module may be missing");
        return ExitCode::FAILURE;
    }
    let code = app.as_mut().map_or(1, |app| app.exec());
    service::finish();
    ExitCode::from(code.clamp(0, 255) as u8)
}

/// Lets answers be seen in the terminal that a command was typed into, and makes the taskbar treat the
/// window, its shortcut and the popups as one app.
#[cfg(windows)]
fn prepare() {
    use windows::{
        Win32::{
            System::Console::{ATTACH_PARENT_PROCESS, AttachConsole},
            UI::Shell::SetCurrentProcessExplicitAppUserModelID,
        },
        core::HSTRING,
    };
    // SAFETY: the text lives until the call returns. Without a terminal, the first one fails.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID));
    }
}
