//! Ties the connections, the history, the popups and the tray together.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use ksni::TrayMethods;
use ntfly_core::{
    api::{APP_ID, MessageView, Publish, Request, SERVICE_PATH, ServerState, State, TopicState},
    config::{Auth, Config, Server, Topic},
    keyring,
    message::{Action, Event, Message, is_safe_link},
    store::{Change, Store},
};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::{Notify, mpsc},
    task::{AbortHandle, LocalSet, spawn_local},
    time::Instant,
};

use crate::{
    bus::{self, Api},
    desktop,
    images::Images,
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
    bus: zbus::Connection,
    config: RefCell<Config>,
    config_path: PathBuf,
    store: RefCell<Store>,
    popups: Popups,
    images: Images,
    tray: Option<ksni::Handle<Tray>>,
    /// The running connections by server address, with the settings they were made with.
    connections: RefCell<HashMap<String, (Server, AbortHandle)>>,
    problems: RefCell<HashMap<String, String>>,
    paused_until: Cell<Option<Instant>>,
    /// Messages being sent right now. They come back through the live stream, often first.
    outgoing: RefCell<Vec<Publish>>,
    /// The topic on screen in the window.
    viewing: RefCell<Option<(String, String)>>,
    /// Fires when the computer wakes up, because connections rarely survive that.
    pub resumed: Notify,
}

