//! Everything in Ntfly that does not depend on a desktop: the ntfy message
//! format, configuration, history, turning messages into text to show, and what the
//! window and the background service say to each other.

pub mod api;
pub mod codes;
pub mod config;
pub mod emoji;
#[cfg(windows)]
pub mod folders;
mod html;
#[cfg(feature = "desktop")]
#[cfg_attr(windows, path = "keyring_windows.rs")]
pub mod keyring;
pub mod lock;
pub mod log;
pub mod message;
pub mod page;
pub mod parts;
pub mod pipe;
#[cfg(all(unix, feature = "desktop"))]
pub mod portal;
pub mod private;
#[cfg(unix)]
pub mod programs;
pub mod render;
pub mod store;
pub mod transfer;

/// The version to show. Packages from a checkout set their own, which names the commit as well.
pub const VERSION: &str = match option_env!("NTFLY_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};
