//! The object through which the QML window reaches Rust.

use std::pin::Pin;

use cxx_qt::Threading;
use cxx_qt_lib::QString;
use ntfly_core::{
    config::Config,
    emoji, log,
    message::{is_safe_link, shown_link},
};

use crate::{
    browser, kde, pin, prefs,
    service::{self, Ask, News},
};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("icon.h");
        fn make_icon(from: &QString, to: &QString) -> bool;
        fn copy_picture(file: &QString) -> bool;

        include!("cxx-qt-lib/qqmlapplicationengine.h");
        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;
        include!("gifs.h");
        fn let_gifs_loop(engine: Pin<&mut QQmlApplicationEngine>);

        include!("keys.h");
        fn listen_to_keys(engine: Pin<&mut QQmlApplicationEngine>);

        include!("idle.h");
        fn idle_seconds() -> i32;

        include!("window.h");
        fn use_native_text();
        fn use_little_memory();
        fn give_back_memory();
        fn random_name() -> QString;
        fn qt_version() -> QString;
        fn system_name() -> QString;
        fn log_qt_messages();

        include!("highlighter.h");
        unsafe fn highlight_markdown(document: *mut QObject, quiet: &QString, link: &QString, code: &QString);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// Whether the background service is there.
        #[qproperty(bool, connected, READ, NOTIFY)]
        /// Why the background service did not start.
        #[qproperty(QString, problem, READ, NOTIFY)]
        /// The desktop's light or dark setting: "dark", "light", or empty if it has none.
        #[qproperty(QString, mode, READ, NOTIFY)]
        type Backend = super::BackendRust;

        /// Starts to talk to the background service.
        #[qinvokable]
        fn start(self: Pin<&mut Self>);

        /// Sends a request to the service. `replied` brings the answer, with the same id.
        #[qinvokable]
        fn request(self: &Self, id: i32, json: &QString);

        /// Puts a server's password or token into the keyring. Also answered by `replied`.
        #[qinvokable]
        #[cxx_name = "storeLogin"]
        fn store_login(self: &Self, id: i32, server: &QString, secret: &QString);

        /// Reads the key for GIPHY, which is kept like a login.
        #[qinvokable]
        #[cxx_name = "loadGiphyKey"]
        fn load_giphy_key(self: &Self, id: i32);

        /// Makes the proof of a PIN, which is what the service compares. Also answered by `replied`.
        #[qinvokable]
        #[cxx_name = "provePin"]
        fn prove_pin(self: &Self, id: i32, pin: &QString, salt: &QString);

        /// The salt for a new PIN, or an empty text if there is none to be had.
        #[qinvokable]
        #[cxx_name = "newSalt"]
        fn new_salt(self: &Self) -> QString;

        /// For how long the user has not used the window, from the first call on.
        #[qinvokable]
        #[cxx_name = "idleSeconds"]
        fn idle_seconds(self: &Self) -> i32;

        /// Opens the desktop's own file dialog. Answered with the file's address, or an empty text.
        /// `endings` are of the files to offer, separated by spaces.
        #[qinvokable]
        #[cxx_name = "pickFile"]
        fn pick_file(self: &Self, id: i32, title: &QString, endings: &QString);

        /// Lets the user pick where to save a file. `name` is what to call it.
        #[qinvokable]
        #[cxx_name = "pickPlace"]
        fn pick_place(self: &Self, id: i32, title: &QString, name: &QString);

        /// Opens a file or folder in the program that the desktop has for it. Returns whether that worked.
        #[qinvokable]
        #[cxx_name = "openFile"]
        fn open_file(self: &Self, path: &QString) -> bool;

        /// Opens a file in the program for the first of these kinds that has one. Returns whether it could try.
        #[qinvokable]
        #[cxx_name = "openDocument"]
        fn open_document(self: &Self, path: &QString, address: &QString, kinds: &QString) -> bool;

        /// Shows a file in the browser, or the link where that does not work. Returns whether it could try.
        #[qinvokable]
        #[cxx_name = "showInBrowser"]
        fn show_in_browser(self: &Self, file: &QString, link: &QString) -> bool;

        /// Returns memory that is free, but still kept for later.
        #[qinvokable]
        #[cxx_name = "giveBackMemory"]
        fn give_back_memory(self: &Self);

        /// A name for a topic that nobody can guess.
        #[qinvokable]
        #[cxx_name = "randomName"]
        fn topic_name(self: &Self) -> QString;

        /// The icons of apps, one on each line: its name, a tab, and the name of the app.
        #[qinvokable]
        #[cxx_name = "appNames"]
        fn app_names(self: &Self) -> QString;

        /// The inside of an app's SVG file, or nothing if there is none of that name.
        #[qinvokable]
        #[cxx_name = "appIcon"]
        fn app_icon(self: &Self, name: &QString) -> QString;

        /// Puts a picture into the clipboard. Returns whether that worked.
        #[qinvokable]
        #[cxx_name = "copyPicture"]
        fn copy_picture(self: &Self, path: &QString) -> bool;

        /// The colours that KDE's settings hold, as JSON: { "Window/BackgroundNormal": "#rrggbb", ... }.
        #[qinvokable]
        #[cxx_name = "desktopColors"]
        fn desktop_colors(self: &Self) -> QString;

        /// Every tag that has an icon, as JSON: [[name, icon, group], ...].
        #[qinvokable]
        fn tags(self: &Self) -> QString;

        /// What the About page shows, as JSON: the window's `version`, `package` (how it was installed, if that is
        /// known), `qt`, `system` and `desktop`.
        #[qinvokable]
        fn about(self: &Self) -> QString;

        /// Turns the window's part of the log on or off, and learns new names to leave out.
        #[qinvokable]
        #[cxx_name = "followLog"]
        fn follow_log(self: &Self);

        /// The desktop's name: kde, gnome, windows or other.
        #[qinvokable]
        fn desktop(self: &Self) -> QString;

        /// Where to put the picture of a topic's icon, which must be a new file each time.
        #[qinvokable]
        #[cxx_name = "newIcon"]
        fn new_icon(self: &Self) -> QString;

        /// Makes a topic's icon out of any picture. Returns the new file, or an empty text.
        #[qinvokable]
        #[cxx_name = "makeIcon"]
        fn make_icon(self: &Self, picture: &QString) -> QString;

        /// Whether there is a file, and not a folder, that can be sent.
        #[qinvokable]
        #[cxx_name = "isFile"]
        fn is_file(self: &Self, path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "loadPrefs"]
        fn load_prefs(self: &Self) -> QString;

        #[qinvokable]
        #[cxx_name = "savePrefs"]
        fn save_prefs(self: &Self, json: &QString);

        #[qinvokable]
        #[cxx_name = "isSafeLink"]
        fn is_safe_link(self: &Self, url: &QString) -> bool;
        /// Where a link leads, for people to read.
        #[qinvokable]
        #[cxx_name = "shownLink"]
        fn shown_link(self: &Self, url: &QString) -> QString;

        /// Shows markdown while it is typed into a text area.
        #[qinvokable]
        unsafe fn highlight(self: &Self, document: *mut QObject, quiet: &QString, link: &QString, code: &QString);

        #[qsignal]
        fn replied(self: Pin<&mut Self>, id: i32, ok: bool, json: QString);

        /// Something that the window shows may have changed.
        #[qsignal]
        fn changed(self: Pin<&mut Self>);

        /// The window should come to the front, at a topic, with a file to send, or with something to search
        /// for, unless these are empty.
        #[qsignal]
        fn called(self: Pin<&mut Self>, server: QString, topic: QString, file: QString, search: QString);
    }

    extern "RustQt" {
        /// Ntfly was quit from the tray.
        #[qsignal]
        fn quitting(self: Pin<&mut Backend>);
    }

    impl cxx_qt::Threading for Backend {}
}

