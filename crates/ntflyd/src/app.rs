//! Ties the connections, the history, the popups and the tray together.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use ntfly_core::{
    api::{
        self, Found, LockState, LogState, MessageView, Publish, Request, ServerState, State, TopicState, UpdateState,
        pending_login,
    },
    codes,
    config::{Auth, Config, Effect, Rule, Server, Topic, minutes},
    keyring,
    lock::Lock,
    log,
    message::{Action, Event, Media, Message, is_safe_link},
    store::{Change, Filter, Plan, Store},
    transfer::Export,
};
use tokio::{
    sync::{Notify, mpsc},
    task::{AbortHandle, JoinHandle, LocalSet, spawn_local},
    time::Instant,
};

use crate::{
    again,
    bus::{self, Bus},
    carry::{Carrier, aside, create},
    clipboard, desktop,
    files::{Files, MAX_UNASKED},
    mark,
    notifier::Notifier,
    outside::{self, Reach},
    popup::{self, COPY, MISSED, OFFLINE, OPEN_KEY, PIN, Popups, REFUSED, SILENCE, SNOOZE, Shown, UPDATE},
    server,
    tray::{Command, Overview, TopicLine, Tray},
    updates::{self, Updates},
};

const PAUSE: Duration = Duration::from_secs(60 * 60);
/// How long nothing must happen before memory is handed back.
const REST: Duration = Duration::from_secs(5);
/// When it is morning for a message that is to come back then.
const MORNING: u16 = 8 * 60;
/// How long messages may take to arrive after the computer wakes up or the service starts. Before that,
/// no topic counts as silent.
const CATCH_UP: i64 = 2 * 60;
/// How long a popup waits for the picture of its message.
const PICTURE_WAIT: Duration = Duration::from_secs(4);
/// More missed messages than this in one topic become a single popup.
const MAX_MISSED_POPUPS: usize = 5;

/// A connection that is gone for less than this is not worth showing in the tray.
const BRIEFLY: Duration = Duration::from_secs(30);
/// How long ntfy servers keep messages unless their owner changes it, in seconds.
const USUAL_CACHE: i64 = 12 * 60 * 60;
/// After this many crashes in a row, the user should know.
const MANY_CRASHES: u32 = 3;

/// Since when a server cannot be reached, and whether the user was told.
struct Lost {
    since: Instant,
    told: bool,
}

/// How often to look for a new version of Ntfly.
const UPDATE_CHECK: i64 = 24 * 60 * 60;
/// How long that waits after the start, when there is enough to do.
const UPDATE_WAIT: Duration = Duration::from_secs(5 * 60);

