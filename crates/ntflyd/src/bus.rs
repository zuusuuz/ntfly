//! How the window reaches the service, and the service the window.

use std::process::Stdio;

use anyhow::{Context, Result, bail};
use ntfly_core::{
    api::{APP_ID, OPEN_VARIABLE, Request, SERVICE_PATH, WINDOW_NAME, WINDOW_PATH},
    programs,
};
use serde_json::json;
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
    // Both are there before the name is. The window calls as soon as it sees the name, and a call that came
    // before the objects were ready would never be answered.
    let bus = zbus::connection::Builder::session()
        .serve_at(runner::PATH, Runner::new(requests.clone()))
        .serve_at(SERVICE_PATH, Api(requests));
    let bus = bus.build().await.context("no desktop session was found")?;
    // Owning the name also makes sure that only one copy runs. The default flags would let a
    // second copy take the name over, so ask only not to wait for it.
    match bus.request_name_with_flags(APP_ID, fdo::RequestNameFlags::DO_NOT_QUEUE).await {
        Ok(fdo::RequestNameReply::PrimaryOwner) => {}
        Ok(_) | Err(zbus::Error::NameTaken) => bail!("Ntfly is already running"),
        Err(e) => return Err(e.into()),
    }
    Ok(bus)
}

/// Waits until the desktop's bus is gone. Nobody could reach this program after that, or see its popups.
pub async fn closed(bus: &Bus) {
    bus.closed().await;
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
    let program = programs::command("ntfly");
    let mut command = tokio::process::Command::new(&program[0]);
    command.args(&program[1..]).env(OPEN_VARIABLE, json!([server, topic, search]).to_string()).stdin(Stdio::null());
    if let Some(token) = token {
        command.env("XDG_ACTIVATION_TOKEN", token);
    }
    let mut window = command.spawn().context("cannot start the window")?;
    // Wait for its end, so that it does not stay behind as a zombie.
    tokio::task::spawn_local(async move { window.wait().await });
    Ok(())
}