/// The icons of apps, from Simple Icons 16.42.0 (CC0). The logos are trademarks of their owners.
/// Each line has the name of the icon, the name of the app, and the inside of its SVG file, for a box of 24.
const APPS: &str = include_str!("../assets/apps.tsv");

#[derive(Default)]
pub struct BackendRust {
    connected: bool,
    problem: QString,
    mode: QString,
}

impl qobject::Backend {
    fn start(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        service::start(move |news| {
            // This fails only when the window is already gone.
            let _ = thread.queue(move |backend| backend.receive(news));
        });
    }

    fn receive(mut self: Pin<&mut Self>, news: News) {
        use cxx_qt::CxxQtType;
        match news {
            News::Connected(now, problem) => {
                match now {
                    true => log::note("reached the service"),
                    false => log::problem("cannot reach the service", &problem),
                }
                {
                    let mut rust = self.as_mut().rust_mut();
                    rust.connected = now;
                    rust.problem = QString::from(&problem);
                }
                self.as_mut().connected_changed();
                self.as_mut().problem_changed();
                self.changed();
            }
            News::Mode(mode) => {
                self.as_mut().rust_mut().mode = QString::from(mode);
                self.mode_changed();
            }
            News::Changed => self.changed(),
            News::Quit => self.quitting(),
            News::Reply(id, Ok(json)) => self.replied(id, true, QString::from(&json)),
            News::Reply(id, Err(problem)) => self.replied(id, false, QString::from(&problem)),
            News::Called { server, topic, file, search, token } => {
                if !token.is_empty() {
                    // Qt takes it from here when the window asks to come to the front.
                    // SAFETY: Qt reads it on this same thread, and no other thread uses the environment.
                    unsafe { std::env::set_var("XDG_ACTIVATION_TOKEN", token) };
                }
                let [server, topic, file, search] = [server, topic, file, search].map(|text| QString::from(&text));
                self.called(server, topic, file, search);
            }
        }
    }

