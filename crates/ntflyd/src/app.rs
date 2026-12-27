//! Ties the connections, the history, the popups and the tray together.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::Path,
    process::Stdio,
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use ksni::TrayMethods;
use ntfly_core::{
    config::{Config, Server, Topic},
    message::{Action, Event, Message, is_safe_link},
    store::{Change, Store},
};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::{Notify, mpsc},
    task::LocalSet,
    time::Instant,
};

use crate::{
    popup::{Popups, Shown},
    server,
    tray::{Command, TopicLine, Tray},
};

const PAUSE: Duration = Duration::from_secs(60 * 60);
/// More missed messages than this in one topic become a single popup.
const MAX_MISSED_POPUPS: usize = 5;

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait LoginManager {
    #[zbus(signal)]
    fn prepare_for_sleep(&self, starting: bool) -> zbus::Result<()>;
}

pub enum Status {
    Online,
    Offline(String),
}

pub struct App {
    servers: Vec<Rc<Server>>,
    store: RefCell<Store>,
    popups: Popups,
    tray: Option<ksni::Handle<Tray>>,
    problems: RefCell<HashMap<String, String>>,
    paused_until: Cell<Option<Instant>>,
    /// Fires when the computer wakes up, because connections rarely survive that.
    pub resumed: Notify,
}

pub async fn run(config: Config, history: &Path) -> Result<()> {
    let bus = zbus::Connection::session().await.context("no desktop session was found")?;
    // Owning the name also makes sure that only one copy runs. The default flags would let a
    // second copy take the name over, so ask only not to wait for it.
    match bus.request_name_with_flags(crate::APP_ID, zbus::fdo::RequestNameFlags::DO_NOT_QUEUE).await {
        Ok(zbus::fdo::RequestNameReply::PrimaryOwner) => {}
        Ok(_) | Err(zbus::Error::NameTaken) => bail!("Ntfly is already running"),
        Err(e) => return Err(e.into()),
    }

    let store = Store::open(history).with_context(|| format!("cannot open {}", history.display()))?;
    let (commands, mut inbox) = mpsc::unbounded_channel();
    let tray = Tray { commands, topics: Vec::new(), problems: Vec::new(), paused: false };
    let tray = match tray.assume_sni_available(true).spawn().await {
        Ok(handle) => Some(handle),
        Err(e) => {
            eprintln!("ntflyd: running without a tray icon: {e}");
            None
        }
    };
    let servers: Vec<Rc<Server>> = config.servers.into_iter().filter(|s| !s.topics.is_empty()).map(Rc::new).collect();
    let app = Rc::new(App {
        // Every server counts as not connected until it answers.
        problems: RefCell::new(servers.iter().map(|s| (s.url.clone(), "connecting".to_owned())).collect()),
        servers,
        store: RefCell::new(store),
        popups: Popups::new(&bus, config.popups.markdown).await?,
        tray,
        paused_until: Cell::new(None),
        resumed: Notify::new(),
    });
    app.refresh_tray().await;

    let tasks = LocalSet::new();
    for server in &app.servers {
        tasks.spawn_local(server::run(app.clone(), server.clone()));
    }
    tasks.spawn_local(app.clone().listen_to_popups());
    tasks.spawn_local(app.clone().prune_daily(config.history.days));
    tasks.spawn_local(app.clone().watch_sleep());

    let mut terminate = signal(SignalKind::terminate())?;
    tasks
        .run_until(async {
            loop {
                tokio::select! {
                    command = inbox.recv() => match command {
                        Some(Command::MarkRead { server, topic }) => {
                            app.log(app.store.borrow().mark_read(&server, &topic, None));
                            app.popups.close_topic(&server, &topic).await;
                            app.refresh_tray().await;
                        }
                        Some(Command::TogglePause) => app.clone().toggle_pause().await,
                        Some(Command::Quit) => break,
                        // The tray could not start, so no command will ever come.
                        None => std::future::pending().await,
                    },
                    _ = tokio::signal::ctrl_c() => break,
                    _ = terminate.recv() => break,
                }
            }
        })
        .await;
    if let Some(tray) = &app.tray {
        tray.shutdown().await;
    }
    Ok(())
}

