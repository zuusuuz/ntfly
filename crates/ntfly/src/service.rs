//! Talks to the background service, on a thread of its own so that the window never waits.

use std::{
    collections::HashMap,
    env,
    path::Path,
    process::Stdio,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use anyhow::{Context, Result};
use futures_util::StreamExt;
use ntfly_core::{
    api::{APP_ID, WINDOW_NAME, WINDOW_PATH},
    keyring, portal, programs,
};
use serde_json::Value;
use tokio::{
    process::Command,
    runtime::Runtime,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};
use zbus::{Connection, OwnedVariant, Variant, fdo, interface, proxy};

use crate::prefs;
pub use crate::talk::{Answer, Ask, News};

type Tell = Arc<dyn Fn(News) + Send + Sync>;

/// What [`first_window`] prepares and [`start`] takes over.
struct Prepared {
    runtime: Runtime,
    bus: Connection,
    asks: UnboundedReceiver<Ask>,
    calls: UnboundedReceiver<News>,
}

static PREPARED: Mutex<Option<Prepared>> = Mutex::new(None);
static ASKS: OnceLock<UnboundedSender<Ask>> = OnceLock::new();

#[proxy(
    interface = "io.github.zuusuuz.Ntfly1",
    default_service = "io.github.zuusuuz.Ntfly",
    default_path = "/io/github/zuusuuz/Ntfly"
)]
trait Service {
    fn call(&self, request: &str) -> zbus::Result<String>;
    #[zbus(signal)]
    fn changed(&self) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.portal.Settings",
    default_service = "org.freedesktop.portal.Desktop",
    default_path = "/org/freedesktop/portal/desktop"
)]
trait Settings {
    fn read(&self, namespace: &str, key: &str) -> zbus::Result<OwnedVariant>;
    #[zbus(signal)]
    fn setting_changed(&self, namespace: String, key: String, value: OwnedVariant) -> zbus::Result<()>;
}

/// Lets other programs bring this window to the front.
struct Window(UnboundedSender<News>);

#[interface(name = "io.github.zuusuuz.Ntfly.Window")]
impl Window {
    fn show(&self, server: String, topic: String, file: String, search: String, token: String) {
        let _ = self.0.send(News::Called { server, topic, file, search, token });
    }

    fn quit(&self) {
        let _ = self.0.send(News::Quit);
    }
}

/// Makes this the only window. If there is one already, it is brought to the front instead.
pub fn first_window(server: &str, topic: &str, file: &str, search: &str) -> Result<bool> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let (called, calls) = unbounded_channel();
    let bus = runtime.block_on(async {
        if !topic.is_empty() || !file.is_empty() {
            let token = String::new();
            let (server, topic, file, search) = (server.into(), topic.into(), file.into(), search.into());
            let _ = called.send(News::Called { server, topic, file, search, token });
        }
        // Calls that come right after the name is there get lost if the object is only added afterwards.
        let bus = zbus::connection::Builder::session().serve_at(WINDOW_PATH, Window(called));
        let bus = bus.build().await.context("no desktop session was found")?;
        match bus.request_name_with_flags(WINDOW_NAME, fdo::RequestNameFlags::DO_NOT_QUEUE).await {
            Ok(fdo::RequestNameReply::PrimaryOwner) => Ok(Some(bus)),
            Ok(_) | Err(zbus::Error::NameTaken) => {
                let token = env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
                let arguments = (server, topic, file, search, token);
                let show = bus.call_method(Some(WINDOW_NAME), WINDOW_PATH, Some(WINDOW_NAME), "Show", &arguments);
                tokio::time::timeout(Duration::from_secs(5), show)
                    .await
                    .context("the open window does not answer")??;
                Ok(None)
            }
            Err(e) => Err(anyhow::Error::from(e)),
        }
    })?;
    let Some(bus) = bus else { return Ok(false) };
    let (asked, asks) = unbounded_channel();
    let _ = ASKS.set(asked);
    *PREPARED.lock().unwrap() = Some(Prepared { runtime, bus, asks, calls });
    Ok(true)
}

pub fn ask(ask: Ask) {
    if let Some(asks) = ASKS.get() {
        let _ = asks.send(ask);
    }
}

/// Waits until everything that was asked for has been answered, but not for long.
pub fn finish() {
    let (done, wait) = std::sync::mpsc::channel();
    ask(Ask::Finish(done));
    let _ = wait.recv_timeout(Duration::from_secs(3));
}

/// Whether the window has loaded far enough to call [`start`].
pub fn is_started() -> bool {
    PREPARED.lock().unwrap().is_none()
}

pub fn start(tell: impl Fn(News) + Send + Sync + 'static) {
    let Some(prepared) = PREPARED.lock().unwrap().take() else { return };
    let tell: Tell = Arc::new(tell);
    std::thread::spawn(move || {
        let Prepared { runtime, bus, asks, calls } = prepared;
        runtime.block_on(async {
            let (service, mode) = tokio::join!(run(&bus, asks, calls, tell.clone()), follow_mode(&bus, tell.clone()));
            // Without a portal, the window goes by the colours that Qt gives it.
            let _ = mode;
            if let Err(e) = service {
                tell(News::Connected(false, format!("{e:#}")));
            }
        });
    });
}