/// Where a message that arrives was sent from.
#[derive(PartialEq, Eq)]
enum Origin {
    Elsewhere,
    Here,
    /// The user sent it to see its popup.
    Test,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub enum Status {
    Online,
    Offline(String),
}

pub struct App {
    bus: Bus,
    config: RefCell<Config>,
    config_path: PathBuf,
    /// Where the window keeps pictures of topic icons.
    icons: PathBuf,
    /// Where we keep sounds that came with an import.
    sounds: PathBuf,
    /// Where we keep the pictures for popups of highlighted messages.
    marks: PathBuf,
    store: RefCell<Store>,
    popups: Popups,
    files: Files,
    /// Brings messages into exported files and out of them.
    carrier: Carrier,
    /// The PIN of locked topics, and whether it was entered.
    lock: Lock,
    updates: Updates,
    tray: Option<Tray>,
    /// The running connections by server address, with the settings they were made with.
    connections: RefCell<HashMap<String, (Server, AbortHandle)>>,
    problems: RefCell<HashMap<String, String>>,
    lost: RefCell<HashMap<String, Lost>>,
    /// Fires when a connection was lost, see [`App::watch_connections`].
    dropped: Notify,
    /// The topics of each server that the user may not read.
    refused: RefCell<HashMap<String, HashSet<String>>>,
    /// When each server last gave a sign of life. It is written down now and then.
    contacts: RefCell<HashMap<String, Rc<Cell<i64>>>>,
    paused_until: Cell<Option<Instant>>,
    /// Messages being sent right now. They come back through the live stream, often first.
    outgoing: RefCell<Vec<Publish>>,
    /// The topic on screen in the window.
    viewing: RefCell<Option<(String, String)>>,
    /// Fires when there is something new to wait for, see [`App::keep_time`].
    planned: Notify,
    /// Fires when something was done, see [`App::rest`].
    busy: Notify,
    /// Fires when the computer wakes up, because connections rarely survive that.
    pub resumed: Notify,
}

pub async fn run(config_path: PathBuf, data: &Path, crashes: u32) -> Result<()> {
    let (requests, mut asked) = mpsc::unbounded_channel();
    // First of all, because only the one service that runs may touch the files.
    let bus = bus::start(requests).await?;
    let (config, rescued) = Config::rescue(&config_path, now());
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    log::prepare("service", data, format!("Ntfly {} on {} {desktop}", ntfly_core::VERSION, std::env::consts::OS));
    log::follow(&config);
    if crashes > 0 {
        log::note("started again after a crash");
    }
    let history = data.join("history.db");
    let (store, renewed) =
        Store::rescue(&history, now()).with_context(|| format!("cannot open {}", history.display()))?;
    let pin = data.join("pin.json");
    let lock = Lock::load(&pin).or_else(|e| {
        // Messages must still come. Locked topics stay locked until there is a new PIN.
        report(&e);
        std::fs::rename(&pin, pin.with_extension("damaged"))?;
        Lock::load(&pin)
    })?;
    let (commands, mut inbox) = mpsc::unbounded_channel();
    let tray = match Tray::start(&bus, commands).await {
        Ok(tray) => Some(tray),
        Err(e) => {
            report(&e.context("running without a tray icon"));
            None
        }
    };
    let app = Rc::new(App {
        popups: Popups::new(Notifier::new(&bus).await?, config.popups.clone(), data.join("sounds")),
        files: Files::new(data.join("images")),
        carrier: Carrier { history, images: data.join("images") },
        lock,
        bus,
        config: RefCell::new(config),
        config_path,
        icons: data.join("icons"),
        updates: Updates::load(data.join("updates.json")),
        sounds: data.join("sounds").join("imported"),
        marks: data.join("highlights"),
        store: RefCell::new(store),
        tray,
        connections: RefCell::default(),
        problems: RefCell::default(),
        lost: RefCell::default(),
        dropped: Notify::new(),
        refused: RefCell::default(),
        contacts: RefCell::default(),
        paused_until: Cell::new(None),
        outgoing: RefCell::default(),
        viewing: RefCell::default(),
        planned: Notify::new(),
        busy: Notify::new(),
        resumed: Notify::new(),
    });

    let mut end = std::pin::pin!(desktop::told_to_end());
    LocalSet::new()
        .run_until(async {
            app.update_connections();
            app.refresh().await;
            app.clone().unmute_later();
            // The program may have moved, or another file manager may be there now.
            if desktop::sends_from_files() {
                app.log(desktop::set_send_from_files(true));
            }
            #[cfg(unix)]
            if ntfly_core::programs::image().is_some() && desktop::starts_at_login() {
                app.log(desktop::set_start_at_login(&app.bus, true).await);
            }
            spawn_local(app.clone().listen_to_popups());
            spawn_local(app.clone().prune_hourly());
            spawn_local(app.clone().watch_sleep());
            spawn_local(app.clone().look_for_updates());
            spawn_local(app.clone().keep_time());
            spawn_local(app.clone().rest());
            spawn_local(app.clone().watch_connections());
            let crashing = (crashes >= MANY_CRASHES)
                .then(|| format!("It has crashed {crashes} times in a row, and alerts may have been missed."));
            let problems = [
                ("Ntfly had a problem with its settings", rescued),
                ("Ntfly had a problem with its history", renewed),
                ("Ntfly keeps crashing", crashing),
            ];
            spawn_local(app.clone().tell_problems(problems));
            spawn_local(async {
                tokio::time::sleep(again::CALM).await;
                again::forget();
            });
            loop {
                tokio::select! {
                    command = inbox.recv() => match command {
                        Some(Command::Open { token }) => {
                            app.log(bus::open_window(&app.bus, None, "", token.as_deref()).await);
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
                    () = &mut end => break,
                    () = bus::closed(&app.bus) => {
                        // At the end of the session, the new start finds no desktop and ends at once.
                        eprintln!("ntflyd: the connection to the desktop is gone");
                        log::note("the connection to the desktop is gone");
                        app.save_contacts();
                        again::start();
                        break;
                    }
                }
            }
        })
        .await;
    app.save_contacts();
    if let Some(tray) = &app.tray {
        tray.shutdown().await;
    }
    log::note("stopped");
    Ok(())
}

impl App {
    fn log<T>(&self, result: Result<T>) {
        if let Err(e) = result {
            report(&e);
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

    /// Whether a topic's messages must not be read now, because the PIN was not entered.
    fn is_closed(&self, server: &str, topic: &str) -> bool {
        !self.lock.is_open() && self.topic(server, topic).is_some_and(|t| t.locked)
    }

    fn locked_topics(&self) -> Vec<(String, String)> {
        let config = self.config.borrow();
        let topics = config.servers.iter().flat_map(|s| s.topics.iter().map(move |t| (s, t)));
        topics.filter(|(_, t)| t.locked).map(|(s, t)| (s.url.clone(), t.name.clone())).collect()
    }

    /// The topics that must be left out of everything that shows several.
    fn closed_topics(&self) -> Vec<(String, String)> {
        if self.lock.is_open() { Vec::new() } else { self.locked_topics() }
    }

    /// Refuses what would show or change something of a locked topic. It names every request, so that
    /// nobody forgets to think of this when there is a new one.
    fn guard(&self, request: &Request) -> Result<()> {
        let closed = match request {
            Request::Messages { server, topic, .. }
            | Request::Pin { server, topic, .. }
            | Request::Snooze { server, topic, .. }
            | Request::Delete { server, topic, .. }
            | Request::Restore { server, topic, .. }
            | Request::Purge { server, topic, .. }
            | Request::File { server, topic, .. }
            | Request::SaveFile { server, topic, .. }
            | Request::Act { server, topic, .. }
            | Request::RemoveTopic { server, topic } => self.is_closed(server, topic),
            Request::SaveTopic { server, topic, was } => {
                self.is_closed(server, &topic.name) || was.as_ref().is_some_and(|was| self.is_closed(server, was))
            }
            Request::RemoveServer { url } => self.closed_topics().iter().any(|(server, _)| server == url),
            // An import can change locked topics and the lock itself.
            Request::SaveLock { .. } | Request::Import { .. } => self.lock.has_pin() && !self.lock.is_open(),
            // These leave out what is locked, or tell nothing of it.
            Request::State
            | Request::Find { .. }
            | Request::Show { .. }
            | Request::Publish(_)
            | Request::MarkRead { .. }
            | Request::Viewing { .. }
            | Request::SaveServer { .. }
            | Request::SignIn { .. }
            | Request::SignOut { .. }
            | Request::Account { .. }
            | Request::Limits { .. }
            | Request::OrderTopics { .. }
            | Request::SavePopups { .. }
            | Request::SaveHistory { .. }
            | Request::SaveQuiet { .. }
            | Request::SaveRules { .. }
            | Request::SaveCodes { .. }
            | Request::SendFromFiles { .. }
            | Request::PlaySound { .. }
            | Request::StartAtLogin { .. }
            | Request::Export { .. }
            | Request::MeasureExport { .. }
            | Request::PreviewImport { .. }
            | Request::SaveUpdates { .. }
            | Request::CheckForUpdates
            | Request::SaveLog { .. }
            | Request::DeleteLog
            | Request::Quit => false,
            // These check the PIN themselves, or need none.
            Request::SetPin { .. }
            | Request::RemovePin { .. }
            | Request::ResetPin
            | Request::Unlock { .. }
            | Request::StayUnlocked
            | Request::Lock => false,
        };
        if closed {
            bail!("Locked. Enter your PIN first.");
        }
        Ok(())
    }

    /// Tells the window once locked topics are closed again.
    fn close_later(self: Rc<Self>) {
        spawn_local(async move {
            while let Some(left) = self.lock.left() {
                tokio::time::sleep(left).await;
            }
            self.refresh().await;
        });
    }

    async fn handle(self: Rc<Self>, request: Request) -> Result<String> {
        // Many servers tell no limits, and the window asks again and again.
        let name = (!matches!(request, Request::Limits { .. })).then(|| request.name());
        let result = self.follow(request).await;
        if let (Err(e), Some(name)) = (&result, name) {
            log::problem(&format!("the window asked for {name}"), format!("{e:#}"));
        }
        result
    }

    async fn follow(self: Rc<Self>, request: Request) -> Result<String> {
        self.busy.notify_one();
        self.guard(&request)?;
        match request {
            Request::State => return Ok(serde_json::to_string(&self.state())?),
            Request::Messages { server, topic, search, limit, deleted, from, to, clock, pinned } => {
                let without = &self.closed_topics();
                let (server, topic, search) = (&server, &topic, &search);
                let filter = Filter { server, topic, search, from, to, clock, deleted, pinned, without };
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
                self.files.forget(&self.store.borrow().purge(
                    &server,
                    &topic,
                    sequence.as_deref(),
                    &self.closed_topics(),
                )?);
            }
            Request::File { server, topic, sequence, anywhere, asked } => {
                let message = self.store.borrow().find(&server, &topic, &sequence)?.context("the message is gone")?;
                let file = message.attachment.context("the message has no file")?;
                let reach = match anywhere {
                    false => Reach::Server,
                    true if asked || self.topic(&server, &topic).is_some_and(|t| t.always_pictures) => Reach::Anywhere,
                    true => Reach::Internet,
                };
                let copy = self.files.get(&self.server(&server)?, &file, reach, u64::MAX).await?;
                return Ok(serde_json::to_string(&copy)?);
            }
            Request::Find { search, limit } => {
                let store = self.store.borrow();
                let found = store
                    .list(&Filter { search: &search, without: &self.closed_topics(), ..Filter::default() }, limit)?;
                let found = found.into_iter().map(|stored| {
                    let (server, m) = (stored.server, stored.message);
                    let about = format!("{}, {}", self.label(&server, &m.topic), store.moment(m.time)?);
                    Ok(Found { server, title: api::brief(&m), about, topic: m.topic })
                });
                return Ok(serde_json::to_string(&found.collect::<Result<Vec<_>>>()?)?);
            }
            Request::Show { server, topic, search, token } => {
                let token = Some(token.as_str()).filter(|token| !token.is_empty());
                bus::open_window(&self.bus, Some((&server, &topic)), &search, token).await?;
            }
            Request::Pin { server, topic, sequence, on } => self.store.borrow().pin(&server, &topic, &sequence, on)?,
            Request::Snooze { server, topic, sequence, until } => {
                self.store.borrow().plan(&server, &topic, &sequence, Plan::Remind, until)?;
                if until.is_some() {
                    self.popups.close(&server, &topic, &sequence).await;
                }
                self.planned.notify_one();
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
                let at = at.filter(|(server, topic)| !self.is_closed(server, topic));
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
                let config = self.config.borrow().clone().with_server(server.clone())?;
                // So that its name stays out of the log if it does not answer.
                log::follow(&config);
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
            Request::Limits { url } => {
                return Ok(serde_json::to_string(&server::limits(&self.server(&url)?).await?)?);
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
                if topic.locked && !self.lock.has_pin() {
                    bail!("choose a PIN first");
                }
                let hides = (topic.hides_text(), topic.locked);
                let (name, old_name) = (topic.name.clone(), renamed.as_ref().unwrap_or(&topic.name).clone());
                let hid = self.topic(&server, &old_name).map_or((false, false), |old| (old.hides_text(), old.locked));
                let was_expected = self.topic(&server, &old_name).map(|old| (old.silence_after, old.silence_by));
                let expected_anew = was_expected != Some((topic.silence_after, topic.silence_by.clone()));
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
                if hides.0 && !hid.0 || hides.1 && !hid.1 {
                    // Those that are on screen may still tell what a message says, or show its picture.
                    self.popups.close_topic(&server, &old_name).await;
                }
                if renamed.is_some() {
                    // Nothing may arrive under the old name anymore.
                    self.disconnect(&server);
                    self.popups.close_topic(&server, &old_name).await;
                    self.store.borrow_mut().rename_topic(&server, &old_name, &name)?;
                }
                self.clone().unmute_later();
                if expected_anew {
                    self.expect(&server, &name)?;
                }
            }
            Request::OrderTopics { server, topics } => {
                self.server(&server)?;
                self.change_config(|config| {
                    config.servers.iter_mut().filter(|s| s.url == server).for_each(|s| s.order_topics(&topics));
                })?;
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
                self.dropped.notify_one();
            }
            Request::SaveHistory { history } => {
                self.change_config(|config| config.history = history)?;
                self.prune()?;
            }
            Request::SaveQuiet { quiet } => self.change_config(|config| config.quiet = quiet)?,
            Request::SaveCodes { codes } => {
                // What the user was told would go still goes, unless nothing should anymore.
                if codes.delete_after == 0 {
                    self.store.borrow().drop_plans(Plan::Delete)?;
                }
                self.change_config(|config| config.codes = codes)?;
            }
            Request::SaveLock { lock } => self.change_config(|config| config.lock = lock)?,
            Request::SetPin { salt, proof, old } => {
                self.lock.set(salt, proof, old.as_deref(), now())?;
                self.clone().close_later();
            }
            Request::Unlock { proof } => {
                self.lock.open(&proof, now())?;
                self.clone().close_later();
            }
            Request::StayUnlocked => {
                self.lock.stay();
                return Ok("null".into());
            }
            Request::Lock => self.lock.close(),
            Request::RemovePin { proof } => {
                self.lock.check(&proof, now())?;
                self.unlock_for_good()?;
            }
            Request::ResetPin => {
                for (server, topic) in self.locked_topics() {
                    self.files.forget(&self.store.borrow().clear_topic(&server, &topic)?);
                    self.popups.close_topic(&server, &topic).await;
                }
                self.unlock_for_good()?;
            }
            Request::SaveRules { rules } => self.change_config(|config| config.rules = rules)?,
            Request::SendFromFiles { on } => desktop::set_send_from_files(on)?,
            Request::PlaySound { sound } => self.popups.play(&sound).await?,
            Request::StartAtLogin { on } => desktop::set_start_at_login(&self.bus, on).await?,
            Request::Export { to, window, messages, attachments } => {
                let (export, left_out) = Export::new(&self.config.borrow(), window, now());
                // Locked topics stay out of it even while they are open.
                let (carrier, without) = (self.carrier.clone(), self.locked_topics());
                aside(move || match messages {
                    true => carrier.export(export, &to, &without, attachments),
                    false => create(&to, |out| export.write(out)),
                })
                .await?;
                self.busy.notify_one();
                return Ok(serde_json::to_string(&left_out)?);
            }
            Request::MeasureExport { window } => {
                let (export, _) = Export::new(&self.config.borrow(), window, now());
                let (carrier, without) = (self.carrier.clone(), self.locked_topics());
                let size = aside(move || carrier.measure(export, &without)).await?;
                self.busy.notify_one();
                return Ok(serde_json::to_string(&size)?);
            }
            Request::PreviewImport { from } => {
                let (carrier, here) = (self.carrier.clone(), self.config.borrow().clone());
                let preview = aside(move || carrier.preview(&from, &here, now())).await?;
                self.busy.notify_one();
                return Ok(serde_json::to_string(&preview)?);
            }
            Request::Import { from, topics, settings, messages } => {
                let file = from.clone();
                let export = aside(move || Export::read(&file, &mut |_| Ok(()))).await?;
                // The PIN may have been needed again while the file was read.
                self.guard(&Request::Import { from: from.clone(), topics, settings, messages })?;
                self.import(&export, topics, settings).await?;
                let mut missing = None;
                if messages {
                    let (carrier, here) = (self.carrier.clone(), self.config.borrow().clone());
                    // The settings are here by now, so this is no failure of the whole.
                    missing = aside(move || carrier.import(&from, &here, now())).await.err().map(|e| format!("{e:#}"));
                }
                self.clone().unmute_later();
                self.update_connections();
                self.refresh().await;
                return Ok(serde_json::to_string(&missing)?);
            }
            Request::SaveUpdates { check } => self.change_config(|config| config.updates.check = check)?,
            Request::CheckForUpdates => {
                self.updates.check(now()).await?;
                // The user sees the answer in the window.
                if let Some(version) = self.updates.news() {
                    self.updates.set_announced(&version)?;
                }
            }
            Request::SaveLog { on } => self.change_config(|config| config.log.on = on)?,
            Request::DeleteLog => log::delete().context("cannot delete the log")?,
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
                    silent_since: (store.heard(&s.url, &t.name).ok().flatten())
                        .filter(|(_, warned)| t.warns_of_silence() && *warned > 0)
                        .map(|(time, _)| time),
                    closed: t.locked && !self.lock.is_open(),
                    refused: self.refused.borrow().get(&s.url).is_some_and(|topics| topics.contains(&t.name)),
                })
                .collect(),
        });
        State {
            version: ntfly_core::VERSION,
            servers: servers.collect(),
            popups: config.popups.clone(),
            history: config.history.clone(),
            quiet: config.quiet.clone(),
            codes: config.codes.clone(),
            rules: config.rules.clone(),
            lock: LockState {
                settings: config.lock.clone(),
                pin: self.lock.has_pin(),
                salt: self.lock.salt(),
                open: self.lock.is_open(),
            },
            updates: UpdateState {
                check: config.updates.check,
                latest: self.updates.latest(),
                checked: self.updates.checked(),
            },
            log: LogState { on: config.log.on, file: log::file() },
            send_from_files: desktop::sends_from_files(),
            starts_at_login: desktop::starts_at_login(),
            deleted: store.count_deleted(&self.closed_topics()).unwrap_or(0),
            data: desktop::data_dir().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }

    async fn import(&self, export: &Export, topics: bool, settings: bool) -> Result<()> {
        let before = self.config.borrow().clone();
        let config = export.merge(&before, topics, settings, &self.icons, &self.sounds)?;
        let all = |config: &Config| -> Vec<(String, Topic)> {
            let topics = config.servers.iter().flat_map(|s| s.topics.iter().map(move |t| (s.url.clone(), t.clone())));
            topics.collect()
        };
        let (old, new) = (all(&before), all(&config));
        let result = if new.iter().any(|(_, t)| t.locked) && !self.lock.has_pin() {
            Err(anyhow::anyhow!("choose a PIN first"))
        } else {
            self.change_config(|now| *now = config.clone())
        };
        // Of the pictures from before and those from the file, only one of each topic is needed.
        let (unused, used) = if result.is_ok() { (&old, &new) } else { (&new, &old) };
        for (_, topic) in unused {
            if !used.iter().any(|(_, t)| t.icon_image == topic.icon_image) {
                self.forget_icon(topic.icon_image.clone());
            }
        }
        result?;
        self.popups.options.replace(config.popups);
        if config.codes.delete_after == 0 {
            self.store.borrow().drop_plans(Plan::Delete)?;
        }
        self.prune()?;
        for (server, topic) in &new {
            let was = old.iter().find(|(s, t)| s == server && t.name == topic.name).map(|(_, t)| t);
            if was.is_some_and(|was| !was.hides_text() && topic.hides_text()) {
                self.popups.close_topic(server, &topic.name).await;
            }
            let expected = was.map(|was| (was.silence_after, &was.silence_by));
            if expected != Some((topic.silence_after, &topic.silence_by)) {
                self.expect(server, &topic.name)?;
            }
        }
        Ok(())
    }

    /// Locks no topic anymore, and forgets the PIN.
    fn unlock_for_good(&self) -> Result<()> {
        self.change_config(|config| {
            for topic in config.servers.iter_mut().flat_map(|s| &mut s.topics) {
                (topic.locked, topic.locked_popup_text) = (false, false);
            }
        })?;
        self.lock.forget()
    }

    fn change_config(&self, change: impl FnOnce(&mut Config)) -> Result<()> {
        let mut config = self.config.borrow().clone();
        change(&mut config);
        config.save(&self.config_path)?;
        log::follow(&config);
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
        self.lost.borrow_mut().remove(url);
        self.refused.borrow_mut().remove(url);
        self.save_contact(url);
    }

    /// Starts, restarts and stops connections, so that they match the configuration.
    fn update_connections(self: &Rc<Self>) {
        // Muting a topic or moving it in the list is no reason to reconnect.
        let relevant = |server: &Server| {
            let mut server = server.clone();
            for topic in &mut server.topics {
                *topic = Topic::new(std::mem::take(&mut topic.name));
            }
            server.topics.sort_by(|a, b| a.name.cmp(&b.name));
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
        // Without topics, nothing can be missed until there is one again.
        let needed = |url: &String| wanted.iter().any(|server| server.url == *url);
        for url in self.contacts.borrow_mut().extract_if(|url, _| !needed(url)).map(|(url, _)| url) {
            self.log(self.store.borrow().forget_contact(&url));
        }
        for server in wanted {
            if !self.connections.borrow().contains_key(&server.url) {
                // It counts as not connected until it answers.
                self.problems.borrow_mut().insert(server.url.clone(), "connecting".into());
                self.lose(&server.url);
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
        viewing && !self.is_closed(server, topic) && bus::window_is_open(&self.bus).await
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
        config.rules.iter().filter(|rule| rule.fits(server, m)).find_map(Rule::ruling)
    }

    /// Whether popups of this priority are held back at this time.
    fn is_quiet_time(&self, priority: u8) -> bool {
        let (store, now) = (self.store.borrow(), now());
        let (day, minute) = (store.weekday(now).unwrap_or(0), store.minute_of_day(now).unwrap_or(0));
        self.config.borrow().quiet.holds(day, minute, priority)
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
                    self.plan_deletion(server, m)?;
                }
                if origin == Origin::Elsewhere && topic.warns_of_silence() {
                    self.store.borrow().set_heard(server, &m.topic, m.time.min(now()))?;
                    self.popups.close(server, &m.topic, SILENCE).await;
                    self.planned.notify_one();
                }
                let least = topic.min_priority.max(self.config.borrow().popups.min_priority);
                let held = !self.config.borrow().quiet.silent && self.is_quiet_time(m.priority());
                let wanted = match ruling {
                    Some(Effect::Always) => true,
                    Some(_) => false,
                    None => !topic.is_muted(now()) && m.priority() >= least && !held,
                };
                let show = wanted && !quiet && !self.is_paused() || origin == Origin::Test;
                let why = match ruling {
                    _ if show => "showing a popup",
                    _ if first_fetch => "no popup: it is older than the topic here",
                    _ if origin == Origin::Here => "no popup: it was sent from here",
                    _ if quiet => "no popup: its topic is on screen",
                    Some(Effect::Always) => "no popup: popups are paused",
                    Some(_) => "no popup: a rule says so",
                    None if topic.is_muted(now()) => "no popup: its topic is muted",
                    None if m.priority() < least => "no popup: its priority is too low",
                    None if held => "no popup: it is a quiet hour",
                    None => "no popup: popups are paused",
                };
                let place = log::place(server, &m.topic);
                let file = if m.attachment.is_some() { " with a file" } else { "" };
                log::note(format!("message in {place}, priority {}{file}, {why}", m.priority()));
                Ok(show)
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
            spawn_local(async move { app.files.get(&server, &file, Reach::Server, MAX_UNASKED).await.ok() });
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

    async fn show(self: &Rc<Self>, server: &str, m: &Message) -> Result<()> {
        let silent = self.is_quiet_time(m.priority()) && self.ruling(server, m) != Some(Effect::Always);
        self.show_with_picture(server, m, silent).await
    }

    /// Shows a popup, which waits a moment for the picture if the message has one. The connection
    /// does not wait with it.
    async fn show_with_picture(self: &Rc<Self>, server: &str, m: &Message, silent: bool) -> Result<()> {
        // One that waits is out of date now.
        self.popups.stop(server, &m.topic, Some(m.sequence()));
        let Some(picture) = self.picture(server, m) else { return self.popup(server, m, None, silent).await };
        let (app, server_, m_) = (self.clone(), server.to_owned(), m.clone());
        let task = spawn_local(async move {
            // After that, the picture still arrives for the window.
            let picture = tokio::time::timeout(PICTURE_WAIT, picture).await.ok().and_then(Result::ok).flatten();
            app.popups.arrived(&server_, &m_);
            app.log(app.popup(&server_, &m_, picture.as_deref(), silent).await);
            app.busy.notify_one();
        });
        self.popups.wait(server, m, task.abort_handle());
        Ok(())
    }

    /// Fetches the picture that came with a message, if its popup may show it.
    fn picture(self: &Rc<Self>, server: &str, m: &Message) -> Option<JoinHandle<Option<PathBuf>>> {
        let file = m.attachment.clone().filter(|file| file.media() == Some(Media::Image) && !file.is_from_giphy())?;
        let (server, topic) = (self.server(server).ok()?, self.topic(server, &m.topic)?);
        let reach = {
            let options = &self.config.borrow().popups;
            if !options.shows_picture(&topic) {
                return None;
            }
            match file.on_server(&server.url) {
                Some(_) => Reach::Server,
                None if topic.always_pictures => Reach::Anywhere,
                None if options.elsewhere => Reach::Internet,
                None => return None,
            }
        };
        let app = self.clone();
        // Without the picture, the popup names the file.
        let fetch = async move { app.files.get(&server, &file, reach, MAX_UNASKED).await.ok().map(|copy| copy.path) };
        Some(spawn_local(fetch))
    }

    async fn popup(&self, server: &str, m: &Message, picture: Option<&Path>, silent: bool) -> Result<()> {
        let topic = self.topic(server, &m.topic).unwrap_or_else(|| Topic::new(&m.topic));
        let topic = self.ruled(topic, server, m);
        let offer_code = self.config.borrow().codes.copy;
        self.popups.show(server, m, &topic, picture, silent, offer_code).await.context("cannot show a popup")
    }

    /// The topic with what the rules change for the popup of a message: whether it stays on screen,
    /// and its picture.
    fn ruled(&self, mut topic: Topic, server: &str, m: &Message) -> Topic {
        if self.config.borrow().rules.iter().any(|rule| rule.keeps_popup() && rule.fits(server, m)) {
            topic.stay_priority = Some(1);
        }
        // The colour would tell that a locked message holds certain words.
        if topic.hides_text() {
            return topic;
        }
        let picture = api::highlight(&self.config.borrow().rules, server, m).map(|c| mark::picture(&self.marks, c));
        match picture {
            Some(Ok(picture)) => topic.icon_image = Some(picture),
            // The popup matters more than its colour.
            Some(Err(e)) => report(&e),
            None => {}
        }
        topic
    }

    /// Messages with a login code are of no use after some minutes, if the user says so.
    fn plan_deletion(&self, server: &str, m: &Message) -> Result<()> {
        let minutes = i64::from(self.config.borrow().codes.delete_after);
        if minutes > 0 && codes::find(&m.title, &m.message).is_some() {
            let time = now() + minutes * 60;
            self.store.borrow().plan(server, &m.topic, m.sequence(), Plan::Delete, Some(time))?;
            self.planned.notify_one();
        }
        Ok(())
    }

    /// Starts to wait for messages of a topic, after the user has changed when one should come.
    fn expect(&self, server: &str, topic: &str) -> Result<()> {
        let Some(topic) = self.topic(server, topic).filter(Topic::warns_of_silence) else { return Ok(()) };
        let store = self.store.borrow();
        // What is missing already is no news.
        let latest = store.last_heard(server, &topic.name)?.unwrap_or(0);
        let start = if topic.silence_after > 0 {
            if latest + i64::from(topic.silence_after) * 60 > now() { latest } else { now() }
        } else {
            latest.max(now() - 24 * 60 * 60)
        };
        store.set_heard(server, &topic.name, start)?;
        self.planned.notify_one();
        Ok(())
    }

    /// When the user should be warned that a topic is silent, and since when it is.
    fn silence(&self, server: &str, topic: &Topic) -> Result<Option<(i64, i64)>> {
        let store = self.store.borrow();
        let Some((heard, warned)) = store.heard(server, &topic.name)?.filter(|_| topic.warns_of_silence()) else {
            return Ok(None);
        };
        let at = match minutes(&topic.silence_by) {
            _ if topic.silence_after > 0 => (warned == 0).then_some(heard + i64::from(topic.silence_after) * 60),
            // The first of these times after a message is fine. Once warned, the user hears of it every day.
            Some(minute) if warned == 0 => Some(store.next_clock(heard, minute, 1)?),
            Some(minute) => Some(store.next_clock(warned, minute, 0)?),
            None => None,
        };
        Ok(at.map(|at| (at, heard)))
    }

    /// Does what is planned for a certain time. It costs nothing while nothing is planned.
    async fn keep_time(self: Rc<Self>) {
        // Added by hand to the configuration, perhaps.
        let servers = self.config.borrow().servers.clone();
        for server in servers {
            for topic in server.topics.iter().filter(|t| t.warns_of_silence()) {
                if self.store.borrow().heard(&server.url, &topic.name).is_ok_and(|heard| heard.is_none()) {
                    self.log(self.expect(&server.url, &topic.name));
                }
            }
        }
        let mut last = now();
        let mut caught_up = last + CATCH_UP;
        loop {
            // The clock jumps when the computer was asleep.
            if !(last..last + 90).contains(&now()) {
                caught_up = now() + CATCH_UP;
            }
            self.log(self.follow_plans().await);
            let silence = self.watch_silence(now() >= caught_up).await;
            let next = self.store.borrow().next_plan().ok().flatten().into_iter().chain(silence).min();
            last = now();
            match next {
                None => {
                    self.planned.notified().await;
                    last = now();
                }
                // Timers stand still while the computer sleeps, so none is longer than a minute.
                Some(next) => {
                    let wait = Duration::from_secs((next - now()).clamp(1, 60) as u64);
                    let _ = tokio::time::timeout(wait, self.planned.notified()).await;
                }
            }
        }
    }

    async fn follow_plans(self: &Rc<Self>) -> Result<()> {
        let due = self.store.borrow_mut().take_plans(now())?;
        let any = !due.is_empty();
        for ((server, topic, sequence), plan) in due {
            match plan {
                Plan::Delete => {
                    let deletion = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i64;
                    let pinned = self.store.borrow().is_pinned(&server, &topic, &sequence)?;
                    if !pinned {
                        self.store.borrow().delete(&server, &topic, Some(&sequence), deletion)?;
                        // Codes do not belong among the deleted messages, where they would stay for weeks.
                        let files = self.store.borrow().purge(&server, &topic, Some(&sequence), &[])?;
                        self.files.forget(&files);
                        self.popups.close(&server, &topic, &sequence).await;
                    }
                }
                Plan::Remind => {
                    let message = self.store.borrow().find(&server, &topic, &sequence)?;
                    if let Some(message) = message.filter(|_| self.topic(&server, &topic).is_some()) {
                        self.log(self.show_with_picture(&server, &message, false).await);
                    }
                }
            }
        }
        if any {
            self.refresh().await;
        }
        Ok(())
    }

    /// Warns of topics that are silent for too long. Returns when to look again, if there is a reason to.
    async fn watch_silence(&self, caught_up: bool) -> Option<i64> {
        let mut next = None;
        let servers = self.config.borrow().servers.clone();
        for server in servers {
            // Without a connection, nothing can be said.
            let online = caught_up && !self.problems.borrow().contains_key(&server.url);
            let refused = self.refused(&server.url);
            for topic in server.topics.iter().filter(|topic| !refused.contains(&topic.name)) {
                let Ok(Some((at, since))) = self.silence(&server.url, topic) else { continue };
                if at > now() || !online || self.is_quiet_time(4) {
                    next = Some(next.map_or(at, |next: i64| next.min(at)));
                    continue;
                }
                let text = self.store.borrow().moment(since).unwrap_or_default();
                let text = format!("Nothing has come since {text}.");
                self.log(self.store.borrow().set_warned(&server.url, &topic.name, now()));
                self.log(self.popups.show_silence(&server.url, &topic.name, topic.label(), &text).await);
                self.refresh().await;
                if let Ok(Some((at, _))) = self.silence(&server.url, topic) {
                    next = Some(next.map_or(at, |next: i64| next.min(at)));
                }
            }
        }
        next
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
            Status::Online => {
                self.problems.borrow_mut().remove(server);
                let lost = self.lost.borrow_mut().remove(server);
                if lost.is_some_and(|lost| lost.told) {
                    self.popups.close(server, "", OFFLINE).await;
                }
            }
            Status::Offline(why) => {
                self.problems.borrow_mut().insert(server.to_owned(), why);
                self.lose(server);
            }
        }
        self.refresh().await;
    }

    fn lose(&self, server: &str) {
        self.lost.borrow_mut().entry(server.to_owned()).or_insert_with(|| Lost { since: Instant::now(), told: false });
        self.dropped.notify_one();
    }

    /// Whether a server could not be reached for a while. Short breaks are normal.
    fn is_offline(&self) -> bool {
        self.lost.borrow().values().any(|lost| lost.since.elapsed() >= BRIEFLY)
    }

    /// Shows in the tray when a connection stays away, and warns the user if that lasts.
    async fn watch_connections(self: Rc<Self>) {
        loop {
            let wait = self.config.borrow().popups.warn_offline;
            let wait = (wait > 0).then(|| Duration::from_secs(u64::from(wait) * 60));
            let held = self.is_paused() || self.is_quiet_time(4);
            let (mut next, mut late): (Option<Duration>, Vec<String>) = (None, Vec::new());
            for (server, lost) in self.lost.borrow().iter() {
                let gone = lost.since.elapsed();
                let left = if gone < BRIEFLY {
                    BRIEFLY - gone
                } else if let Some(wait) = wait.filter(|_| !lost.told) {
                    match wait.checked_sub(gone).filter(|left| !left.is_zero()) {
                        Some(left) => left,
                        None if held => Duration::from_secs(60),
                        None => {
                            late.push(server.clone());
                            continue;
                        }
                    }
                } else {
                    continue;
                };
                next = Some(next.map_or(left, |next| next.min(left)));
            }
            for server in late {
                let text = format!(
                    "{} could not be reached for {}, so alerts may be late. Ntfly keeps trying. Open it to see the reason.",
                    short(&server),
                    span(i64::from(self.config.borrow().popups.warn_offline) * 60),
                );
                if let Some(lost) = self.lost.borrow_mut().get_mut(&server) {
                    lost.told = true;
                }
                self.log(self.popups.warn(&server, "", OFFLINE, "Ntfly has no connection", &text).await);
                // It may be back by now.
                if !self.lost.borrow().contains_key(&server) {
                    self.popups.close(&server, "", OFFLINE).await;
                }
            }
            self.refresh().await;
            let pause = async {
                match next {
                    // A little later, so that the time is over for sure.
                    Some(next) => tokio::time::sleep(next + Duration::from_millis(10)).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! { () = pause => {} () = self.dropped.notified() => {} }
        }
    }

    pub fn refused(&self, server: &str) -> Vec<String> {
        self.refused.borrow().get(server).into_iter().flatten().cloned().collect()
    }

    /// Remembers which topics of a server the user may not read, and tells of new ones.
    pub async fn set_refused(&self, server: &str, topics: HashSet<String>) {
        let before = self.refused.borrow_mut().insert(server.to_owned(), topics.clone()).unwrap_or_default();
        for topic in before.difference(&topics) {
            self.popups.close(server, topic, REFUSED).await;
        }
        for topic in topics.difference(&before) {
            log::problem("refused", format!("{} may not be read", log::place(server, topic)));
            let title = format!("No access to {}", self.label(server, topic));
            let text = format!(
                "{} does not let you read this topic, so nothing new comes from it. Your other topics are not affected.",
                short(server)
            );
            self.log(self.popups.warn(server, topic, REFUSED, &title, &text).await);
        }
    }

    /// Where to note signs of life from a server.
    pub fn contact(&self, server: &str) -> Rc<Cell<i64>> {
        self.contacts.borrow_mut().entry(server.to_owned()).or_default().clone()
    }

    pub fn save_contact(&self, server: &str) {
        let time = self.contacts.borrow().get(server).map_or(0, |time| time.get());
        if time > 0 {
            self.log(self.store.borrow().set_contact(server, time));
        }
    }

    fn save_contacts(&self) {
        let servers: Vec<String> = self.contacts.borrow().keys().cloned().collect();
        servers.iter().for_each(|server| self.save_contact(server));
    }

    /// Warns if there was no connection for longer than the server keeps messages. Must be called right after
    /// it is back, because that is noted here.
    pub fn look_for_gap(self: Rc<Self>, server: &Server) {
        let last = self.store.borrow().contact(&server.url).ok().flatten();
        self.save_contact(&server.url);
        let (Some(last), true) = (last, self.config.borrow().popups.warn_missed) else { return };
        let now = now();
        // Servers can be set to keep them for less, but shorter breaks happen all the time.
        if now - last < 60 * 60 {
            return;
        }
        let server = server.clone();
        spawn_local(async move {
            let limits = server::limits(&server).await.ok().and_then(|limits| limits.message_expiry);
            let kept = limits.and_then(|kept| i64::try_from(kept).ok()).unwrap_or(USUAL_CACHE);
            if now - last <= kept {
                return;
            }
            let store = self.store.borrow().moment(last).and_then(|from| Ok((from, self.store.borrow().moment(now)?)));
            let Ok((from, to)) = store else { return };
            let why = if kept > 0 {
                format!("{} only keeps messages for {}, so older ones are missing.", short(&server.url), span(kept))
            } else {
                format!("{} keeps no messages for later, so they are missing.", short(&server.url))
            };
            let text =
                format!("There was no connection from {from} until {to}. {why} The settings tell how to change that.");
            self.log(self.popups.warn(&server.url, "", MISSED, "Messages may be missing", &text).await);
        });
    }

    /// Tells the user what went wrong before or at the start.
    async fn tell_problems(self: Rc<Self>, problems: [(&str, Option<String>); 3]) {
        for (title, text) in problems {
            let Some(text) = text else { continue };
            eprintln!("ntflyd: {text}");
            log::problem(title, &text);
            // At login, the desktop may not be ready to show popups yet.
            for _ in 0..10 {
                match self.popups.warn("", "", title, title, &text).await {
                    Ok(()) => break,
                    Err(e) => report(&e),
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }

    /// Brings the tray and the window up to date.
    async fn refresh(&self) {
        bus::emit_changed(&self.bus).await;
        self.busy.notify_one();
        let Some(tray) = &self.tray else { return };
        tray.update(self.overview()).await;
    }

    fn overview(&self) -> Overview {
        let (config, store, problems) = (self.config.borrow(), self.store.borrow(), self.problems.borrow());
        let problems = config.servers.iter().filter(|s| problems.contains_key(&s.url));
        let topics = config.servers.iter().flat_map(|s| s.topics.iter().map(move |t| (s, t)));
        let topics = topics.map(|(s, t)| TopicLine {
            server: s.url.clone(),
            topic: t.name.clone(),
            label: t.label().to_owned(),
            unread: store.unread(&s.url, &t.name).unwrap_or(0),
        });
        let all = self.refused.borrow();
        let refused = all.iter().flat_map(|(server, topics)| topics.iter().map(move |topic| (server, topic)));
        let refused = refused.map(|(server, topic)| format!("No access to {}", self.label(server, topic)));
        Overview {
            topics: topics.collect(),
            problems: problems.map(|s| format!("Not connected to {}", s.url)).chain(refused).collect(),
            paused: self.is_paused(),
            offline: self.is_offline(),
        }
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

    /// Hands back the memory that work has left behind, once there was none for a while.
    async fn rest(self: Rc<Self>) {
        loop {
            self.busy.notified().await;
            while tokio::time::timeout(REST, self.busy.notified()).await.is_ok() {}
            self.log(self.store.borrow().rest());
            desktop::give_back();
        }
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
            self.save_contacts();
            tokio::time::sleep(Duration::from_secs(60 * 60)).await;
            self.refresh().await;
        }
    }

    /// Looks for a newer version once a day, and shows a popup once for each.
    async fn look_for_updates(self: Rc<Self>) {
        // A Flatpak is kept up to date by the program that installed it.
        if Path::new("/.flatpak-info").exists() {
            return;
        }
        tokio::time::sleep(UPDATE_WAIT).await;
        loop {
            if self.config.borrow().updates.check {
                // The clock may have been wrong the last time.
                if !(0..UPDATE_CHECK).contains(&(now() - self.updates.checked())) {
                    self.log(self.updates.check(now()).await.context("cannot look for a new version"));
                    self.refresh().await;
                }
                let news = self.updates.news().filter(|_| !self.is_paused() && !self.is_quiet_time(3));
                if let Some(version) = news {
                    self.log(self.popups.show_update(&version).await);
                    self.log(self.updates.set_announced(&version));
                }
            }
            // Without a connection or in quiet hours, it is tried again.
            tokio::time::sleep(Duration::from_secs(60 * 60)).await;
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
        // Where the system does not tell, a lost connection is still noticed by its silence.
        desktop::watch_sleep(|| {
            log::note("the computer woke up");
            self.lock.close();
            // Time asleep does not count, because nobody was waiting for alerts.
            self.lost.borrow_mut().values_mut().for_each(|lost| lost.since = Instant::now());
            self.resumed.notify_waiters();
            let app = self.clone();
            spawn_local(async move { app.refresh().await });
        })
        .await;
    }

    async fn listen_to_popups(self: Rc<Self>) {
        let clicked = |shown, key| drop(spawn_local(self.clone().clicked(shown, key)));
        self.log(self.popups.notifier.listen(clicked).await.context("popup buttons will not work"));
    }

    async fn clicked(self: Rc<Self>, shown: Shown, key: String) {
        if let Some(when) = key.strip_prefix(SNOOZE) {
            return self.log(self.snooze(when.trim(), shown).await);
        }
        let token = shown.token.as_deref();
        if shown.server.is_empty() && shown.sequence.as_deref() == Some(UPDATE) {
            if key == OPEN_KEY {
                self.log(open_link(&updates::page(&self.updates.latest()), token).await);
                self.popups.close("", "", UPDATE).await;
            }
            return;
        }
        if self.topic(&shown.server, &shown.topic).is_some_and(|t| t.hides_text()) {
            // Its links and buttons would tell something of the message, so the window asks for the PIN first.
            if key == OPEN_KEY || key == PIN {
                self.log(bus::open_window(&self.bus, Some((&shown.server, &shown.topic)), "", token).await);
                self.popups.notifier.close(&shown.server, &shown.topic, shown.sequence.as_deref()).await;
            }
            return;
        }
        let find = |sequence: &String| self.store.borrow().find(&shown.server, &shown.topic, sequence).ok()?;
        let message = shown.sequence.as_ref().and_then(find);
        let action = message.as_ref().and_then(|m| popup::buttons(m).get(key.parse::<usize>().ok()?).copied());
        let result = match action {
            None if key == COPY => match message.as_ref().and_then(|m| codes::find(&m.title, &m.message)) {
                Some(code) => clipboard::copy(&self.bus, &code).await,
                None => return,
            },
            None if key != OPEN_KEY => return,
            None => match message.as_ref().and_then(|m| m.click.as_ref()).filter(|url| is_safe_link(url)) {
                Some(url) => open_link(url, token).await,
                None => bus::open_window(&self.bus, Some((&shown.server, &shown.topic)), "", token).await,
            },
            Some(a) if a.action == "http" => send_request(a).await,
            Some(a) if a.action == "copy" => clipboard::copy(&self.bus, &a.text_to_copy().unwrap_or_default()).await,
            Some(a) => open_link(a.url.as_deref().unwrap_or_default(), token).await,
        };
        match result {
            Ok(()) => {
                // Clicking the popup itself, or an action marked `clear`, deals with the message.
                if action.is_none_or(|a| a.clear) {
                    self.log(self.store.borrow().mark_read(&shown.server, &shown.topic, shown.sequence.as_deref()));
                    self.popups.notifier.close(&shown.server, &shown.topic, shown.sequence.as_deref()).await;
                    self.refresh().await;
                }
            }
            Err(e) => {
                let label = action.map_or(if key == COPY { "Copy" } else { "Open" }, |a| a.label.as_str());
                eprintln!("ntflyd: action failed: {e:#}");
                log::problem("action failed", format!("{e:#}"));
                self.log(self.popups.show_problem(&shown.topic, &format!("\"{label}\" did not work: {e}")).await);
            }
        }
    }
}

impl App {
    /// Shows a popup again later. Without a time, it asks for one.
    async fn snooze(self: &Rc<Self>, when: &str, shown: Shown) -> Result<()> {
        let Some(sequence) = shown.sequence.clone() else { return Ok(()) };
        let time = match when {
            "" => {
                let message = self.store.borrow().find(&shown.server, &shown.topic, &sequence)?;
                let label = self.label(&shown.server, &shown.topic);
                let topic = self.topic(&shown.server, &shown.topic).unwrap_or_else(|| Topic::new(&shown.topic));
                let options = self.config.borrow().popups.clone();
                let hidden = options.hide_text || topic.hides_text();
                let lasting =
                    message.as_ref().is_some_and(|m| options.stays(&self.ruled(topic, &shown.server, m), m.priority()));
                let title = message.map(|m| m.title).filter(|title| !title.is_empty() && !hidden);
                self.popups.close(&shown.server, &shown.topic, &sequence).await;
                let title = title.unwrap_or_else(|| label.clone());
                return self.popups.ask_when(Shown { token: None, ..shown }, &label, &title, lasting).await;
            }
            // Late at night, the next morning is too soon to be meant.
            "morning" => self.store.borrow().next_clock(now() + 3 * 60 * 60, MORNING, 0)?,
            minutes => now() + minutes.parse::<i64>()? * 60,
        };
        self.store.borrow().plan(&shown.server, &shown.topic, &sequence, Plan::Remind, Some(time))?;
        self.store.borrow().mark_read(&shown.server, &shown.topic, Some(&sequence))?;
        self.popups.close(&shown.server, &shown.topic, &sequence).await;
        self.planned.notify_one();
        self.refresh().await;
        Ok(())
    }
}

/// A server's address without what all of them begin with.
fn short(server: &str) -> &str {
    server.split_once("://").map_or(server, |(_, name)| name)
}

/// A time in words, from seconds.
fn span(seconds: i64) -> String {
    let (number, unit) = match seconds / 60 {
        minutes if minutes >= 48 * 60 && minutes % (24 * 60) == 0 => (minutes / (24 * 60), "day"),
        minutes if minutes >= 60 && minutes % 60 == 0 => (minutes / 60, "hour"),
        minutes if minutes > 0 => (minutes, "minute"),
        _ => (seconds, "second"),
    };
    format!("{number} {unit}{}", if number == 1 { "" } else { "s" })
}

/// Says what went wrong, in the terminal and in the log.
pub fn report(e: &anyhow::Error) {
    eprintln!("ntflyd: {e:#}");
    log::problem("problem", format!("{e:#}"));
}

fn same_message(a: &Publish, b: &Publish) -> bool {
    a.topic == b.topic && a.title == b.title && a.message == b.message && a.file == b.file && a.attach == b.attach
}

async fn open_link(url: &str, token: Option<&str>) -> Result<()> {
    if !is_safe_link(url) {
        bail!("this kind of link is not allowed");
    }
    desktop::open_link(url, token).await
}

/// Runs an `http` action. It uses a client of its own, so a message can never make
/// us send a server's login or client certificate to an address it chose.
async fn send_request(action: &Action) -> Result<()> {
    let url = action.url.as_deref().filter(|url| is_safe_link(url)).context("the button has no address")?;
    let url = reqwest::Url::parse(url)?;
    let client = outside::client(&url, Reach::Anywhere).await?.timeout(Duration::from_secs(30)).build()?;
    let method = action.method.as_deref().unwrap_or("POST").to_ascii_uppercase();
    let mut request = client.request(method.parse()?, url);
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
