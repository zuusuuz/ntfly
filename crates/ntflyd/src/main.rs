//! The Ntfly background service: keeps the connections to ntfy servers open,
//! stores messages, shows popups and sits in the tray. It never loads Qt.

// Started at login, it must not open a terminal.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod again;
mod app;
#[cfg_attr(windows, path = "windows/bus.rs")]
mod bus;
mod carry;
#[cfg_attr(windows, path = "windows/clipboard.rs")]
mod clipboard;
#[cfg_attr(windows, path = "windows/desktop.rs")]
mod desktop;
mod files;
mod mark;
#[cfg_attr(windows, path = "windows/notifier.rs")]
mod notifier;
mod outside;
mod popup;
#[cfg(windows)]
#[path = "windows/registry.rs"]
mod registry;
#[cfg(unix)]
mod runner;
mod server;
mod sounds;
#[cfg_attr(windows, path = "windows/tray.rs")]
mod tray;
#[cfg(windows)]
#[path = "windows/ui.rs"]
mod ui;
mod updates;

use std::{env, process::ExitCode};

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

The configuration file is ";

fn main() -> ExitCode {
    #[cfg(windows)]
    ntfly_core::folders::ignore_planted_libraries();
    desktop::prepare();
    // What the user types in a terminal tells by itself when it fails.
    let crashes = if env::args_os().len() < 2 { again::prepare() } else { 0 };
    // One thread is plenty for a handful of idle connections, and uses the least memory.
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let result = runtime.context("cannot start").and_then(|rt| rt.block_on(run(crashes)));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            app::report(&e);
            ExitCode::FAILURE
        }
    }
}

async fn run(crashes: u32) -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        [] => app::run(desktop::config_path()?, &desktop::data_dir()?, crashes).await,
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
            println!("ntflyd {}", ntfly_core::VERSION);
            Ok(())
        }
        ["--help" | "-h"] => {
            println!("{HELP}{}.", desktop::config_path()?.display());
            Ok(())
        }
        // Windows adds this when it starts the service because a popup was pressed.
        #[cfg(windows)]
        ["-Embedding"] => app::run(desktop::config_path()?, &desktop::data_dir()?, crashes).await,
        #[cfg(windows)]
        ["open", url] => desktop::open_here(url),
        #[cfg(windows)]
        ["play"] => desktop::play_here(None),
        #[cfg(windows)]
        ["play", file] => desktop::play_here(Some(file)),
        _ => bail!("unknown arguments\n\n{HELP}{}.", desktop::config_path()?.display()),
    }
}

fn load_config() -> Result<Config> {
    Config::load(&desktop::config_path()?)
}
