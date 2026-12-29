//! Everything in Ntfly that does not depend on a desktop: the ntfy message
//! format, configuration, history, turning messages into text to show, and what the
//! window and the background service say to each other.

pub mod api;
pub mod codes;
pub mod config;
pub mod emoji;
#[cfg(feature = "desktop")]
pub mod keyring;
pub mod message;
#[cfg(feature = "desktop")]
pub mod portal;
pub mod render;
pub mod store;
