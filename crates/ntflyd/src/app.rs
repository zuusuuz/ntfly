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
    api::{APP_ID, MessageView, Publish, Request, SERVICE_PATH, ServerState, State, TopicState, pending_login},
    config::{Auth, Config, Effect, Server, Topic},
    keyring,
    message::{Action, Event, Message, is_safe_link},
    store::{Change, Filter, Store},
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
    files::{Files, MAX_UNASKED},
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

/// Where a message that arrives was sent from.
#[derive(PartialEq, Eq)]
enum Origin {
    Elsewhere,
    Here,
    /// The user sent it to see its popup.
    Test,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub enum Status {
    Online,
    Offline(String),
}

pub struct App {
    bus: zbus::Connection,
    config: RefCell<Config>,
    config_path: PathBuf,
    /// Where the window keeps pictures of topic icons.
    icons: PathBuf,
    store: RefCell<Store>,
    popups: Popups,
    files: Files,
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
        popups: Popups::new(&bus, config.popups.clone(), data.join("sounds")).await?,
        files: Files::new(data.join("images")),
        bus,
        config: RefCell::new(config),
        config_path,
        icons: data.join("icons"),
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
            app.clone().unmute_later();
            // The program may have moved, or another file manager may be there now.
            if desktop::sends_from_files() {
                app.log(desktop::set_send_from_files(true));
            }
            spawn_local(app.clone().listen_to_popups());
            spawn_local(app.clone().prune_hourly());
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
            Request::Messages { server, topic, search, limit, deleted, from, to, clock } => {
                let filter = Filter { server: &server, topic: &topic, search: &search, from, to, clock, deleted };
                let found = self.store.borrow().list(&filter, limit)?;
                let rules = &self.config.borrow().rules;
                let views: Vec<MessageView> = found.into_iter().map(|m| MessageView::new(m, rules)).collect();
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
            Request::Delete { server, topic, sequence } => {
                let deletion = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i64;
                self.store.borrow().delete(&server, &topic, sequence.as_deref(), deletion)?;
                match sequence {
                    Some(sequence) => self.popups.close(&server, &topic, &sequence).await,
                    None => self.popups.close_topic(&server, &topic).await,
                }
                self.refresh().await;
                return Ok(deletion.to_string());
            }
            Request::Restore { server, topic, sequence, deletion } => {
                self.store.borrow().restore(&server, &topic, sequence.as_deref(), deletion)?;
            }
            Request::Purge { server, topic, sequence } => {
                self.files.forget(&self.store.borrow().purge(&server, &topic, sequence.as_deref())?);
            }
            Request::File { server, topic, sequence, anywhere } => {
                let message = self.store.borrow().find(&server, &topic, &sequence)?.context("the message is gone")?;
                let file = message.attachment.context("the message has no file")?;
                let copy = self.files.get(&self.server(&server)?, &file, anywhere, u64::MAX).await?;
                return Ok(serde_json::to_string(&copy)?);
            }
            Request::SaveFile { server, topic, sequence, to } => {
                let message = self.store.borrow().find(&server, &topic, &sequence)?.context("the message is gone")?;
                let file = message.attachment.context("the message has no file")?;
                self.files.save(&self.server(&server)?, &file, to).await?;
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
            Request::SaveServer { server } => self.save_server(server)?,
            Request::SignIn { server } => {
                let pending = pending_login(&server.url);
                let secret = keyring::load(&pending).await;
                keyring::remove(&pending).await?;
                // Before anything goes to the server, this refuses a login over an open connection.
                self.config.borrow().clone().with_server(server.clone())?;
                let before = self.server(&server.url).ok();
                let (server, secret, account) = server::sign_in(server, secret?).await?;
                // A token that was made for this app is of no use anymore once it is replaced.
                let ours = before.filter(|old| old.auth == Auth::Token);
                if let Some(old) = ours
                    && keyring::load(&old.url).await.is_ok_and(|old| old != secret)
                {
                    server::sign_out(&old).await.ok();
                }
                keyring::store(&server.url, &secret).await?;
                self.save_server(server)?;
                self.update_connections();
                self.refresh().await;
                return Ok(serde_json::to_string(&account)?);
            }
            Request::SignOut { url } => {
                let server = self.server(&url)?;
                // Without a connection, the token stays on the server, but nobody has it.
                server::sign_out(&server).await.ok();
                self.save_server(Server { auth: Auth::None, username: None, allow_insecure_login: false, ..server })?;
                keyring::remove(&url).await?;
            }
            Request::Account { url } => {
                return Ok(serde_json::to_string(&server::account(&self.server(&url)?).await?)?);
            }
            Request::RemoveServer { url } => {
                let server = self.server(&url)?;
                self.change_config(|config| config.servers.retain(|s| s.url != url))?;
                for topic in &server.topics {
                    self.forget_icon(topic.icon_image.clone());
                    self.forget(&url, &topic.name).await?;
                }
                if server.auth != Auth::None {
                    server::sign_out(&server).await.ok();
                    keyring::remove(&url).await?;
                }
            }
            Request::SaveTopic { server, topic, was } => {
                let renamed = was.filter(|was| *was != topic.name);
                if renamed.is_some() && self.topic(&server, &topic.name).is_some() {
                    bail!("you already have the topic {}", topic.name);
                }
                self.server(&server)?;
                let (name, old_name) = (topic.name.clone(), renamed.as_ref().unwrap_or(&topic.name).clone());
                let old_icon = self.topic(&server, &old_name).and_then(|old| old.icon_image);
                let old_icon = old_icon.filter(|old| Some(old) != topic.icon_image.as_ref());
                self.change_config(|config| {
                    let Some(server) = config.servers.iter_mut().find(|s| s.url == server) else { return };
                    match server.topics.iter_mut().find(|t| t.name == old_name) {
                        Some(old) => *old = topic,
                        None => server.topics.push(topic),
                    }
                })?;
                self.forget_icon(old_icon);
                if renamed.is_some() {
                    // Nothing may arrive under the old name anymore.
                    self.disconnect(&server);
                    self.popups.close_topic(&server, &old_name).await;
                    self.store.borrow_mut().rename_topic(&server, &old_name, &name)?;
                }
                self.clone().unmute_later();
            }
            Request::RemoveTopic { server, topic } => {
                self.forget_icon(self.topic(&server, &topic).and_then(|topic| topic.icon_image));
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
            Request::SaveHistory { history } => {
                self.change_config(|config| config.history = history)?;
                self.prune()?;
            }
            Request::SaveQuiet { quiet } => self.change_config(|config| config.quiet = quiet)?,
            Request::SaveRules { rules } => self.change_config(|config| config.rules = rules)?,
            Request::SendFromFiles { on } => desktop::set_send_from_files(on)?,
            Request::PlaySound { sound } => self.popups.play(&sound).await?,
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
                .map(|t| TopicState {
                    topic: t.clone(),
                    quiet: t.is_muted(now()),
                    unread: store.unread(&s.url, &t.name).unwrap_or(0),
                })
                .collect(),
        });
        State {
            servers: servers.collect(),
            popups: config.popups.clone(),
            history: config.history.clone(),
            quiet: config.quiet.clone(),
            rules: config.rules.clone(),
            send_from_files: desktop::sends_from_files(),
            starts_at_login: desktop::starts_at_login(),
            deleted: store.count_deleted().unwrap_or(0),
        }
    }

