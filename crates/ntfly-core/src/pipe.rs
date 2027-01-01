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

/// What a second window says to the first one before it ends: what to come to the front with.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Call {
    pub server: String,
    pub topic: String,
    /// A file to send.
    pub file: String,
    pub search: String,
}

#[cfg(all(windows, feature = "desktop"))]
pub use here::{name, open, serve, window_name};

#[cfg(all(windows, feature = "desktop"))]
mod here {
    use anyhow::Result;
    use std::os::windows::io::AsRawHandle;

    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions};
    use windows::{
        Win32::{
            Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree},
            Security::{
                Authorization::{
                    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
                    SDDL_REVISION_1, SE_KERNEL_OBJECT,
                },
                GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
                TOKEN_QUERY, TOKEN_USER, TokenUser,
            },
            System::Threading::{GetCurrentProcess, OpenProcessToken},
        },
        core::{HSTRING, PWSTR},
    };

    /// The pipe of this user's service.
    pub fn name() -> Result<String> {
        Ok(format!(r"\\.\pipe\{}.{}", crate::api::APP_ID, user()?))
    }

    /// The pipe of this user's window, while it is open. It takes one line, with a [`super::Call`].
    pub fn window_name() -> Result<String> {
        Ok(format!(r"\\.\pipe\{}.{}", crate::api::WINDOW_NAME, user()?))
    }

    /// One end of a pipe, for one program. Only programs of the same user can open the other one. As the
    /// `first`, it fails if there is a pipe of that name already.
    pub fn serve(name: &str, first: bool) -> std::io::Result<NamedPipeServer> {
        let user = user().map_err(std::io::Error::other)?;
        let mut rights = PSECURITY_DESCRIPTOR::default();
        // SAFETY: Windows makes the description, which is freed once the pipe was created with it.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(format!("O:{user}D:P(A;;GA;;;{user})")),
                SDDL_REVISION_1,
                &mut rights,
                None,
            )?;
            let mut attributes = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: rights.0,
                bInheritHandle: false.into(),
            };
            // Other computers are refused by default.
            let pipe = ServerOptions::new()
                .first_pipe_instance(first)
                .in_buffer_size(4096)
                .out_buffer_size(4096)
                .create_with_security_attributes_raw(name, (&raw mut attributes).cast());
            LocalFree(Some(HLOCAL(rights.0)));
            pipe
        }
    }

    /// The other end, if a program of the same user made it. Any user of the computer can make a pipe of this name
    /// first, and would otherwise hear everything that is said here.
    pub fn open(name: &str) -> std::io::Result<NamedPipeClient> {
        let pipe = ClientOptions::new().open(name)?;
        let (mut owner, mut about) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
        // SAFETY: the pipe is open. Windows makes the description, which holds the owner and is freed after it was
        // copied.
        let owner = unsafe {
            let handle = HANDLE(pipe.as_raw_handle());
            let what = OWNER_SECURITY_INFORMATION;
            GetSecurityInfo(handle, SE_KERNEL_OBJECT, what, Some(&mut owner), None, None, None, Some(&mut about))
                .ok()?;
            let owner = text(owner);
            LocalFree(Some(HLOCAL(about.0)));
            owner
        };
        if owner.map_err(std::io::Error::other)? != user().map_err(std::io::Error::other)? {
            return Err(std::io::Error::other("another user of this computer is in the way"));
        }
        Ok(pipe)
    }

    /// SAFETY: the identifier must be valid.
    unsafe fn text(id: PSID) -> Result<String> {
        let mut text = PWSTR::null();
        // SAFETY: the text is freed after it was copied.
        unsafe {
            ConvertSidToStringSidW(id, &mut text)?;
            let copy = text.to_string();
            LocalFree(Some(HLOCAL(text.0.cast())));
            Ok(copy?)
        }
    }

    /// The user's security identifier, as text.
    fn user() -> Result<String> {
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
            text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid)
        }
    }
}
