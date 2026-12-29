//! Ntfly's window. It shows what the background service knows, and exits when closed.

mod backend;
mod kde;
mod prefs;
mod service;

use std::{env, process::ExitCode};

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use ntfly_core::api::APP_ID;

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let first = arguments.next().unwrap_or_default();
    let text = |argument: Option<std::ffi::OsString>| argument.unwrap_or_default().to_string_lossy().into_owned();
    let (server, topic, file) = if first == "--send" {
        // From a file manager. The window may be open already, in another folder.
        let file = arguments.next().and_then(|file| std::path::absolute(file).ok());
        (String::new(), String::new(), text(file.map(Into::into)))
    } else {
        (text(Some(first)), text(arguments.next()), String::new())
    };
    match service::first_window(&server, &topic, &file) {
        Ok(true) => {}
        Ok(false) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ntfly: {e:#}");
            return ExitCode::FAILURE;
        }
    }

    let mut app = QGuiApplication::new();
    QGuiApplication::set_desktop_file_name(&QString::from(APP_ID));
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        // Qt looks here by itself only since 6.5.
        engine.as_mut().add_import_path(&QString::from("qrc:/qt/qml"));
        engine.load(&QUrl::from("qrc:/qt/qml/io/github/zuusuuz/ntfly/qml/Main.qml"));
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