async fn run(
    bus: &Connection,
    mut asks: UnboundedReceiver<Ask>,
    mut calls: UnboundedReceiver<News>,
    tell: Tell,
) -> Result<()> {
    let service = ServiceProxy::builder(bus).cache_properties(zbus::proxy::CacheProperties::No).build().await?;
    let mut changes = service.receive_changed().await?;
    let names = fdo::DBusProxy::new(bus).await?;
    let mut owners = names.receive_name_owner_changed_with_args(&[(0, APP_ID)]).await?;
    if names.name_has_owner(APP_ID.try_into()?).await? {
        tell(greet(&service).await);
    } else {
        start_service(tell.clone());
    }
    let mut pending = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            Some(_) = pending.join_next() => {}
            Some(change) = owners.next() => {
                let is_there = change.args()?.new_owner.is_some();
                tell(if is_there {
                    greet(&service).await
                } else {
                    News::Connected(false, "It stopped, and is starting again.".into())
                });
                if !is_there {
                    // Not at once, so that a service that keeps failing does not keep us busy.
                    let (names, tell) = (names.clone(), tell.clone());
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        let name = APP_ID.try_into().expect("a valid name");
                        if !names.name_has_owner(name).await.unwrap_or(false) {
                            start_service(tell);
                        }
                    });
                }
            }
            Some(_) = changes.next() => {
                tell(News::Changed);
                // Many messages at once are one change to the window.
                tokio::time::sleep(Duration::from_millis(50)).await;
                while futures_util::FutureExt::now_or_never(changes.next()).flatten().is_some() {}
                tell(News::Changed);
            }
            Some(call) = calls.recv() => tell(call),
            Some(ask) = asks.recv() => match ask {
                Ask::Request(id, json) => {
                    let (service, tell) = (service.clone(), tell.clone());
                    pending.spawn(async move {
                        tell(News::Reply(id, service.call(&json).await.map_err(explain)));
                    });
                }
                Ask::StoreLogin(id, server, secret) => {
                    let tell = tell.clone();
                    pending.spawn(async move {
                        let done = match secret.as_str() {
                            "" => keyring::remove(&server).await,
                            secret => keyring::store(&server, secret).await,
                        };
                        tell(News::Reply(id, done.map(|()| "null".into()).map_err(|e| format!("{e:#}"))));
                    });
                }
                Ask::LoadLogin(id, server) => {
                    let tell = tell.clone();
                    pending.spawn(async move {
                        let secret = keyring::load(&server).await.map(|secret| serde_json::json!(secret).to_string());
                        tell(News::Reply(id, secret.map_err(|e| format!("{e:#}"))));
                    });
                }
                // Neither is among the pending ones, which the window waits for when it closes.
                Ask::PickFile(id, title, endings) => {
                    let (bus, tell) = (bus.clone(), tell.clone());
                    tokio::spawn(async move { tell(picked(id, pick_file(&bus, &title, &endings).await)) });
                }
                Ask::PickPlace(id, title, name) => {
                    let (bus, tell) = (bus.clone(), tell.clone());
                    tokio::spawn(async move {
                        let named = HashMap::from([("current_name", name.into())]);
                        tell(picked(id, ask_portal(&bus, "SaveFile", &title, named).await));
                    });
                }
                Ask::Finish(done) => {
                    while pending.join_next().await.is_some() {}
                    let _ = done.send(());
                }
            },
            else => return Ok(()),
        }
    }
}

