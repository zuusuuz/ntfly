//! How the window reaches the service, and the service the window.

use std::{env, path::PathBuf, process::Stdio};

use anyhow::{Context, Result, bail};
use ntfly_core::api::{APP_ID, Request, SERVICE_PATH, WINDOW_NAME, WINDOW_PATH};
use tokio::sync::{mpsc::UnboundedSender, oneshot};
use zbus::{fdo, interface};

use crate::runner::{self, Runner};

const INTERFACE: &str = "io.github.zuusuuz.Ntfly1";

/// The connection to everything else on the desktop.
pub type Bus = zbus::Connection;

pub type Answer = oneshot::Sender<Result<String>>;

/// The object that the window calls. Requests are JSON, see [`Request`].
struct Api(UnboundedSender<(Request, Answer)>);

#[interface(name = "io.github.zuusuuz.Ntfly1")]
impl Api {
    async fn call(&self, request: String) -> fdo::Result<String> {
        let request = serde_json::from_str(&request).map_err(|e| fdo::Error::InvalidArgs(e.to_string()))?;
        let (answer, result) = oneshot::channel();
        let gone = |_| fdo::Error::Failed("the service is stopping".into());
        self.0.send((request, answer)).map_err(|_| gone(()))?;
        result.await.map_err(|_| gone(()))?.map_err(|e| fdo::Error::Failed(format!("{e:#}")))
    }
}

/// Makes this the one service that programs reach, and passes on what they ask.
pub async fn start(requests: UnboundedSender<(Request, Answer)>) -> Result<Bus> {
    let bus = Bus::session().await.context("no desktop session was found")?;
    bus.object_server().at(runner::PATH, Runner::new(requests.clone())).await?;
    bus.object_server().at(SERVICE_PATH, Api(requests)).await?;
    // Owning the name also makes sure that only one copy runs. The default flags would let a
    // second copy take the name over, so ask only not to wait for it.
    match bus.request_name_with_flags(APP_ID, fdo::RequestNameFlags::DO_NOT_QUEUE).await {
        Ok(fdo::RequestNameReply::PrimaryOwner) => {}
        Ok(_) | Err(zbus::Error::NameTaken) => bail!("Ntfly is already running"),
        Err(e) => return Err(e.into()),
    }
    Ok(bus)
}

/// Tells the window that something it shows may have changed.
pub async fn emit_changed(bus: &Bus) {
    // Without a window there is nobody to tell.
    let _ = bus.emit_signal(None::<&str>, SERVICE_PATH, INTERFACE, "Changed", &()).await;
}

pub async fn window_is_open(bus: &Bus) -> bool {
    let Ok(proxy) = fdo::DBusProxy::new(bus).await else { return false };
    proxy.name_has_owner(WINDOW_NAME.try_into().expect("a valid name")).await.unwrap_or(false)
}

pub async fn close_window(bus: &Bus) {
    if window_is_open(bus).await {
        let _ = bus.call_method(Some(WINDOW_NAME), WINDOW_PATH, Some(WINDOW_NAME), "Quit", &()).await;
    }
}

/// Opens the window, or brings it to the front, at a topic if one is given, with something to search there.
pub async fn open_window(bus: &Bus, at: Option<(&str, &str)>, search: &str, token: Option<&str>) -> Result<()> {
    let (server, topic) = at.unwrap_or_default();
    if window_is_open(bus).await {
        let arguments = (server, topic, "", search, token.unwrap_or_default());
        bus.call_method(Some(WINDOW_NAME), WINDOW_PATH, Some(WINDOW_NAME), "Show", &arguments).await?;
        return Ok(());
    }
    // Next to this program when run from a build folder or a package's private folder.
    let beside = env::current_exe().ok().map(|exe| exe.with_file_name("ntfly")).filter(|p| p.exists());
    let mut command = tokio::process::Command::new(beside.unwrap_or_else(|| PathBuf::from("ntfly")));
    command.args([server, topic, search]).stdin(Stdio::null());
    if let Some(token) = token {
        command.env("XDG_ACTIVATION_TOKEN", token);
    }
    let mut window = command.spawn().context("cannot start the window")?;
    // Wait for its end, so that it does not stay behind as a zombie.
    tokio::task::spawn_local(async move { window.wait().await });
    Ok(())
}