    fn change_config(&self, change: impl FnOnce(&mut Config)) -> Result<()> {
        let mut config = self.config.borrow().clone();
        change(&mut config);
        config.save(&self.config_path)?;
        self.config.replace(config);
        Ok(())
    }

    /// Adds a server, or changes the one with the same address, but not its topics.
    fn save_server(&self, server: Server) -> Result<()> {
        let url = server.url.trim_end_matches('/').to_owned();
        let changed = self.config.borrow().clone().with_server(server)?;
        self.change_config(|config| *config = changed)?;
        // Also when nothing changed here, because the login may have.
        self.disconnect(&url);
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
                *topic = Topic::new(std::mem::take(&mut topic.name));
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

    /// Removes the picture of an icon, if it is one that the window made.
    fn forget_icon(&self, image: Option<PathBuf>) {
        if let Some(image) = image.filter(|image| image.parent() == Some(&self.icons)) {
            // It may be gone already.
            std::fs::remove_file(image).ok();
        }
    }

    async fn forget(&self, server: &str, topic: &str) -> Result<()> {
        self.popups.close_topic(server, topic).await;
        self.files.forget(&self.store.borrow_mut().forget_topic(server, topic)?);
        Ok(())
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
        if !p.test {
            self.store.borrow().mark_sent(&p.server, &p.topic, message.sequence())?;
        }
        self.refresh().await;
        Ok(message.time)
    }

    fn take_outgoing(&self, server: &str, is_it: impl Fn(&Publish) -> bool) -> Option<Publish> {
        let mut outgoing = self.outgoing.borrow_mut();
        let found = outgoing.iter().position(|o| o.server == server && is_it(o));
        found.map(|at| outgoing.remove(at))
    }

    fn origin(&self, server: &str, m: &Message) -> Result<Origin> {
        let outgoing = self.take_outgoing(server, |o| {
            o.topic == m.topic
                && o.title == m.title
                && match (&o.file, &o.attach, &m.attachment) {
                    (None, None, None) => o.message.trim_end() == m.message.trim_end(),
                    (Some(path), None, Some(file)) => server::file_name(path) == file.name,
                    (None, Some(link), Some(file)) => link.url == file.url,
                    _ => false,
                }
        });
        let store = self.store.borrow();
        match outgoing {
            Some(o) if o.test => return Ok(Origin::Test),
            Some(_) => store.mark_sent(server, &m.topic, m.sequence())?,
            None if !store.is_sent(server, &m.topic, m.sequence())? => return Ok(Origin::Elsewhere),
            None => {}
        }
        Ok(Origin::Here)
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

    /// What a rule says about popups for a message, if there is one.
    fn ruling(&self, server: &str, m: &Message) -> Option<Effect> {
        let config = self.config.borrow();
        let rule = config.rules.iter().find(|rule| rule.effect != Effect::Highlight && rule.fits(server, m));
        rule.map(|rule| rule.effect)
    }

    /// Whether quiet hours are over a message right now.
    fn is_quiet_time(&self, m: &Message) -> bool {
        let minute = self.store.borrow().minute_of_day(now()).unwrap_or(0);
        self.config.borrow().quiet.holds(minute, m.priority())
    }

    /// Stores a message. Returns whether it should be shown.
    async fn record(self: &Rc<Self>, server: &str, m: &Message, first_fetch: bool) -> Result<bool> {
        // A server must not be able to write into topics that were never subscribed to.
        let Some(topic) = self.topic(server, &m.topic) else {
            return Ok(false);
        };
        let origin = self.origin(server, m)?;
        let quiet = first_fetch || origin == Origin::Here || self.is_on_screen(server, &m.topic).await;
        if m.event == Event::MessageDelete
            && let Some(url) = self.store.borrow().file(server, &m.topic, m.sequence())?
        {
            self.files.forget(&[(server.to_owned(), url)]);
        }
        let ruling = self.ruling(server, m);
        let change = self.store.borrow_mut().apply(server, m, !quiet && ruling != Some(Effect::Mute))?;
        match change {
            Change::Nothing => Ok(false),
            Change::Cleared | Change::Deleted => {
                self.popups.close(server, &m.topic, m.sequence()).await;
                Ok(false)
            }
            Change::New | Change::Updated => {
                if !first_fetch {
                    self.keep_file(server, m);
                }
                let least = topic.min_priority.max(self.config.borrow().popups.min_priority);
                let held = !self.config.borrow().quiet.silent && self.is_quiet_time(m);
                let wanted = match ruling {
                    Some(Effect::Always) => true,
                    Some(_) => false,
                    None => !topic.is_muted(now()) && m.priority() >= least && !held,
                };
                Ok(wanted && !quiet && !self.is_paused() || origin == Origin::Test)
            }
        }
    }

    /// Servers delete attachments after a while, so what can be shown is fetched as soon as it is known.
    fn keep_file(self: &Rc<Self>, server: &str, m: &Message) {
        let Some(file) = m.attachment.clone().filter(|file| file.media().is_some()) else { return };
        let Ok(server) = self.server(server) else { return };
        if file.on_server(&server.url).is_some() {
            let app = self.clone();
            // Without it, the window tries again and shows the reason.
            spawn_local(async move { app.files.get(&server, &file, false, MAX_UNASKED).await.ok() });
        }
    }

    /// Handles a live message.
    pub async fn receive(self: &Rc<Self>, server: &str, m: &Message) -> Result<()> {
        if !matches!(m.event, Event::Message | Event::MessageClear | Event::MessageDelete) {
            return Ok(());
        }
        if self.record(server, m, false).await? {
            // A broken notification service must not end the connection.
            self.log(self.show(server, m).await);
        }
        self.refresh().await;
        Ok(())
    }

    async fn show(&self, server: &str, m: &Message) -> Result<()> {
        let topic = self.topic(server, &m.topic).unwrap_or_else(|| Topic::new(&m.topic));
        let silent = self.is_quiet_time(m) && self.ruling(server, m) != Some(Effect::Always);
        self.popups.show(server, m, &topic, silent).await.context("cannot show a popup")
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
                self.log(self.show(server, m).await);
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

    fn prune(&self) -> Result<()> {
        let history = self.config.borrow().history.clone();
        let files = self.store.borrow().prune(now(), history.seconds(), history.deleted_seconds())?;
        self.files.forget(&files);
        self.files.tidy();
        Ok(())
    }

    async fn prune_hourly(self: Rc<Self>) {
        loop {
            self.log(self.prune());
            tokio::time::sleep(Duration::from_secs(60 * 60)).await;
            self.refresh().await;
        }
    }

    /// Shows that a topic is no longer muted once its time is over.
    fn unmute_later(self: Rc<Self>) {
        let ends: Vec<i64> = (self.config.borrow().servers.iter())
            .flat_map(|s| s.topics.iter().map(|t| t.muted_until))
            .filter(|end| *end > now())
            .collect();
        for end in ends {
            let app = self.clone();
            spawn_local(async move {
                tokio::time::sleep(Duration::from_secs((end - now()).max(0) as u64 + 1)).await;
                app.refresh().await;
            });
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
