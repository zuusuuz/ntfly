//! The configuration file, `ntfly/config.toml` in the user's config folder.

use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use crate::message::Message;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub popups: Popups,
    pub history: History,
    pub quiet: Quiet,
    pub codes: Codes,
    pub lock: Lock,
    #[serde(skip_serializing_if = "Updates::is_usual")]
    pub updates: Updates,
    #[serde(skip_serializing_if = "Logging::is_off")]
    pub log: Logging,
    #[serde(rename = "rule", skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    #[serde(rename = "server")]
    pub servers: Vec<Server>,
}

/// Whether to look for a newer version of Ntfly.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Updates {
    /// Ask GitHub once a day, and show a popup when there is one.
    pub check: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Self { check: true }
    }
}

impl Updates {
    fn is_usual(&self) -> bool {
        *self == Self::default()
    }
}

/// The file that tells what Ntfly does, see [`crate::log`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Logging {
    pub on: bool,
}

impl Logging {
    fn is_off(&self) -> bool {
        !self.on
    }
}

/// When topics that were opened with the PIN are locked again.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Lock {
    /// After this many minutes without a key or the mouse in the window. 0 is only when it closes.
    pub after: u32,
}

impl Default for Lock {
    fn default() -> Self {
        Self { after: 5 }
    }
}

/// What to do with messages that hold a login code.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Codes {
    /// Offer a button that copies the code.
    pub copy: bool,
    /// Delete such a message this many minutes after it came. 0 is never.
    pub delete_after: u32,
}

impl Default for Codes {
    fn default() -> Self {
        Self { copy: true, delete_after: 0 }
    }
}

/// Hours in which only important messages show a popup.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Quiet {
    pub on: bool,
    /// Like `22:00`. The end may be on the next morning.
    pub from: String,
    pub to: String,
    /// Messages from this priority on are shown as always.
    pub priority: u8,
    /// Show the other popups as well, but without a sound.
    pub silent: bool,
    /// Go by `week` instead of the same hours every day.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub weekly: bool,
    /// The hours in which all popups show, from Monday to Sunday.
    #[serde(skip_serializing_if = "is_usual")]
    pub week: [Hours; 7],
}

/// The part of a day in which popups show.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Hours {
    /// Without it, there are no popups on that day.
    pub on: bool,
    /// Like `09:00`. An end that is not after the start is on the next day.
    pub from: String,
    pub to: String,
}

/// From nine to five, Monday to Friday.
fn usual_week() -> [Hours; 7] {
    std::array::from_fn(|day| Hours { on: day < 5, from: "09:00".into(), to: "17:00".into() })
}

fn is_usual(week: &[Hours; 7]) -> bool {
    *week == usual_week()
}

impl Default for Quiet {
    fn default() -> Self {
        Self {
            on: false,
            from: "22:00".into(),
            to: "07:00".into(),
            priority: 5,
            silent: false,
            weekly: false,
            week: usual_week(),
        }
    }
}

impl Quiet {
    /// Whether these are quiet hours for a message, `minute` minutes after midnight on a day of the
    /// week, where 0 is Monday.
    pub fn holds(&self, day: usize, minute: u16, priority: u8) -> bool {
        self.on && priority < self.priority && if self.weekly { !self.shows(day, minute) } else { self.within(minute) }
    }

    fn within(&self, minute: u16) -> bool {
        let (Some(from), Some(to)) = (minutes(&self.from), minutes(&self.to)) else { return false };
        if from <= to { (from..to).contains(&minute) } else { minute >= from || minute < to }
    }

    /// Whether the week's schedule has popups now, also because of hours that began the day before.
    fn shows(&self, day: usize, minute: u16) -> bool {
        let hours = |day: usize| {
            let hours = &self.week[day % 7];
            hours.on.then(|| Some((minutes(&hours.from)?, minutes(&hours.to)?))).flatten()
        };
        hours(day).is_some_and(|(from, to)| minute >= from && (minute < to || to <= from))
            || hours(day + 6).is_some_and(|(from, to)| to <= from && minute < to)
    }
}

