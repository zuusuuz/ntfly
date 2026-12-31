//! Shows a file of this computer in the web browser. Windows' usual way opens the program for such files instead.

use std::process::{Command, Stdio};

use windows::{
    Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_EXECUTABLE, AssocQueryStringW},
    core::{PWSTR, w},
};

/// Returns whether the browser was started.
pub fn show(address: &str) -> bool {
    let mut path = [0u16; 1024];
    let mut size = path.len() as u32;
    // SAFETY: the buffer is as large as stated, and Windows ends the text with a 0.
    let program = unsafe {
        let place = Some(PWSTR(path.as_mut_ptr()));
        if AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, w!("https"), w!("open"), place, &mut size).is_err() {
            return false;
        }
        PWSTR(path.as_mut_ptr()).to_string()
    };
    let Ok(program) = program else { return false };
    let mut browser = Command::new(program);
    browser.arg(address).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    browser.spawn().is_ok()
}