    fn request(&self, id: i32, json: &QString) {
        service::ask(Ask::Request(id, json.to_string()));
    }

    fn store_login(&self, id: i32, server: &QString, secret: &QString) {
        service::ask(Ask::StoreLogin(id, server.to_string(), secret.to_string()));
    }

    fn load_giphy_key(&self, id: i32) {
        service::ask(Ask::LoadLogin(id, "https://giphy.com".into()));
    }

    fn prove_pin(&self, id: i32, pin: &QString, salt: &QString) {
        let (thread, pin, salt) = (self.qt_thread(), pin.to_string(), salt.to_string());
        // It takes a moment, in which the window should not stand still.
        std::thread::spawn(move || {
            let proof = pin::prove(&pin, &salt).map(|proof| serde_json::json!(proof).to_string());
            let reply = News::Reply(id, proof.map_err(|e| format!("{e:#}")));
            let _ = thread.queue(move |backend| backend.receive(reply));
        });
    }

    fn new_salt(&self) -> QString {
        QString::from(&pin::new_salt().unwrap_or_default())
    }

    fn idle_seconds(&self) -> i32 {
        qobject::idle_seconds()
    }

    fn pick_file(&self, id: i32, title: &QString, endings: &QString) {
        let endings = endings.to_string().split_whitespace().map(str::to_owned).collect();
        service::ask(Ask::PickFile(id, title.to_string(), endings));
    }

    fn pick_place(&self, id: i32, title: &QString, name: &QString) {
        service::ask(Ask::PickPlace(id, title.to_string(), name.to_string()));
    }

    /// Qt can do this itself on Windows.
    #[cfg(windows)]
    fn open_file(&self, _path: &QString) -> bool {
        false
    }

    /// Since 6.12, Qt goes through the desktop's portal, which asks every time which program to use.
    #[cfg(unix)]
    fn open_file(&self, path: &QString) -> bool {
        use std::{os::unix::process::CommandExt, process::Stdio};

        // In there, the portal is the only way.
        if std::path::Path::new("/.flatpak-info").exists() {
            return false;
        }
        let mut opener = std::process::Command::new("xdg-open");
        opener.arg(path.to_string()).env_remove("XDG_ACTIVATION_TOKEN").process_group(0);
        let opener = opener.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        // Some openers stay until the program ends, and all must be waited for.
        opener.map(|mut opener| std::thread::spawn(move || opener.wait())).is_ok()
    }

    /// The ending, which the service made sure of, leads Windows to the right program.
    #[cfg(windows)]
    fn open_document(&self, _path: &QString, _address: &QString, _kinds: &QString) -> bool {
        false
    }

    #[cfg(unix)]
    fn open_document(&self, path: &QString, address: &QString, kinds: &QString) -> bool {
        let is_free = !std::path::Path::new("/.flatpak-info").exists();
        if is_free {
            browser::open(path.to_string(), address.to_string(), kinds.to_string());
        }
        is_free
    }

    #[cfg(windows)]
    fn show_in_browser(&self, file: &QString, _link: &QString) -> bool {
        browser::show(&file.to_string())
    }

    #[cfg(unix)]
    fn show_in_browser(&self, file: &QString, link: &QString) -> bool {
        let is_free = !std::path::Path::new("/.flatpak-info").exists();
        if is_free {
            browser::show(file.to_string(), link.to_string());
        }
        is_free
    }

    fn give_back_memory(&self) {
        qobject::give_back_memory();
    }

    fn topic_name(&self) -> QString {
        qobject::random_name()
    }

    fn app_names(&self) -> QString {
        let names: Vec<_> = APPS.lines().filter_map(|line| line.rsplit_once('\t')).map(|(names, _)| names).collect();
        QString::from(&names.join("\n"))
    }