/// The minutes after midnight of a time like `7:30`.
pub fn minutes(time: &str) -> Option<u16> {
    let (hour, minute) = time.split_once(':')?;
    let (hour, minute): (u16, u16) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

/// What to do with messages that contain certain words.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Separated by commas. Any of them in the title, the text or the tags is enough, in any case.
    pub words: String,
    #[serde(rename = "do")]
    pub effect: Effect,
    /// Only in this topic. Empty for all.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub server: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub topic: String,
    /// The colour for `highlight`, as `#rrggbb`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// With `highlight`: show a popup as well, as `always` does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub popup: bool,
    /// With `highlight` and `always`: the popup stays on screen until the user closes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sticky: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    /// Mark the message with a colour.
    Highlight,
    /// Show no popup, and do not count it as unread.
    Mute,
    /// Show a popup whatever the priority, also when its topic is muted and in quiet hours.
    Always,
}

impl Rule {
    /// What the rule says about popups, if anything: `Mute` or `Always`.
    pub fn ruling(&self) -> Option<Effect> {
        match self.effect {
            Effect::Highlight => self.popup.then_some(Effect::Always),
            effect => Some(effect),
        }
    }

    /// Whether popups of its messages stay on screen.
    pub fn keeps_popup(&self) -> bool {
        self.sticky && self.effect != Effect::Mute
    }