impl App {
    fn log<T>(&self, result: Result<T>) {
        if let Err(e) = result {
            eprintln!("ntflyd: {e:#}");
        }
    }

    fn topic(&self, server: &str, topic: &str) -> Option<&Topic> {
        self.servers.iter().find(|s| s.url == server)?.topics.iter().find(|t| t.name == topic)
    }

    fn is_paused(&self) -> bool {
        self.paused_until.get().is_some_and(|end| Instant::now() < end)
    }

    pub fn cursor(&self, server: &str, topic: &str) -> Result<Option<i64>> {
        self.store.borrow().cursor(server, topic)
    }

    /// Stores a message. Returns whether it should be shown.
    async fn record(&self, server: &str, m: &Message, first_fetch: bool) -> Result<bool> {
        // A server must not be able to write into topics that were never subscribed to.
        let Some(topic) = self.topic(server, &m.topic) else {
            return Ok(false);
        };
        let change = self.store.borrow_mut().apply(server, m, !first_fetch)?;
        match change {
            Change::Nothing => Ok(false),
            Change::Cleared | Change::Deleted => {
                self.popups.close(server, &m.topic, m.sequence()).await;
                Ok(false)
            }
            Change::New | Change::Updated => {
                Ok(!first_fetch && !topic.muted && m.priority() >= topic.min_priority && !self.is_paused())
            }
        }
    }

    /// Handles a live message.
    pub async fn receive(&self, server: &str, m: &Message) -> Result<()> {
        if !matches!(m.event, Event::Message | Event::MessageClear | Event::MessageDelete) {
            return Ok(());
        }
        if self.record(server, m, false).await? {
            // A broken notification service must not end the connection.
            self.log(self.popups.show(server, m).await.context("cannot show a popup"));
        }
        self.refresh_tray().await;
        Ok(())
    }

    /// Handles what arrived while disconnected. The first fetch of a new topic only fills the history.
    pub async fn receive_missed(&self, server: &str, topic: &str, all: &[Message], first_fetch: bool) -> Result<()> {
        let mut show: Vec<&Message> = Vec::new();
        for m in all.iter().filter(|m| m.topic == topic) {
            // Only the last state of a sequence matters.
            let wanted = self.record(server, m, first_fetch).await?;
            if wanted || matches!(m.event, Event::MessageClear | Event::MessageDelete) {
                show.retain(|old| old.sequence() != m.sequence());
            }
            if wanted {
                show.push(m);
            }
        }
        self.store.borrow().mark_fetched(server, topic)?;
        if show.len() > MAX_MISSED_POPUPS {
            self.log(self.popups.show_summary(server, topic, show.len()).await);
        } else {
            for m in show {
                self.log(self.popups.show(server, m).await);
            }
        }
        self.refresh_tray().await;
        Ok(())
    }

    pub async fn set_status(&self, server: &str, status: Status) {
        match status {
            Status::Online => self.problems.borrow_mut().remove(server),
            Status::Offline(why) => self.problems.borrow_mut().insert(server.to_owned(), why),
        };
        self.refresh_tray().await;
    }

    fn topic_lines(&self) -> Vec<TopicLine> {
        let store = self.store.borrow();
        self.servers
            .iter()
            .flat_map(|s| s.topics.iter().map(move |t| (s, t)))
            .map(|(s, t)| TopicLine {
                server: s.url.clone(),
                topic: t.name.clone(),
                unread: store.unread(&s.url, &t.name).unwrap_or(0),
            })
            .collect()
    }

    async fn refresh_tray(&self) {
        let Some(tray) = &self.tray else { return };
        let topics = self.topic_lines();
        let problems = self.problems.borrow().keys().map(|url| format!("Not connected to {url}")).collect();
        let paused = self.is_paused();
        tray.update(|t| {
            t.topics = topics;
            t.problems = problems;
            t.paused = paused;
        })
        .await;
    }

    async fn toggle_pause(self: Rc<Self>) {
        if self.is_paused() {
            self.paused_until.set(None);
        } else {
            let end = Instant::now() + PAUSE;
            self.paused_until.set(Some(end));
            let app = self.clone();
            tokio::task::spawn_local(async move {
                tokio::time::sleep_until(end).await;
                app.refresh_tray().await;
            });
        }
        self.refresh_tray().await;
    }