/// Whether the service that runs is ours. A Flatpak and an installed Ntfly reach each other, but neither can
/// see the pictures and settings of the other.
async fn greet(service: &ServiceProxy<'_>) -> News {
    let state = service.call(r#"{"do":"state"}"#);
    let other = match tokio::time::timeout(Duration::from_secs(5), state).await {
        Ok(Ok(state)) => {
            let state: Value = serde_json::from_str(&state).unwrap_or_default();
            let ours = prefs::data_dir().map(|dir| dir.to_string_lossy().into_owned());
            // Older versions do not say where they keep things.
            let theirs = state["data"].as_str().map(str::to_owned);
            theirs.map_or(Path::new("/.flatpak-info").exists(), |theirs| Some(theirs) != ours)
        }
        // The next request will tell what is wrong.
        _ => false,
    };
    let why = if other {
        "Another copy of Ntfly runs instead, such as a Flatpak beside an installed one, and has settings and \
         messages of its own. To use this one, choose \u{201c}Quit\u{201d} in the menu of the tray icon, then open Ntfly \
         again."
    } else {
        ""
    };
    News::Connected(!other, why.into())
}

/// Only the explanation, without the bus's name for the error.
fn explain(error: zbus::Error) -> String {
    match error {
        zbus::Error::MethodError(_, Some(why), _) => why,
        zbus::Error::FDO(e) => match *e {
            fdo::Error::Failed(why) => why,
            e => e.to_string(),
        },
        e => e.to_string(),
    }
}

/// Talks to the service without a window, starting it if needed.
pub fn ask_once<T>(talk: impl AsyncFnOnce(&dyn Fn(Value) -> Answer) -> Result<T>) -> Result<T> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    runtime.block_on(async {
        let bus = Connection::session().await.context("no desktop session was found")?;
        let service = ServiceProxy::builder(&bus).cache_properties(zbus::proxy::CacheProperties::No).build().await?;
        let names = fdo::DBusProxy::new(&bus).await?;
        let mut owners = names.receive_name_owner_changed_with_args(&[(0, APP_ID)]).await?;
        if !names.name_has_owner(APP_ID.try_into()?).await? {
            let (failed, mut failure) = unbounded_channel();
            start_service(Arc::new(move |news| {
                if let News::Connected(false, why) = news {
                    let _ = failed.send(why);
                }
            }));
            let started = async {
                tokio::select! {
                    Some(_) = owners.next() => Ok(()),
                    Some(why) = failure.recv() => Err(anyhow::anyhow!("{why}")),
                }
            };
            tokio::time::timeout(Duration::from_secs(15), started).await.context("the service does not start")??;
        }
        talk(&move |request| {
            let service = service.clone();
            Box::pin(async move { service.call(&request.to_string()).await.map_err(|e| anyhow::anyhow!(explain(e))) })
        })
        .await
    })
}

fn picked(id: i32, address: Result<String>) -> News {
    News::Reply(id, address.map(|address| serde_json::json!(address).to_string()).map_err(|e| format!("{e:#}")))
}

/// Lets the user pick a file. The endings are of the files to offer.
async fn pick_file(bus: &Connection, title: &str, endings: &[String]) -> Result<String> {
    let mut options = HashMap::new();
    if !endings.is_empty() {
        let patterns = |list: Vec<String>| list.into_iter().map(|pattern| (0u32, pattern)).collect::<Vec<_>>();
        let known = endings.iter().flat_map(|e| [format!("*.{e}"), format!("*.{}", e.to_uppercase())]).collect();
        let filters = vec![("Matching files", patterns(known)), ("All files", patterns(vec!["*".into()]))];
        options.insert("filters", filters.into());
    }
    ask_portal(bus, "OpenFile", title, options).await
}

/// Opens the desktop's own file dialog. Returns the address of the file, or an empty text.
async fn ask_portal(
    bus: &Connection,
    dialog: &str,
    title: &str,
    mut options: HashMap<&str, Variant<'_>>,
) -> Result<String> {
    let request = portal::Request::new(bus).await?;
    options.insert("handle_token", request.token.as_str().into());
    options.insert("modal", true.into());
    let place = Some("org.freedesktop.portal.FileChooser");
    bus.call_method(Some(portal::NAME), portal::PATH, place, dialog, &("", title, options)).await?;
    let Some(mut results) = request.answer().await? else { return Ok(String::new()) };
    let files = results.remove("uris").context("the desktop named no file")?;
    Ok(Vec::<String>::try_from(files)?.into_iter().next().unwrap_or_default())
}

/// Starts the background service, which stays when the window closes.
fn start_service(tell: Tell) {
    let program = programs::command("ntflyd");
    tokio::spawn(async move {
        let mut command = Command::new(&program[0]);
        command.args(&program[1..]);
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        let ended = match command.spawn() {
            Ok(mut service) => service.wait().await.is_ok_and(|status| !status.success()),
            Err(e) => {
                return tell(News::Connected(false, format!("{} could not start: {e}", program[0].to_string_lossy())));
            }
        };
        if ended {
            // Most likely a mistake in the configuration file, which this explains.
            let check = Command::new(&program[0]).args(&program[1..]).arg("check").output().await;
            let why = check.map(|o| String::from_utf8_lossy(&o.stderr).trim().to_owned()).unwrap_or_default();
            tell(News::Connected(false, why));
        }
    });
}

async fn follow_mode(bus: &Connection, tell: Tell) -> zbus::Result<()> {
    const WHERE: (&str, &str) = ("org.freedesktop.appearance", "color-scheme");
    let name = |value: &OwnedVariant| match number(value) {
        Some(1) => "dark",
        Some(2) => "light",
        _ => "",
    };
    let settings = SettingsProxy::new(bus).await?;
    let mut changes = settings.receive_setting_changed().await?;
    tell(News::Mode(name(&settings.read(WHERE.0, WHERE.1).await?)));
    while let Some(change) = changes.next().await {
        let args = change.args()?;
        if (args.namespace.as_str(), args.key.as_str()) == WHERE {
            tell(News::Mode(name(&args.value)));
        }
    }
    Ok(())
}

/// The portal wraps the number in one or two variants.
fn number(value: &Variant<'_>) -> Option<u32> {
    match value {
        Variant::U32(n) => Some(*n),
        Variant::Variant(inner) => number(inner),
        _ => None,
    }
}