    pub fn fits(&self, server: &str, m: &Message) -> bool {
        if !self.topic.is_empty() && (self.topic != m.topic || self.server != server) {
            return false;
        }
        let text = format!("{}\n{}\n{}", m.title, m.message, m.tags.join("\n")).to_lowercase();
        self.words.to_lowercase().split(',').map(str::trim).any(|word| !word.is_empty() && text.contains(word))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    pub url: String,
    #[serde(default)]
    pub auth: Auth,
    /// Needed for `auth = "password"`. The password itself is in the keyring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// Extra certificate authority to trust for this server, as a PEM file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca_file: Option<PathBuf>,
    /// Client certificate and private key together in one PEM file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_cert: Option<PathBuf>,
    /// Permit a login over unencrypted http. Anyone on the network can read it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_insecure_login: bool,
    #[serde(default, rename = "topic")]
    pub topics: Vec<Topic>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Auth {
    #[default]
    None,
    Password,
    Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Topic {
    pub name: String,
    /// What to call it in the window and in popups. Empty means its name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub display_name: String,
    #[serde(default)]
    pub muted: bool,
    /// Muted until this time, in seconds since 1970. 0 if it is not.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub muted_until: i64,
    /// Messages below this priority are kept but show no popup.
    #[serde(default = "lowest")]
    pub min_priority: u8,
    /// Like [`Popups::sound`], for this topic alone. Empty means the same as for the others.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sound: String,
    /// Like [`Popups::stay_priority`], for this topic alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stay_priority: Option<u8>,
    /// Which icon the window draws for it: the name of one of ours, `text:` and up to two characters,
    /// or `image` for `icon_image` itself. Empty means the usual one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The icon's colour, as `#rrggbb`. Empty leaves it to the theme.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon_color: String,
    /// The icon as a picture file, for popups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_image: Option<PathBuf>,
    /// Warn when nothing came for this many minutes. 0 is never.
    #[serde(default, skip_serializing_if = "is_none")]
    pub silence_after: u32,
    /// Warn at this time of day, like `07:00`, when nothing came since the same time a day before.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub silence_by: String,
    /// Its messages can only be read after the user has entered the PIN.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Popups show the text all the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked_popup_text: bool,
}

impl Topic {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            display_name: String::new(),
            muted: false,
            muted_until: 0,
            min_priority: lowest(),
            sound: String::new(),
            stay_priority: None,
            icon: String::new(),
            icon_color: String::new(),
            icon_image: None,
            silence_after: 0,
            silence_by: String::new(),
            locked: false,
            locked_popup_text: false,
        }
    }

    pub fn is_muted(&self, now: i64) -> bool {
        self.muted || now < self.muted_until
    }

    /// Whether the user wants to know when nothing comes.
    pub fn warns_of_silence(&self) -> bool {
        self.silence_after > 0 || !self.silence_by.is_empty()
    }

    /// Whether popups must not tell what a message says.
    pub fn hides_text(&self) -> bool {
        self.locked && !self.locked_popup_text
    }

    pub fn label(&self) -> &str {
        if self.display_name.is_empty() { &self.name } else { &self.display_name }
    }
}

fn lowest() -> u8 {
    1
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Markdown {
    /// Format messages that say they are markdown.
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Popups {
    pub markdown: Markdown,
    /// `none`, `desktop` for the desktop's own message sound, the name of a sound of ours,
    /// or the path of a sound file.
    #[serde(deserialize_with = "sound")]
    pub sound: String,
    /// Messages below this priority make no sound.
    pub sound_priority: u8,
    /// Messages below this priority are kept but show no popup, whatever their topic.
    pub min_priority: u8,
    /// Popups from this priority on stay on screen until the user closes them. 0 is none of them.
    pub stay_priority: u8,
    /// Say only which topic has a new message, for a screen that others can see.
    pub hide_text: bool,
    /// Offer a button to show the popup again later.
    pub snooze: bool,
    /// Load pictures from other servers than the topic's without being asked, for popups and in the
    /// window. Those servers learn that the message was received.
    pub elsewhere: bool,
    /// Warn when a server could not be reached for this many minutes. 0 is never.
    #[serde(skip_serializing_if = "is_usual_wait")]
    pub warn_offline: u32,
    /// Warn when there was no connection for so long that the server may have deleted messages meanwhile.
    #[serde(skip_serializing_if = "is_true")]
    pub warn_missed: bool,
}

/// In minutes.
const USUAL_WAIT: u32 = 10;

// Older versions refuse settings that they do not know, so those are only written if the user changed them.
fn is_usual_wait(minutes: &u32) -> bool {
    *minutes == USUAL_WAIT
}

fn is_true(on: &bool) -> bool {
    *on
}

impl Popups {
    /// Whether popups may show the pictures of a topic's messages. Those of a locked topic never do,
    /// even if the user lets them show the text.
    pub fn shows_picture(&self, topic: &Topic) -> bool {
        !self.hide_text && !topic.locked
    }

    /// Whether the popup of a message stays on screen until the user closes it.
    pub fn stays(&self, topic: &Topic, priority: u8) -> bool {
        let least = topic.stay_priority.unwrap_or(self.stay_priority);
        least > 0 && priority >= least
    }
}

impl Default for Popups {
    fn default() -> Self {
        Self {
            markdown: Markdown::Auto,
            sound: "none".into(),
            sound_priority: lowest(),
            min_priority: lowest(),
            stay_priority: 5,
            hide_text: false,
            snooze: true,
            elsewhere: false,
            warn_offline: USUAL_WAIT,
            warn_missed: true,
        }
    }
}

/// Older versions could only turn the sound on or off.
fn sound<'de, D: serde::Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        On(bool),
        Name(String),
    }
    Ok(match Either::deserialize(from)? {
        Either::On(true) => "desktop".into(),
        Either::On(false) => "none".into(),
        Either::Name(name) => name,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct History {
    /// Messages older than this are removed. 0 keeps everything.
    pub days: u32,
    /// Added to the days.
    #[serde(skip_serializing_if = "is_none")]
    pub hours: u32,
    /// How long messages that the user deleted can be brought back. 0 is for as long as others are kept.
    pub deleted_days: u32,
}

fn is_none(n: &u32) -> bool {
    *n == 0
}

impl History {
    /// How long messages are kept, in seconds. 0 is forever.
    pub fn seconds(&self) -> i64 {
        (i64::from(self.days) * 24 + i64::from(self.hours)) * 60 * 60
    }

    /// The same for deleted messages.
    pub fn deleted_seconds(&self) -> i64 {
        i64::from(self.deleted_days) * 24 * 60 * 60
    }
}

impl Default for History {
    fn default() -> Self {
        Self { days: 90, hours: 0, deleted_days: 30 }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = match fs::read_to_string(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            text => text.with_context(|| format!("cannot read {}", path.display()))?,
        };
        Self::parse(&text).with_context(|| format!("in {}", path.display()))
    }

    /// Checks the configuration, then replaces the file in one step.
    pub fn save(&mut self, path: &Path) -> Result<()> {
        let text = toml::to_string(self)?;
        *self = Self::parse(&text)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
        }
        let text = format!("# Ntfly rewrites this file when you change something in its window.\n\n{text}");
        replace(path, &text).with_context(|| format!("cannot write {}", path.display()))?;
        // It can do without this one.
        let _ = replace(&backup(path), &text);
        Ok(())
    }

    /// Like [`Config::load`], but always comes up with something, because alerts must still come. Also returns
    /// what to tell the user if that was not simply what the file says.
    pub fn rescue(path: &Path, now: i64) -> (Self, Option<String>) {
        let before = fs::read_to_string(backup(path)).unwrap_or_default();
        let saved = || Self::parse(&before).ok().filter(|config| *config != Self::default());
        let text = match fs::read(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => {
                let why = format!("The file with the settings cannot be read: {e}.");
                return match saved() {
                    Some(config) => (config, Some(format!("{why} Ntfly uses the last ones that worked."))),
                    None => (Self::default(), Some(format!("{why} Ntfly runs without your topics."))),
                };
            }
            Ok(bytes) => {
                String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
            }
        };
        // After a power failure, a file may have its name but no content.
        let is_lost = text.trim_matches(['\0', ' ', '\n', '\r', '\t']).is_empty() && saved().is_some();
        if !is_lost && let Ok(config) = Self::parse(&text) {
            if text != before {
                let _ = replace(&backup(path), &text);
            }
            return (config, None);
        }
        let aside = path.with_file_name(format!("config.damaged-{now}.toml"));
        let kept = fs::rename(path, &aside).is_ok();
        let (mut config, what) = match toml::from_str::<Table>(&text) {
            Ok(table) if !is_lost => {
                let (config, left_out) = Self::salvage(table);
                (
                    config,
                    format!(
                        "This version of Ntfly does not understand some settings and left them out: {}.",
                        left_out.join(", ")
                    ),
                )
            }
            _ => match saved() {
                Some(config) => {
                    (config, "The file with the settings was damaged. Ntfly uses the last ones that worked.".into())
                }
                None => (
                    Self::default(),
                    "The file with the settings is damaged, so your topics are missing. Please add them again.".into(),
                ),
            },
        };
        let _ = config.save(path);
        let place = aside.file_name().unwrap_or_default().to_string_lossy();
        (config, Some(if kept { format!("{what} The old file is kept as {place}.") } else { what }))
    }

    /// Takes over everything that makes sense, piece by piece. Also returns the names of the rest.
    fn salvage(table: Table) -> (Self, Vec<String>) {
        let mut good = Table::new();
        let mut left_out = Vec::new();
        for (name, value) in table {
            match (name.as_str(), value) {
                ("server", Value::Array(servers)) => {
                    let mut kept = Vec::new();
                    for server in servers {
                        let Value::Table(mut server) = server else { continue };
                        let topics = server.remove("topic");
                        let whole = |server: &Table| {
                            let all = kept.iter().cloned().chain([Value::Table(server.clone())]).collect();
                            reads("server", Value::Array(all))
                        };
                        let first = ["url", "username", "allow_insecure_login"];
                        let Some(mut server) = pick(server, &first, "server", &mut left_out, whole) else { continue };
                        let mut list = Vec::new();
                        for topic in topics.and_then(|topics| topics.as_array().cloned()).unwrap_or_default() {
                            let Value::Table(topic) = topic else { continue };
                            let whole = |topic: &Table| {
                                let all = list.iter().cloned().chain([Value::Table(topic.clone())]).collect();
                                let mut server = server.clone();
                                server.insert("topic".into(), Value::Array(all));
                                reads("server", Value::Array(vec![Value::Table(server)]))
                            };
                            list.extend(pick(topic, &["name"], "topic", &mut left_out, whole).map(Value::Table));
                        }
                        server.insert("topic".into(), Value::Array(list));
                        kept.push(Value::Table(server));
                    }
                    good.insert(name, Value::Array(kept));
                }
                ("rule", Value::Array(rules)) => {
                    let whole = |rule: &Table| reads("rule", Value::Array(vec![Value::Table(rule.clone())]));
                    let rules = rules.into_iter().filter_map(|rule| {
                        let Value::Table(rule) = rule else { return None };
                        pick(rule, &["words", "do"], "rule", &mut left_out, whole).map(Value::Table)
                    });
                    let rules = rules.collect();
                    good.insert(name, Value::Array(rules));
                }
                (_, Value::Table(section)) => {
                    let whole = |section: &Table| reads(&name, Value::Table(section.clone()));
                    let section = pick(section, &[], &name, &mut left_out, whole);
                    good.extend(section.map(|section| (name, Value::Table(section))));
                }
                _ => left_out.push(name),
            }
        }
        // Each piece was tried already, so this only fails if they do not go together.
        let config = good.try_into::<Self>().map_err(Into::into).and_then(Self::check).unwrap_or_default();
        left_out.sort();
        left_out.dedup();
        (config, left_out)
    }

    /// With this server added, or changed if there is one with the same address. Its topics stay.
    pub fn with_server(mut self, server: Server) -> Result<Self> {
        let url = server.url.trim_end_matches('/').to_owned();
        match self.servers.iter_mut().find(|s| s.url == url) {
            Some(old) => *old = Server { topics: std::mem::take(&mut old.topics), ..server },
            None => self.servers.push(server),
        }
        self.check()
    }

    pub fn parse(text: &str) -> Result<Self> {
        toml::from_str::<Self>(text)?.check()
    }

    pub(crate) fn check(mut self) -> Result<Self> {
        let config = &mut self;
        for server in &mut config.servers {
            server.normalize()?;
        }
        for (i, server) in config.servers.iter().enumerate() {
            if config.servers[..i].iter().any(|other| other.url == server.url) {
                bail!("{} is listed twice", server.url);
            }
        }
        let silences =
            config.servers.iter().flat_map(|s| s.topics.iter().map(|t| &t.silence_by)).filter(|by| !by.is_empty());
        let week = config.quiet.week.iter().flat_map(|hours| [&hours.from, &hours.to]);
        for time in [&config.quiet.from, &config.quiet.to].into_iter().chain(week).chain(silences) {
            if minutes(time).is_none() {
                bail!("{time:?} is not a time like 22:00");
            }
        }
        if let Some(rule) = config.rules.iter().find(|r| r.words.split(',').all(|word| word.trim().is_empty())) {
            bail!("a rule to {:?} messages names no words", rule.effect);
        }
        Ok(self)
    }
}

/// Whether a configuration with only this in it can be used.
fn reads(name: &str, value: Value) -> bool {
    Table::from_iter([(name.to_owned(), value)]).try_into::<Config>().is_ok_and(|config| config.check().is_ok())
}

/// The part of a table that can be used. Without the keys that come `first`, as far as they are there, nothing can.
fn pick(
    mut from: Table,
    first: &[&str],
    place: &str,
    left_out: &mut Vec<String>,
    reads: impl Fn(&Table) -> bool,
) -> Option<Table> {
    let mut good: Table = first.iter().filter_map(|key| from.remove_entry(*key)).collect();
    if !reads(&good) {
        left_out.push(place.to_owned());
        return None;
    }
    for (key, value) in from {
        good.insert(key.clone(), value);
        if !reads(&good) {
            good.remove(&key);
            left_out.push(format!("{place}.{key}"));
        }
    }
    Some(good)
}

/// Where the last settings are that worked.
fn backup(path: &Path) -> PathBuf {
    path.with_extension("toml.backup")
}

/// Writes a file so that there is always either the old one or the whole new one, also after a power failure.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    let mut file = fs::File::create(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(new, path)
}

impl Server {
    /// Puts the topics into the order of these names. Those that are not among them follow, as they were.
    pub fn order_topics(&mut self, names: &[String]) {
        self.topics.sort_by_key(|topic| names.iter().position(|name| *name == topic.name).unwrap_or(names.len()));
    }

    fn normalize(&mut self) -> Result<()> {
        self.url.truncate(self.url.trim_end_matches('/').len());
        let url = &self.url;
        let Some(host) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else {
            bail!("server address {url:?} must start with https:// or http://");
        };
        if host.is_empty() || host.contains(['@', '?', '#']) || host.contains(char::is_whitespace) {
            bail!("server address {url:?} is not valid");
        }
        if self.auth == Auth::Password && self.username.is_none() {
            bail!("{url} uses a password but has no username");
        }
        if self.auth != Auth::None && url.starts_with("http://") && !is_loopback(host) && !self.allow_insecure_login {
            bail!("{url} would send your login unencrypted; use https, or set allow_insecure_login = true");
        }
        for (i, topic) in self.topics.iter().enumerate() {
            let ok = (1..=64).contains(&topic.name.len())
                && topic.name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
            if !ok {
                bail!("topic {:?} is not a valid ntfy topic name", topic.name);
            }
            if self.topics[..i].iter().any(|other| other.name == topic.name) {
                bail!("topic {:?} is listed twice for {url}", topic.name);
            }
        }
        Ok(())
    }
}

fn is_loopback(host: &str) -> bool {
    let host = host.split('/').next().unwrap_or_default();
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    matches!(name, "localhost" | "127.0.0.1" | "[::1]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_topics() {
        let text = "[[server]]\nurl = \"https://ntfy.sh\"\n";
        let topics: String = ["a", "b", "c", "d"].map(|name| format!("[[server.topic]]\nname = \"{name}\"\n")).concat();
        let mut server = Config::parse(&format!("{text}{topics}")).unwrap().servers.remove(0);
        server.order_topics(&["c", "gone", "a"].map(String::from));
        assert_eq!(server.topics.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["c", "a", "b", "d"]);
    }

    #[test]
    fn reads_the_example_file() {
        let config = Config::parse(include_str!("../../../config.example.toml")).unwrap();
        assert_eq!(config.servers[0].url, "https://ntfy.sh");
    }

    #[test]
    fn empty_file_is_fine() {
        assert_eq!(Config::parse("").unwrap().history.days, 90);
    }

    #[test]
    fn reads_older_settings() {
        let sound = |value| Config::parse(&format!("[popups]\nsound = {value}")).unwrap().popups.sound;
        assert_eq!(
            (sound("true"), sound("false"), sound("\"ding\"")),
            ("desktop".into(), "none".into(), "ding".into())
        );
        assert_eq!(Config::default().popups.sound, "none");
    }

    #[test]
    fn urgent_popups_stay() {
        let mut topic = Topic::new("t");
        let mut popups = Config::parse("[popups]\nsnooze = false").unwrap().popups;
        assert!(popups.stays(&topic, 5) && !popups.stays(&topic, 4));
        topic.stay_priority = Some(1);
        assert!(popups.stays(&topic, 1));
        topic.stay_priority = Some(0);
        assert!(!popups.stays(&topic, 5));
        (topic.stay_priority, popups.stay_priority) = (None, 0);
        assert!(!popups.stays(&topic, 5));
    }

    #[test]
    fn mutes_for_a_while() {
        let mut topic = Topic::new("t");
        assert!(!topic.is_muted(100));
        topic.muted_until = 101;
        assert!(topic.is_muted(100) && !topic.is_muted(101));
    }

    #[test]
    fn knows_quiet_hours() {
        let quiet = Quiet { on: true, ..Quiet::default() };
        let held = [21 * 60 + 59, 22 * 60, 0, 6 * 60 + 59, 7 * 60].map(|minute| quiet.holds(0, minute, 4));
        assert_eq!(held, [false, true, true, true, false]);
        assert!(!quiet.holds(0, 0, 5) && !Quiet::default().holds(0, 0, 1));
        let noon = Quiet { from: "12:00".into(), to: "13:30".into(), ..quiet };
        assert!(noon.holds(0, 12 * 60, 3) && !noon.holds(0, 13 * 60 + 30, 3) && !noon.holds(0, 0, 3));
        assert!(Config::parse("[quiet]\nfrom = \"25:00\"").is_err());
    }

    #[test]
    fn knows_the_week() {
        let mut quiet = Quiet { on: true, weekly: true, ..Quiet::default() };
        let held = |quiet: &Quiet, day, hour: u16| quiet.holds(day, hour * 60, 4);
        assert_eq!([8, 9, 16, 17].map(|hour| held(&quiet, 4, hour)), [true, false, false, true]);
        assert!(held(&quiet, 5, 12) && held(&quiet, 6, 12), "the weekend is off");
        assert!(!quiet.holds(5, 0, 5), "urgent ones come through");
        // Sunday's night shift ends on Monday, before Monday's own hours.
        quiet.week[6] = Hours { on: true, from: "22:00".into(), to: "06:00".into() };
        assert_eq!(
            [(6, 5), (6, 21), (6, 22), (0, 5), (0, 6)].map(|(d, h)| held(&quiet, d, h)),
            [true, true, false, false, true]
        );
        // The same time twice is a whole day.
        quiet.week[5] = Hours { on: true, from: "00:00".into(), to: "00:00".into() };
        assert_eq!([(4, 23), (5, 0), (5, 23), (6, 0)].map(|(d, h)| held(&quiet, d, h)), [true, false, false, true]);

        let config = Config { quiet, ..Config::default() };
        assert_eq!(Config::parse(&toml::to_string(&config).unwrap()).unwrap(), config);
        // Older versions can read settings that do not use it.
        assert!(!toml::to_string(&Config::default()).unwrap().contains("week"));
        assert!(Config::parse("[quiet]\nweek = []").is_err());
        let day = "{ on = true, from = \"9\", to = \"17:00\" }";
        assert!(Config::parse(&format!("[quiet]\nweek = [{}]", [day; 7].join(", "))).is_err());
    }

    #[test]
    fn rules_find_words() {
        let rule = |extra: &str| {
            let text = format!("[[rule]]\nwords = \"FAILED, Fehler ,\"\ndo = \"mute\"\n{extra}");
            Config::parse(&text).unwrap().rules.remove(0)
        };
        let message = |text: &str| -> Message {
            serde_json::from_value(serde_json::json!({
                "id": "1", "time": 1, "event": "message", "topic": "t", "title": text, "message": "x"
            }))
            .unwrap()
        };
        assert!(rule("").fits("s", &message("Backup failed")) && rule("").fits("s", &message("fehler!")));
        assert!(!rule("").fits("s", &message("Backup complete")));
        let one = rule("server = \"s\"\ntopic = \"t\"");
        assert!(one.fits("s", &message("failed")) && !one.fits("other", &message("failed")));
        assert!(Config::parse("[[rule]]\nwords = \" , \"\ndo = \"mute\"").is_err());
    }

    #[test]
    fn one_rule_does_several_things() {
        let rule = |text: &str| {
            let rule = Config::parse(&format!("[[rule]]\nwords = \"ups\"\n{text}")).unwrap().rules.remove(0);
            (rule.ruling(), rule.keeps_popup())
        };
        // Rules from before there were these choices do what they did.
        assert_eq!(rule("do = \"highlight\""), (None, false));
        assert_eq!(rule("do = \"always\""), (Some(Effect::Always), false));
        assert_eq!(rule("do = \"highlight\"\npopup = true\nsticky = true"), (Some(Effect::Always), true));
        assert_eq!(rule("do = \"highlight\"\nsticky = true"), (None, true));
        assert_eq!(rule("do = \"always\"\nsticky = true"), (Some(Effect::Always), true));
        assert_eq!(rule("do = \"mute\"\npopup = true\nsticky = true"), (Some(Effect::Mute), false));
    }

    #[test]
    fn saves_and_loads_the_same() {
        let dir = std::env::temp_dir().join(format!("ntfly-config-{}", std::process::id()));
        let path = dir.join("sub/config.toml");
        assert_eq!(Config::load(&path).unwrap(), Config::default());
        let mut config = Config::parse(
            "[[server]]\nurl = \"https://a.b/\"\nauth = \"password\"\nusername = \"me\"\n[[server.topic]]\nname = \"t\"\nmuted = true",
        )
        .unwrap();
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), config);
        // A mistake is refused, and the file stays as it was.
        let mut bad = config.clone();
        bad.servers[0].topics[0].name = "a/b".into();
        assert!(bad.save(&path).is_err());
        assert_eq!(Config::load(&path).unwrap(), config);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn always_starts() {
        let dir = std::env::temp_dir().join(format!("ntfly-rescue-{}", std::process::id()));
        let path = dir.join("config.toml");
        fs::create_dir_all(&dir).unwrap();
        let put = |text: &str| fs::write(&path, text).unwrap();
        let topics = |config: &Config| -> Vec<String> {
            config.servers.iter().flat_map(|s| s.topics.iter().map(|t| t.name.clone())).collect()
        };
        assert_eq!(Config::rescue(&path, 1), (Config::default(), None));
        let good =
            "[history]\ndays = 7\n[[server]]\nurl = \"https://a.b\"\n[[server.topic]]\nname = \"t\"\nlocked = true\n";
        put(good);
        let (config, told) = Config::rescue(&path, 2);
        assert!(told.is_none() && topics(&config) == ["t"]);

        // Settings of a later version, and mistakes.
        put(&format!(
            "future = 1\n[new]\na = 1\n[popups]\nsnooze = false\nlater = 1\nsound_priority = \"x\"\n\
             [quiet]\nfrom = \"25:00\"\non = true\n[[rule]]\nwords = \"a\"\ndo = \"explode\"\n\
             [[rule]]\nwords = \"b\"\ndo = \"mute\"\nlater = 1\n{good}magic = 3\n[[server.topic]]\nname = \"a/b\"\n\
             [[server.topic]]\nname = \"t\"\n[[server.topic]]\nname = \"u\"\nmuted = true\n\
             [[server]]\nurl = \"https://c.d\"\nauth = \"password\"\nusername = \"me\"\n"
        ));
        let (config, told) = Config::rescue(&path, 3);
        let told = told.unwrap();
        for name in
            ["future", "popups.later", "popups.sound_priority", "quiet.from", "rule", "rule.later", "topic.magic"]
        {
            assert!(told.contains(name), "{name}: {told}");
        }
        assert_eq!(topics(&config), ["t", "u"]);
        assert!(config.servers[0].topics[0].locked && config.servers[0].topics[1].muted);
        assert_eq!((config.servers[1].auth, config.history.days, config.rules.len()), (Auth::Password, 7, 1));
        assert!(!config.popups.snooze && config.quiet.on && config.quiet.from == "22:00");
        assert!(fs::read_to_string(dir.join("config.damaged-3.toml")).unwrap().contains("magic"));
        assert_eq!(Config::rescue(&path, 4), (config.clone(), None), "once is enough");

        // No content, or none that makes sense.
        for (i, bad) in ["", "\0\0\0\0", "[[server]\nurl", "\u{1}\u{2}"].iter().enumerate() {
            put(bad);
            let (found, told) = Config::rescue(&path, 10 + i as i64);
            assert!(told.unwrap().contains("last ones that worked"));
            assert_eq!(found, config);
        }
        fs::remove_file(backup(&path)).unwrap();
        put("[[server]");
        assert!(Config::rescue(&path, 20).1.unwrap().contains("add them again"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn protects_logins() {
        let http = "[[server]]\nurl = \"http://home.example\"\nauth = \"token\"\n";
        assert!(Config::parse(http).unwrap_err().to_string().contains("unencrypted"));
        assert!(Config::parse(&format!("{http}allow_insecure_login = true")).is_ok());
        assert!(Config::parse(&http.replace("home.example", "localhost:8080")).is_ok());
        assert!(Config::parse(&http.replace("home.example", "localhost.evil.example")).is_err());
    }

    #[test]
    fn rejects_mistakes() {
        for bad in [
            "[[server]]\nurl = \"ntfy.sh\"",
            "[[server]]\nurl = \"https://user:pw@ntfy.sh\"",
            "[[server]]\nurl = \"https://a.b\"\n[[server]]\nurl = \"https://a.b/\"",
            "[[server]]\nurl = \"https://a.b\"\n[[server.topic]]\nname = \"a/b\"",
            "[[server]]\nurl = \"https://a.b\"\nauth = \"password\"",
            "typo = 1",
        ] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
    }
}