pub async fn run(config_path: PathBuf, data: &Path) -> Result<()> {
    let config = Config::load(&config_path)?;
    let bus = zbus::Connection::session().await.context("no desktop session was found")?;
    let (requests, mut asked) = mpsc::unbounded_channel();
    bus.object_server().at(SERVICE_PATH, Api(requests)).await?;
    // Owning the name also makes sure that only one copy runs. The default flags would let a
    // second copy take the name over, so ask only not to wait for it.
    match bus.request_name_with_flags(APP_ID, zbus::fdo::RequestNameFlags::DO_NOT_QUEUE).await {
        Ok(zbus::fdo::RequestNameReply::PrimaryOwner) => {}
        Ok(_) | Err(zbus::Error::NameTaken) => bail!("Ntfly is already running"),
        Err(e) => return Err(e.into()),
    }

    let history = data.join("history.db");
    let store = Store::open(&history).with_context(|| format!("cannot open {}", history.display()))?;
    let (commands, mut inbox) = mpsc::unbounded_channel();
    let tray = Tray { commands, topics: Vec::new(), problems: Vec::new(), paused: false };
    let tray = match tray
        .assume_sni_available(true)
        // Flatpak gives out no names like the one trays usually take. They work without it.
        .disable_dbus_name(desktop::in_flatpak())
        .spawn()
        .await
    {
        Ok(handle) => Some(handle),
        Err(e) => {
            eprintln!("ntflyd: running without a tray icon: {e}");
            None
        }
    };
    let app = Rc::new(App {
        popups: Popups::new(&bus, config.popups.clone()).await?,
        images: Images::new(data.join("images")),
        bus,
        config: RefCell::new(config),
        config_path,
        store: RefCell::new(store),
        tray,
        connections: RefCell::default(),
        problems: RefCell::default(),
        paused_until: Cell::new(None),
        outgoing: RefCell::default(),
        viewing: RefCell::default(),
        resumed: Notify::new(),
    });

    let mut terminate = signal(SignalKind::terminate())?;
    LocalSet::new()
        .run_until(async {
            app.update_connections();
            app.refresh().await;
            spawn_local(app.clone().listen_to_popups());
            spawn_local(app.clone().prune_daily());
            spawn_local(app.clone().watch_sleep());
            loop {
                tokio::select! {
                    command = inbox.recv() => match command {
                        Some(Command::Open { token }) => {
                            app.log(bus::open_window(&app.bus, None, token.as_deref()).await);
                        }
                        Some(Command::MarkRead { server, topic }) => app.log(app.mark_read(&server, &topic).await),
                        Some(Command::TogglePause) => app.clone().toggle_pause().await,
                        Some(Command::Quit) => break app.close_window().await,
                        // The tray could not start, so no command will ever come.
                        None => std::future::pending().await,
                    },
                    Some((request, answer)) = asked.recv() => {
                        if matches!(request, Request::Quit) {
                            break app.close_window().await;
                        }
                        let app = app.clone();
                        // On its own, so that sending a large file holds nothing up.
                        spawn_local(async move { answer.send(app.handle(request).await) });
                    }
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

    fn server(&self, url: &str) -> Result<Server> {
        let config = self.config.borrow();
        config.servers.iter().find(|s| s.url == url).cloned().with_context(|| format!("{url} is not set up"))
    }

    fn topic(&self, server: &str, topic: &str) -> Option<Topic> {
        let config = self.config.borrow();
        config.servers.iter().find(|s| s.url == server)?.topics.iter().find(|t| t.name == topic).cloned()
    }

    fn label(&self, server: &str, topic: &str) -> String {
        self.topic(server, topic).map_or_else(|| topic.to_owned(), |t| t.label().to_owned())
    }

    async fn handle(self: Rc<Self>, request: Request) -> Result<String> {
        match request {
            Request::State => return Ok(serde_json::to_string(&self.state())?),
            Request::Messages { server, topic, search, limit } => {
                let found = self.store.borrow().recent(&server, &topic, &search, limit)?;
                let views: Vec<MessageView> = found.into_iter().map(MessageView::from).collect();
                return Ok(serde_json::to_string(&views)?);
            }
            Request::Publish(p) => return Ok(self.publish(p).await?.to_string()),
            Request::MarkRead { server, topic } if !topic.is_empty() => self.mark_read(&server, &topic).await?,
            Request::MarkRead { .. } => {
                let servers = self.config.borrow().servers.clone();
                for (server, topic) in servers.iter().flat_map(|s| s.topics.iter().map(move |t| (s, t))) {
                    self.mark_read(&server.url, &topic.name).await?;
                }
            }
            Request::Delete { server, topic, sequence, until } => {
                let sequence = sequence.as_deref();
                self.images.forget(&server, &self.store.borrow().files(&server, &topic, sequence, until)?);
                self.store.borrow().delete(&server, &topic, sequence, until)?;
                match sequence {
                    Some(sequence) => self.popups.close(&server, &topic, sequence).await,
                    None => self.popups.close_topic(&server, &topic).await,
                }
            }
            Request::Image { server, topic, sequence, anywhere } => {
                let message = self.store.borrow().find(&server, &topic, &sequence)?.context("the message is gone")?;
                let file = message.attachment.context("the message has no file")?;
                let path = self.images.get(&self.server(&server)?, &file, anywhere).await?;
                return Ok(serde_json::to_string(&path)?);
            }
            Request::Act { server, topic, sequence, index } => {
                let message = self.store.borrow().find(&server, &topic, &sequence)?.context("the message is gone")?;
                let action = message.actions.get(index).filter(|a| a.action == "http").context("no such button")?;
                send_request(action).await?;
                if action.clear {
                    self.popups.close(&server, &topic, &sequence).await;
                }
            }
            Request::Viewing { at } => {
                if let Some((server, topic)) = &at {
                    self.mark_read(server, topic).await?;
                }
                self.viewing.replace(at);
            }
            Request::SaveServer { server } => {
                let url = server.url.trim_end_matches('/').to_owned();
                self.change_config(|config| match config.servers.iter_mut().find(|s| s.url == url) {
                    Some(old) => *old = Server { topics: std::mem::take(&mut old.topics), ..server },
                    None => config.servers.push(server),
                })?;
                // Also when nothing changed here, because the login may have.
                self.disconnect(&url);
            }
            Request::RemoveServer { url } => {
                let server = self.server(&url)?;
                self.change_config(|config| config.servers.retain(|s| s.url != url))?;
                for topic in &server.topics {
                    self.forget(&url, &topic.name).await?;
                }
                if server.auth != Auth::None {
                    keyring::remove(&url).await?;
                }
            }
            Request::SaveTopic { server, topic } => {
                self.server(&server)?;
                self.change_config(|config| {
                    let Some(server) = config.servers.iter_mut().find(|s| s.url == server) else { return };
                    match server.topics.iter_mut().find(|t| t.name == topic.name) {
                        Some(old) => *old = topic,
                        None => server.topics.push(topic),
                    }
                })?;
            }
            Request::RemoveTopic { server, topic } => {
                self.change_config(|config| {
                    for s in config.servers.iter_mut().filter(|s| s.url == server) {
                        s.topics.retain(|t| t.name != topic);
                    }
                })?;
                self.forget(&server, &topic).await?;
            }
            Request::SavePopups { popups } => {
                self.change_config(|config| config.popups = popups.clone())?;
                self.popups.options.replace(popups);
            }
            Request::StartAtLogin { on } => desktop::set_start_at_login(&self.bus, on).await?,
            Request::Quit => {}
        }
        self.update_connections();
        self.refresh().await;
        Ok("null".into())
    }

    /// Quitting means all of Ntfly. A window that stays open would start the service again.
    async fn close_window(&self) {
        // One that does not respond must not keep the service from ending.
        let _ = tokio::time::timeout(Duration::from_secs(2), bus::close_window(&self.bus)).await;
    }

    fn state(&self) -> State {
        let (config, store, problems) = (self.config.borrow(), self.store.borrow(), self.problems.borrow());
        let servers = config.servers.iter().map(|s| ServerState {
            server: Server { topics: Vec::new(), ..s.clone() },
            problem: problems.get(&s.url).cloned(),
            topics: (s.topics.iter())
                .map(|t| TopicState { topic: t.clone(), unread: store.unread(&s.url, &t.name).unwrap_or(0) })
                .collect(),
        });
        State { servers: servers.collect(), popups: config.popups.clone(), starts_at_login: desktop::starts_at_login() }
    }

    fn change_config(&self, change: impl FnOnce(&mut Config)) -> Result<()> {
        let mut config = self.config.borrow().clone();
        change(&mut config);
        config.save(&self.config_path)?;
        self.config.replace(config);
        Ok(())
    }

    fn disconnect(&self, url: &str) {
        if let Some((_, task)) = self.connections.borrow_mut().remove(url) {
            task.abort();
        }
        self.problems.borrow_mut().remove(url);
    }

    /// Starts, restarts and stops connections, so that they match the configuration.
    fn update_connections(self: &Rc<Self>) {
        // Muting a topic is no reason to reconnect.
        let relevant = |server: &Server| {
            let mut server = server.clone();
            for topic in &mut server.topics {
                *topic = Topic {
                    name: std::mem::take(&mut topic.name),
                    display_name: String::new(),
                    muted: false,
                    min_priority: 1,
                };
            }
            server
        };
        let wanted: Vec<Server> =
            self.config.borrow().servers.iter().filter(|s| !s.topics.is_empty()).map(relevant).collect();
        let outdated: Vec<String> = (self.connections.borrow().iter())
            .filter(|(_, (settings, _))| !wanted.contains(settings))
            .map(|(url, _)| url.clone())
            .collect();
        for url in outdated {
            self.disconnect(&url);
        }
        for server in wanted {
            if !self.connections.borrow().contains_key(&server.url) {
                // It counts as not connected until it answers.
                self.problems.borrow_mut().insert(server.url.clone(), "connecting".into());
                let task = spawn_local(server::run(self.clone(), Rc::new(server.clone())));
                self.connections.borrow_mut().insert(server.url.clone(), (server, task.abort_handle()));
            }
        }
    }

    async fn forget(&self, server: &str, topic: &str) -> Result<()> {
        self.popups.close_topic(server, topic).await;
        self.images.forget(server, &self.store.borrow().files(server, topic, None, None)?);
        self.store.borrow_mut().forget_topic(server, topic)
    }

    async fn mark_read(&self, server: &str, topic: &str) -> Result<()> {
        self.store.borrow().mark_read(server, topic, None)?;
        self.popups.close_topic(server, topic).await;
        self.refresh().await;
        Ok(())
    }

    /// Sends a message. Returns when it will be delivered.
    async fn publish(&self, p: Publish) -> Result<i64> {
        let server = self.server(&p.server)?;
        self.outgoing.borrow_mut().push(p.clone());
        let result = server::publish(&server, &p).await;
        // The live stream may have delivered and removed it already.
        self.take_outgoing(&p.server, |o| same_message(o, &p));
        let message = result?;
        self.store.borrow().mark_sent(&p.server, &p.topic, message.sequence())?;
        self.refresh().await;
        Ok(message.time)
    }

    fn take_outgoing(&self, server: &str, is_it: impl Fn(&Publish) -> bool) -> bool {
        let mut outgoing = self.outgoing.borrow_mut();
        let found = outgoing.iter().position(|o| o.server == server && is_it(o));
        found.map(|at| outgoing.remove(at)).is_some()
    }

    /// Whether a message that arrives was sent from here.
    fn is_own(&self, server: &str, m: &Message) -> Result<bool> {
        let was_outgoing = self.take_outgoing(server, |o| {
            o.topic == m.topic
                && o.title == m.title
                && match (&o.file, &o.attach, &m.attachment) {
                    (None, None, None) => o.message.trim_end() == m.message.trim_end(),
                    (Some(path), None, Some(file)) => server::file_name(path) == file.name,
                    (None, Some(link), Some(file)) => link.url == file.url,
                    _ => false,
                }
        });
        if was_outgoing {
            self.store.borrow().mark_sent(server, &m.topic, m.sequence())?;
        }
        Ok(was_outgoing || self.store.borrow().is_sent(server, &m.topic, m.sequence())?)
    }

    async fn is_on_screen(&self, server: &str, topic: &str) -> bool {
        let viewing = self.viewing.borrow().as_ref().is_some_and(|(s, t)| s == server && t == topic);
        // The window cannot say goodbye if it crashes.
        viewing && bus::window_is_open(&self.bus).await
    }

    fn is_paused(&self) -> bool {
        self.paused_until.get().is_some_and(|end| Instant::now() < end)
    }

    pub fn cursor(&self, server: &str, topic: &str) -> Result<Option<i64>> {
        self.store.borrow().cursor(server, topic)
    }

    /// Stores a message. Returns whether it should be shown.
    async fn record(self: &Rc<Self>, server: &str, m: &Message, first_fetch: bool) -> Result<bool> {
        // A server must not be able to write into topics that were never subscribed to.
        let Some(topic) = self.topic(server, &m.topic) else {
            return Ok(false);
        };
        let quiet = first_fetch || self.is_own(server, m)? || self.is_on_screen(server, &m.topic).await;
        if m.event == Event::MessageDelete {
            self.images.forget(server, &self.store.borrow().files(server, &m.topic, Some(m.sequence()), None)?);
        }
        let change = self.store.borrow_mut().apply(server, m, !quiet)?;
        match change {
            Change::Nothing => Ok(false),
            Change::Cleared | Change::Deleted => {
                self.popups.close(server, &m.topic, m.sequence()).await;
                Ok(false)
            }
            Change::New | Change::Updated => {
                if !first_fetch {
                    self.keep_image(server, m);
                }
                Ok(!quiet && !topic.muted && m.priority() >= topic.min_priority && !self.is_paused())
            }
        }
    }

    /// Servers delete attachments after a while, so an image is fetched as soon as it is known.
    fn keep_image(self: &Rc<Self>, server: &str, m: &Message) {
        let Some(file) = m.attachment.clone().filter(|file| file.image_kind().is_some()) else { return };
        let Ok(server) = self.server(server) else { return };
        if file.on_server(&server.url).is_some() {
            let app = self.clone();
            // Without it, the window tries again and shows the reason.
            spawn_local(async move { app.images.get(&server, &file, false).await.ok() });
        }
    }

    /// Handles a live message.
    pub async fn receive(self: &Rc<Self>, server: &str, m: &Message) -> Result<()> {
        if !matches!(m.event, Event::Message | Event::MessageClear | Event::MessageDelete) {
            return Ok(());
        }
        if self.record(server, m, false).await? {
            // A broken notification service must not end the connection.
            self.log(self.popups.show(server, m, &self.label(server, &m.topic)).await.context("cannot show a popup"));
        }
        self.refresh().await;
        Ok(())
    }

    /// Handles what arrived while disconnected. The first fetch of a new topic only fills the history.
    pub async fn receive_missed(
        self: &Rc<Self>,
        server: &str,
        topic: &str,
        all: &[Message],
        first_fetch: bool,
    ) -> Result<()> {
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
            self.log(self.popups.show_summary(server, topic, &self.label(server, topic), show.len()).await);
        } else {
            for m in show {
                self.log(self.popups.show(server, m, &self.label(server, topic)).await);
            }
        }
        self.refresh().await;
        Ok(())
    }

    pub async fn set_status(&self, server: &str, status: Status) {
        match status {
            Status::Online => self.problems.borrow_mut().remove(server),
            Status::Offline(why) => self.problems.borrow_mut().insert(server.to_owned(), why),
        };
        self.refresh().await;
    }

    /// Brings the tray and the window up to date.
    async fn refresh(&self) {
        bus::emit_changed(&self.bus).await;
        let Some(tray) = &self.tray else { return };
        let mut topics = Vec::new();
        let mut problems = Vec::new();
        for ServerState { server, problem, topics: list } in self.state().servers {
            problems.extend(problem.map(|_| format!("Not connected to {}", server.url)));
            topics.extend(list.into_iter().map(|t| TopicLine {
                server: server.url.clone(),
                label: t.topic.label().to_owned(),
                topic: t.topic.name,
                unread: t.unread,
            }));
        }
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
            spawn_local(async move {
                tokio::time::sleep_until(end).await;
                app.refresh().await;
            });
        }
        self.refresh().await;
    }

    async fn prune_daily(self: Rc<Self>) {
        loop {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            let days = self.config.borrow().history.days;
            self.log(self.store.borrow().prune(now, days));
            self.images.prune(days);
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
                            spawn_local(self.clone().clicked(args.id, args.action_key.clone(), shown));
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
            None if key != "default" => return,
            None => match &shown.click {
                Some(url) => open_link(url, token).await,
                None => bus::open_window(&self.bus, Some((&shown.server, &shown.topic)), token).await,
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
                    self.refresh().await;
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

fn same_message(a: &Publish, b: &Publish) -> bool {
    a.topic == b.topic && a.title == b.title && a.message == b.message && a.file == b.file && a.attach == b.attach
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
