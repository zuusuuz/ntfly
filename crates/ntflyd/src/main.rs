//! The Ntfly background service: keeps the connections to ntfy servers open,
//! stores messages, shows popups and sits in the tray. It never loads Qt.

mod app;
mod bus;
mod clipboard;
mod desktop;
mod files;
mod notifier;
mod popup;
mod runner;
mod server;
mod sounds;
mod tray;

use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::PathBuf,
    process::ExitCode,
};

use anyhow::{Context, Result, bail};
use ntfly_core::{
    config::{Auth, Config},
    keyring,
};

const HELP: &str = "\
Ntfly background service

Usage:
  ntflyd                 run the service
  ntflyd check           check the configuration file
  ntflyd login <server>  store a server's password or access token in the keyring
  ntflyd logout <server> remove it again

The configuration file is ~/.config/ntfly/config.toml.";

fn main() -> ExitCode {
    // One thread is plenty for a handful of idle connections, and uses the least memory.
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let result = runtime.context("cannot start").and_then(|rt| rt.block_on(run()));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ntflyd: {e:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        [] => app::run(config_path()?, &data_dir()?).await,
        ["check"] => {
            let config = load_config()?;
            let topics: usize = config.servers.iter().map(|s| s.topics.len()).sum();
            println!("OK: {} server(s), {topics} topic(s)", config.servers.len());
            Ok(())
        }
        ["login", url] => {
            let config = load_config()?;
            let url = url.trim_end_matches('/');
            let server = config.servers.iter().find(|s| s.url == url);
            let prompt = match server.map(|s| s.auth) {
                Some(Auth::Password) => "Password: ",
                Some(Auth::Token) => "Access token: ",
                Some(Auth::None) => bail!("{url} has no auth setting in the configuration file"),
                None => bail!("{url} is not in the configuration file"),
            };
            let secret = rpassword::prompt_password(prompt)?;
            if secret.is_empty() {
                bail!("nothing entered");
            }
            keyring::store(url, &secret).await?;
            println!("Saved. Restart Ntfly to use it.");
            Ok(())
        }
        ["logout", url] => keyring::remove(url.trim_end_matches('/')).await,
        ["--version" | "-V"] => {
            println!("ntflyd {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => bail!("unknown arguments\n\n{HELP}"),
    }
}

fn config_path() -> Result<PathBuf> {
    Ok(base_dir("XDG_CONFIG_HOME", ".config")?.join("ntfly/config.toml"))
}

fn load_config() -> Result<Config> {
    Config::load(&config_path()?)
}

/// The folder for the history, readable only by its owner.
fn data_dir() -> Result<PathBuf> {
    let dir = base_dir("XDG_DATA_HOME", ".local/share")?.join("ntfly");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .and_then(|()| fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)))
        .with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

fn base_dir(variable: &str, fallback: &str) -> Result<PathBuf> {
    if let Some(dir) = env::var_os(variable).map(PathBuf::from).filter(|d| d.is_absolute()) {
        return Ok(dir);
    }
    Ok(PathBuf::from(env::var_os("HOME").context("HOME is not set")?).join(fallback))
}