    fn app_icon(&self, name: &QString) -> QString {
        let name = name.to_string();
        let mut lines = APPS.lines().filter_map(|line| line.strip_prefix(&name)?.strip_prefix('\t'));
        QString::from(lines.next().and_then(|line| line.split_once('\t')).map_or("", |(_, svg)| svg))
    }

    fn copy_picture(&self, path: &QString) -> bool {
        qobject::copy_picture(path)
    }

    fn desktop_colors(&self) -> QString {
        QString::from(&serde_json::json!(kde::colors()).to_string())
    }

    fn tags(&self) -> QString {
        let all: Vec<_> = emoji::all().collect();
        QString::from(&serde_json::to_string(&all).unwrap_or_default())
    }

    fn about(&self) -> QString {
        QString::from(&about().to_string())
    }

    fn follow_log(&self) {
        follow_log();
    }

    fn desktop(&self) -> QString {
        if cfg!(windows) {
            return QString::from("windows");
        }
        let names = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_ascii_lowercase();
        let has = |name| names.split(':').any(|n| n == name);
        QString::from(if has("kde") {
            "kde"
        } else if has("gnome") {
            "gnome"
        } else {
            "other"
        })
    }

    fn new_icon(&self) -> QString {
        QString::from(&prefs::new_icon().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default())
    }

    fn make_icon(&self, picture: &QString) -> QString {
        let to = self.new_icon();
        if !to.is_empty() && qobject::make_icon(picture, &to) { to } else { QString::default() }
    }

    fn is_file(&self, path: &QString) -> bool {
        std::path::Path::new(&path.to_string()).is_file()
    }

    fn load_prefs(&self) -> QString {
        QString::from(&prefs::load())
    }

    fn save_prefs(&self, json: &QString) {
        if let Err(e) = prefs::save(&json.to_string()) {
            eprintln!("ntfly: cannot save the window's settings: {e}");
        }
    }

    fn shown_link(&self, url: &QString) -> QString {
        QString::from(&shown_link(&url.to_string()))
    }

    fn is_safe_link(&self, url: &QString) -> bool {
        is_safe_link(&url.to_string())
    }

    unsafe fn highlight(&self, document: *mut qobject::QObject, quiet: &QString, link: &QString, code: &QString) {
        // SAFETY: QML passes a live object or null, and the C++ side checks its type.
        unsafe { qobject::highlight_markdown(document, quiet, link, code) }
    }
}

fn about() -> serde_json::Value {
    #[cfg(unix)]
    let (package, desktop) = {
        let package = if std::path::Path::new("/.flatpak-info").exists() {
            "Flatpak"
        } else if ntfly_core::programs::image().is_some() {
            "AppImage"
        } else {
            ""
        };
        // Such as "ubuntu:GNOME", where the last one is the best known.
        let names = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        (package, names.rsplit(':').next().unwrap_or_default().to_owned())
    };
    #[cfg(windows)]
    let (package, desktop) = ("", "");
    serde_json::json!({
        "version": ntfly_core::VERSION, "package": package, "desktop": desktop,
        "qt": qobject::qt_version().to_string(), "system": qobject::system_name().to_string(),
    })
}

/// Must come before the window, so that the log tells why it does not open.
pub fn prepare_log() {
    let Some(folder) = prefs::data_dir() else { return };
    let about = about();
    let part = |name: &str| about[name].as_str().unwrap_or_default().to_owned();
    let (version, qt, system) = (part("version"), part("qt"), part("system"));
    let package = Some(part("package")).filter(|package| !package.is_empty()).map(|package| format!(" ({package})"));
    let about = format!("Ntfly {version}{}, Qt {qt}, {system} {}", package.unwrap_or_default(), part("desktop"));
    log::prepare("window", &folder, about);
    follow_log();
    qobject::log_qt_messages();
}

/// The service keeps the settings, but the window needs these also when there is no service.
fn follow_log() {
    let path = prefs::config_dir().map(|dir| dir.join("ntfly/config.toml"));
    if let Some(Ok(config)) = path.map(|path| Config::load(&path)) {
        log::follow(&config);
    }
}

/// Takes what Qt reports, as UTF-8, or what our QML prints if it is `ours`.
///
/// # Safety
/// `text` has `length` bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn ntfly_log_qt(text: *const u8, length: usize, ours: bool) {
    // SAFETY: the C++ side keeps the text until this returns.
    let text = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text, length) });
    match ours {
        true => log::problem("problem", text),
        false => log::qt(&text),
    }
}
