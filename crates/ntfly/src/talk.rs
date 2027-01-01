//! What the window's two threads say to each other. The one that is not QML's is in `service`.

use std::pin::Pin;

use anyhow::Result;

// Windows has no use for the titles of the dialogs, which Qt shows there.
#[cfg_attr(windows, allow(dead_code))]
pub enum Ask {
    Request(i32, String),
    /// An empty secret removes the one that is there.
    StoreLogin(i32, String, String),
    LoadLogin(i32, String),
    /// Lets the user pick a file. The endings are of the files to offer, or none for all.
    PickFile(i32, String, Vec<String>),
    /// Lets the user pick where to save a file, for which there is a name already.
    PickPlace(i32, String, String),
    Finish(std::sync::mpsc::Sender<()>),
}

pub enum News {
    /// Whether the service is there and, if not, why.
    Connected(bool, String),
    /// "dark", "light" or empty.
    Mode(&'static str),
    Changed,
    Reply(i32, Result<String, String>),
    Called {
        server: String,
        topic: String,
        /// A file to send, or empty.
        file: String,
        /// Something to search for, or empty.
        search: String,
        token: String,
    },
    Quit,
}

/// What the service answers to a request.
pub type Answer = Pin<Box<dyn Future<Output = Result<String>>>>;

/// Why something with the keyring did not work, which is also worth a line in the log.
pub fn told(e: anyhow::Error) -> String {
    let why = format!("{e:#}");
    ntfly_core::log::problem("keyring", &why);
    why
}
