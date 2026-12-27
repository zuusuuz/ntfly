//! Logins, kept in the desktop's keyring and never in a file of ours.

use std::collections::HashMap;

use anyhow::{Context, Result};
use oo7::Keyring;

fn attributes(server: &str) -> HashMap<&'static str, &str> {
    HashMap::from([("application", crate::api::APP_ID), ("server", server)])
}

async fn open() -> Result<Keyring> {
    let keyring = Keyring::new().await.context("no keyring is available")?;
    keyring.unlock().await.context("the keyring is locked")?;
    Ok(keyring)
}

pub async fn store(server: &str, secret: &str) -> Result<()> {
    let label = format!("Ntfly login for {server}");
    open().await?.create_item(&label, &attributes(server), secret, true).await?;
    Ok(())
}

pub async fn load(server: &str) -> Result<String> {
    let items = open().await?.search_items(&attributes(server)).await?;
    let item = items.first().with_context(|| format!("no login saved; run: ntflyd login {server}"))?;
    let secret = item.secret().await?;
    Ok(std::str::from_utf8(secret.as_bytes()).context("the saved login is not text")?.to_owned())
}

pub async fn remove(server: &str) -> Result<()> {
    open().await?.delete(&attributes(server)).await?;
    Ok(())
}
