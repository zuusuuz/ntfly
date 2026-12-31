//! The user's part of the Windows registry. Nothing here needs an administrator.

use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW,
            RegSetKeyValueW,
        },
    },
    core::{HSTRING, PCWSTR},
};

/// Writes a text. The value with an empty name is the default one of its key.
pub fn set(key: &str, name: &str, text: &str) -> Result<()> {
    let data: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let (key_name, name) = (HSTRING::from(key), HSTRING::from(name));
    // SAFETY: the data is as long as stated and lives until the call returns.
    let result = unsafe {
        let size = size_of_val(&data[..]) as u32;
        RegSetKeyValueW(HKEY_CURRENT_USER, &key_name, &name, REG_SZ.0, Some(data.as_ptr().cast()), size)
    };
    result.ok().with_context(|| format!("cannot write {key} to the registry"))
}

pub fn has(key: &str, name: &str) -> bool {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    // SAFETY: nothing is written anywhere, only whether the value exists is asked for.
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &key, &name, windows::Win32::System::Registry::RRF_RT_ANY, None, None, None)
    }
    .is_ok()
}

/// The first byte of a value that is not text.
pub fn first_byte(key: &str, name: &str) -> Option<u8> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut data = [0u8; 64];
    let mut size = data.len() as u32;
    // SAFETY: the buffer is as large as stated.
    let result = unsafe {
        let data = Some(data.as_mut_ptr().cast());
        RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_BINARY, None, data, Some(&mut size))
    };
    (result.is_ok() && size > 0).then_some(data[0])
}

pub fn remove(key: &str, name: &str) -> Result<()> {
    let (key_name, name) = (HSTRING::from(key), HSTRING::from(name));
    // SAFETY: the names live until the call returns.
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &key_name, &name) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        result => result.ok().with_context(|| format!("cannot change {key} in the registry")),
    }
}

/// Removes a key with everything in it.
pub fn remove_key(key: &str) -> Result<()> {
    let key_name = HSTRING::from(key);
    // SAFETY: the name lives until the call returns.
    match unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key_name.as_ptr())) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        result => result.ok().with_context(|| format!("cannot remove {key} from the registry")),
    }
}
