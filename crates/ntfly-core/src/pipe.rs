//! How the window and the background service reach each other on Windows, which has no session bus:
//! lines of JSON through a named pipe that belongs to the user alone.
//!
//! Like on the bus, logins are not part of it. They go through the keyring.

use serde::{Deserialize, Serialize};

use crate::api::Request;

/// What programs say to the service.
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "say", rename_all = "snake_case")]
// It is taken apart as soon as it was read.
#[allow(clippy::large_enum_variant)]
pub enum Ask {
    /// "I am the window." From then on, it hears of changes.
    Window,
    /// Answered with [`Tell::Answer`] or [`Tell::Refusal`] of the same number, not always in order.
    Call { id: u64, request: Request },
}

/// What the service says to programs.
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "say", rename_all = "snake_case")]
pub enum Tell {
    /// `json` is what the service answers to the [`Request`].
    Answer {
        id: u64,
        json: String,
    },
    Refusal {
        id: u64,
        why: String,
    },
    /// Something that the window shows may have changed.
    Changed,
    /// The window should come to the front, at this topic if there is one.
    Show {
        server: String,
        topic: String,
        search: String,
    },
    /// The window should close.
    Quit,
}

#[cfg(all(windows, feature = "desktop"))]
pub use here::{name, user};

#[cfg(all(windows, feature = "desktop"))]
mod here {
    use anyhow::Result;
    use windows::{
        Win32::{
            Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree},
            Security::{
                Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
            },
            System::Threading::{GetCurrentProcess, OpenProcessToken},
        },
        core::PWSTR,
    };

    /// The pipe of this user's service.
    pub fn name() -> Result<String> {
        Ok(format!(r"\\.\pipe\{}.{}", crate::api::APP_ID, user()?))
    }

    /// The user's security identifier, as text.
    pub fn user() -> Result<String> {
        let mut token = HANDLE::default();
        // SAFETY: the pointers are valid for the calls, the buffer is aligned for what is written into
        // it, and the text is freed after it was copied.
        unsafe {
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
            let mut buffer = [0u64; 32];
            let (space, mut used) = (size_of_val(&buffer) as u32, 0);
            let result = GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), space, &mut used);
            let _ = CloseHandle(token);
            result?;
            let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
            let mut text = PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid, &mut text)?;
            let sid = text.to_string();
            LocalFree(Some(HLOCAL(text.0.cast())));
            Ok(sid?)
        }
    }
}