    async fn prune_daily(self: Rc<Self>, days: u32) {
        loop {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            self.log(self.store.borrow().prune(now, days));
            tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
        }
    }

    async fn watch_sleep(self: Rc<Self>) {
        // Without systemd-logind, a lost connection is still noticed by its silence.
        let _: zbus::Result<()> = async {
            let bus = zbus::Connection::system().await?;
            let mut signals = LoginManagerProxy::new(&bus).await?.receive_prepare_for_sleep().await?;
            while let Some(signal) = signals.next().await {
                if !signal.args()?.starting {
                    self.resumed.notify_waiters();
                }
            }
            Ok(())
        }
        .await;
    }

    async fn listen_to_popups(self: Rc<Self>) {
        let result: Result<()> = async {
            let proxy = &self.popups.proxy;
            let mut clicks = proxy.receive_action_invoked().await?;
            let mut closed = proxy.receive_notification_closed().await?;
            let mut tokens = proxy.receive_activation_token().await?;
            loop {
                tokio::select! {
                    // A token comes just before the click that it belongs to.
                    biased;
                    Some(signal) = tokens.next() => {
                        let args = signal.args()?;
                        self.popups.set_token(args.id, args.activation_token.clone());
                    }
                    Some(signal) = clicks.next() => {
                        let args = signal.args()?;
                        if let Some(shown) = self.popups.get(args.id) {
                            tokio::task::spawn_local(self.clone().clicked(args.id, args.action_key.clone(), shown));
                        }
                    }
                    Some(signal) = closed.next() => {
                        self.popups.forget(signal.args()?.id);
                    }
                    else => bail!("the desktop session ended"),
                }
            }
        }
        .await;
        self.log(result.context("popup buttons will not work"));
    }

    async fn clicked(self: Rc<Self>, id: u32, key: String, shown: Shown) {
        let token = shown.token.as_deref();
        let action = key.parse::<usize>().ok().and_then(|i| shown.actions.get(i));
        let result = match action {
            None => match &shown.click {
                Some(url) if key == "default" => open_link(url, token).await,
                _ => return,
            },
            Some(a) if a.action == "http" => send_request(a).await,
            Some(a) => open_link(a.url.as_deref().unwrap_or_default(), token).await,
        };
        match result {
            Ok(()) => {
                // Clicking the popup itself, or an action marked `clear`, deals with the message.
                if action.is_none_or(|a| a.clear) {
                    self.log(self.store.borrow().mark_read(&shown.server, &shown.topic, shown.sequence.as_deref()));
                    self.popups.close_id(id).await;
                    self.refresh_tray().await;
                }
            }
            Err(e) => {
                let label = action.map_or("Open", |a| a.label.as_str());
                eprintln!("ntflyd: action failed: {e:#}");
                self.log(self.popups.show_problem(&shown.topic, &format!("\"{label}\" did not work: {e}")).await);
            }
        }
    }
}

async fn open_link(url: &str, token: Option<&str>) -> Result<()> {
    if !is_safe_link(url) {
        bail!("this kind of link is not allowed");
    }
    let mut command = tokio::process::Command::new("xdg-open");
    command.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(token) = token {
        command.env("XDG_ACTIVATION_TOKEN", token);
    }
    let status = command.status().await.context("cannot start xdg-open")?;
    if !status.success() {
        bail!("no program could open the link");
    }
    Ok(())
}

/// Runs an `http` action. It uses a client of its own, so a message can never make
/// us send a server's login or client certificate to an address it chose.
async fn send_request(action: &Action) -> Result<()> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(30)).build()?;
    let method = action.method.as_deref().unwrap_or("POST").to_ascii_uppercase();
    let mut request = client.request(method.parse()?, action.url.as_deref().unwrap_or_default());
    for (name, value) in &action.headers {
        request = request.header(name, value);
    }
    if let Some(body) = &action.body {
        request = request.body(body.clone());
    }
    let status = request.send().await.map_err(reqwest::Error::without_url)?.status();
    if !status.is_success() {
        bail!("the server answered {status}");
    }
    Ok(())
}
