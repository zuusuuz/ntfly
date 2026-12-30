//! Logins, kept in Windows' Credential Manager and never in a file of ours.

use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::ERROR_NOT_FOUND,
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
        },
    },
    core::{HSTRING, PWSTR},
};

fn target(server: &str) -> HSTRING {
    format!("Ntfly: {server}").into()
}

pub async fn store(server: &str, secret: &str) -> Result<()> {
    let target = target(server);
    let mut secret = secret.as_bytes().to_vec();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        // Windows only reads it.
        TargetName: PWSTR(target.as_ptr().cast_mut()),
        CredentialBlobSize: secret.len() as u32,
        CredentialBlob: secret.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: everything that the credential points to lives until the call returns.
    unsafe { CredWriteW(&credential, 0) }.context("Windows did not save the login")
}

pub async fn load(server: &str) -> Result<String> {
    let mut found = std::ptr::null_mut();
    // SAFETY: when the call succeeds, `found` points to a credential that stays valid until it is freed.
    let secret = unsafe {
        CredReadW(&target(server), CRED_TYPE_GENERIC, None, &mut found)
            .with_context(|| format!("no login saved; run: ntflyd login {server}"))?;
        let credential = &*found;
        let secret = if credential.CredentialBlobSize == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(credential.CredentialBlob, credential.CredentialBlobSize as usize).to_vec()
        };
        CredFree(found.cast_const().cast());
        secret
    };
    String::from_utf8(secret).context("the saved login is not text")
}

pub async fn remove(server: &str) -> Result<()> {
    // SAFETY: the name lives until the call returns.
    match unsafe { CredDeleteW(&target(server), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => Err(e).context("Windows did not remove the login"),
        _ => Ok(()),
    }
}
