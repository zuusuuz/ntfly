//! Settings and topics in one file, to bring them to another computer, whatever its system.
//!
//! The file has nothing in it that opens anything: logins, the PIN and private keys stay behind. Paths mean
//! nothing elsewhere, so icons and sounds are in the file themselves. A file may come from anyone, which is
//! why no path in it is ever used.
//!
//! If the user wants that, the messages are in it as well, see [`crate::parts`].

use std::{
    collections::{BTreeMap, HashMap},
    env, fs,
    io::{BufReader, Read, Write},
    path::Path,
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    config::{Auth, Config, History, Logging, Rule, Server, Topic, Updates},
    parts::{self, Part, Writer},
};

const VERSION: u64 = 1;
/// The version of files with messages. Ntfly 0.2 would leave the messages out and not say so, and must refuse them.
const WITH_MESSAGES: u64 = 2;
const MAX_ICON: u64 = 1024 * 1024;
/// Of all topics together.
const MAX_ICONS: u64 = 200 * 1024 * 1024;
const MAX_SOUND: u64 = 5 * 1024 * 1024;
/// Stands before the name of a sound that is in the file.
const INSIDE: &str = "file:";
const SOUNDS: [&str; 5] = ["wav", "oga", "ogg", "mp3", "flac"];
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Deserialize, Serialize)]
pub struct Export {
    /// The version of this format.
    ntfly_settings: u64,
    /// When it was made, in seconds since 1970, and on which system.
    pub made: i64,
    pub system: String,
    /// Its icons and sounds are names of `files`.
    config: Config,
    /// The addresses of servers with a certificate, which has to be chosen again.
    #[serde(default)]
    certificates: Vec<String>,
    /// The window's own settings, which only the window understands.
    #[serde(default)]
    pub window: Value,
    #[serde(default, with = "base64")]
    files: BTreeMap<String, Vec<u8>>,
    /// Whether there are messages in the file. They are not kept here.
    #[serde(default, rename = "messages", skip_serializing)]
    pub has_messages: bool,
}

/// What an import would do.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Preview {
    pub made: i64,
    pub system: String,
    pub window: Value,
    pub topics: Vec<TopicChange>,
    /// Servers that are not here yet. Of these, those that need a login, and those that need a certificate.
    pub servers: Vec<String>,
    pub logins: Vec<String>,
    pub certificates: Vec<String>,
    /// Whether the settings of the service are different.
    pub settings: bool,
    /// How many rules are not here yet.
    pub rules: usize,
    /// How long messages are kept from then on, if that is shorter than now.
    pub shorter: Option<History>,
    /// Whether it locks topics, for which there must be a PIN.
    pub locks: bool,
    /// Whether there are messages in the file.
    pub messages: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct TopicChange {
    pub server: String,
    pub name: String,
    pub label: String,
    pub change: Change,
    /// What the file has of its messages. The service counts them, because it knows which ones are here.
    pub messages: Count,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Count {
    /// Messages that are not here yet.
    pub new: u32,
    /// How many of these are too old to be kept, going by the settings here, or by those in the file.
    pub old: u32,
    pub old_there: u32,
    /// Pictures, videos and sounds that are not here yet.
    pub files: u32,
}

/// How large an exported file would be, in bytes, and what would be in it.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Size {
    pub settings: u64,
    pub messages: u32,
    pub messages_size: u64,
    pub files: u32,
    pub files_size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    New,
    Changed,
    Same,
}

impl Export {
    /// Also returns the names of sound files that could not be put into it.
    pub fn new(config: &Config, window: Value, made: i64) -> (Self, Vec<String>) {
        let mut export = Self {
            ntfly_settings: VERSION,
            made,
            system: env::consts::OS.into(),
            // The log is for this computer, and each computer gets its updates in its own way.
            // Older versions would not read a file that mentions them.
            config: Config { log: Logging::default(), updates: Updates::default(), ..config.clone() },
            certificates: Vec::new(),
            window,
            files: BTreeMap::new(),
            has_messages: false,
        };
        let (files, mut names, mut left_out) = (&mut export.files, HashMap::new(), Vec::new());
        let mut pack = |sound: &mut String, otherwise: &str| {
            if !Path::new(&*sound).is_absolute() {
                return;
            }
            *sound = names
                .entry(sound.clone())
                .or_insert_with_key(|path| {
                    add_sound(files, Path::new(path)).unwrap_or_else(|| {
                        left_out.push(file_name(Path::new(path)));
                        otherwise.to_owned()
                    })
                })
                .clone();
        };
        pack(&mut export.config.popups.sound, "none");
        let topics = export.config.servers.iter_mut().flat_map(|s| &mut s.topics);
        topics.for_each(|topic| pack(&mut topic.sound, ""));

        for (i, topic) in export.config.servers.iter_mut().flat_map(|s| &mut s.topics).enumerate() {
            let icon = topic.icon_image.take().and_then(|path| read(&path, MAX_ICON));
            topic.icon_image = icon.filter(|icon| icon.starts_with(PNG)).map(|icon| {
                let name = format!("icon-{}.png", i + 1);
                export.files.insert(name.clone(), icon);
                name.into()
            });
        }
        for server in &mut export.config.servers {
            // The certificate of a client has its private key with it.
            if server.ca_file.take().is_some() | server.client_cert.take().is_some() {
                export.certificates.push(server.url.clone());
            }
        }
        (export, left_out)
    }

    pub fn write(&self, to: impl Write) -> Result<()> {
        Ok(serde_json::to_writer_pretty(to, self)?)
    }

    /// Starts a file that will have messages in it.
    pub fn write_with<W: Write>(mut self, to: W) -> Result<Writer<W>> {
        self.ntfly_settings = WITH_MESSAGES;
        Writer::new(to, &self)
    }

    /// Reads a file to its end, so that a damaged one is known before anything was done with it.
    /// `each` gets the messages and what came with them.
    pub fn read(from: &Path, each: &mut dyn FnMut(Part) -> Result<()>) -> Result<Self> {
        Self::parse(BufReader::new(fs::File::open(from).context("cannot read the file")?), each)
    }

    fn parse(from: impl Read, each: &mut dyn FnMut(Part) -> Result<()>) -> Result<Self> {
        let (settings, result) = parts::read(from, each);
        let value = Value::from(settings);
        match value["ntfly_settings"].as_u64() {
            Some(VERSION | WITH_MESSAGES) => {}
            Some(_) => bail!("This file was made by a newer version of Ntfly. Update Ntfly here first."),
            None => bail!("This is not a file with Ntfly's settings."),
        }
        result.context("This file is damaged")?;
        let mut export: Self =
            serde_json::from_value(value).context("This file is damaged, or made by a newer version of Ntfly")?;
        export.config = export.config.check().context("This file is damaged")?;
        let files = &export.files;
        let size = |name: &Path| name.to_str().and_then(|name| files.get(name)).map_or(0, |file| file.len() as u64);
        let icons = || export.config.servers.iter().flat_map(|s| &s.topics).filter_map(|t| t.icon_image.as_deref());
        // Each topic gets a file of its own, even if many share one here.
        if files.values().any(|file| file.len() as u64 > MAX_SOUND)
            || icons().any(|icon| size(icon) > MAX_ICON)
            || icons().map(size).sum::<u64>() > MAX_ICONS
        {
            bail!("The sounds or pictures in this file are too large.");
        }
        let color = |color: &mut String| {
            let ok = color.strip_prefix('#').is_some_and(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()));
            if !ok {
                color.clear();
            }
        };
        // Anything else that is a path would be opened, perhaps on another computer.
        let sound = |sound: &mut String, otherwise: &str| {
            let ok = match sound.strip_prefix(INSIDE) {
                Some(name) => files.contains_key(name) && has_sound_ending(Path::new(name)),
                None => sound.bytes().all(|b| b.is_ascii_lowercase()),
            };
            if !ok {
                *sound = otherwise.into();
            }
        };
        sound(&mut export.config.popups.sound, "none");
        export.config.rules.iter_mut().for_each(|rule| color(&mut rule.color));
        for server in &mut export.config.servers {
            (server.ca_file, server.client_cert) = (None, None);
            for topic in &mut server.topics {
                color(&mut topic.icon_color);
                sound(&mut topic.sound, "");
                let picture = |name: &str| files.get(name).is_some_and(|picture| picture.starts_with(PNG));
                topic.icon_image = topic.icon_image.take().filter(|name| name.to_str().is_some_and(picture));
                if topic.icon == "image" && topic.icon_image.is_none() {
                    topic.icon.clear();
                }
            }
        }
        Ok(export)
    }

    pub fn preview(&self, here: &Config) -> Preview {
        let mut preview = Preview {
            made: self.made,
            system: self.system.clone(),
            window: self.window.clone(),
            messages: self.has_messages,
            rules: self.new_rules(here).count(),
            settings: self.config.quiet != here.quiet
                || self.config.codes != here.codes
                || self.config.history != here.history
                || self.config.lock != here.lock
                || !self.same_popups(here),
            shorter: Some(self.config.history.clone()).filter(|new| {
                let less = |new: i64, old: i64| new > 0 && (old == 0 || new < old);
                less(new.seconds(), here.history.seconds())
                    || less(new.deleted_seconds(), here.history.deleted_seconds())
            }),
            ..Preview::default()
        };
        for server in &self.config.servers {
            let old = here.servers.iter().find(|s| s.url == server.url);
            if old.is_none() {
                preview.servers.push(server.url.clone());
                if server.auth != Auth::None {
                    preview.logins.push(server.url.clone());
                }
                if self.certificates.contains(&server.url) {
                    preview.certificates.push(server.url.clone());
                }
            }
            for topic in &server.topics {
                let old = old.and_then(|s| s.topics.iter().find(|t| t.name == topic.name));
                preview.locks |= topic.locked;
                preview.topics.push(TopicChange {
                    server: server.url.clone(),
                    name: topic.name.clone(),
                    label: topic.label().to_owned(),
                    change: match old {
                        None => Change::New,
                        Some(old) if self.same_topic(old, &keep_lock(old, topic)) => Change::Same,
                        Some(_) => Change::Changed,
                    },
                    messages: Count::default(),
                });
            }
        }
        preview
    }

    /// The configuration after an import. Servers that are here keep their login and certificates, and
    /// nothing is removed. New icons and sounds go into these folders.
    pub fn merge(&self, here: &Config, topics: bool, settings: bool, icons: &Path, sounds: &Path) -> Result<Config> {
        let mut config = here.clone();
        if settings {
            config.rules.extend(self.new_rules(here).cloned());
            (config.quiet, config.codes) = (self.config.quiet.clone(), self.config.codes.clone());
            (config.history, config.lock) = (self.config.history.clone(), self.config.lock.clone());
            if !self.same_popups(here) {
                config.popups = self.config.popups.clone();
                config.popups.sound = self.place_sound(&here.popups.sound, &config.popups.sound, sounds)?;
            }
        }
        for server in self.config.servers.iter().filter(|_| topics) {
            let at = config.servers.iter().position(|s| s.url == server.url).unwrap_or_else(|| {
                config.servers.push(Server { topics: Vec::new(), ..server.clone() });
                config.servers.len() - 1
            });
            let known = &mut config.servers[at].topics;
            for topic in &server.topics {
                let old = known.iter().position(|t| t.name == topic.name);
                let mut topic = old.map_or_else(|| topic.clone(), |old| keep_lock(&known[old], topic));
                if old.is_some_and(|old| self.same_topic(&known[old], &topic)) {
                    continue;
                }
                let sound = old.map_or("", |old| &known[old].sound);
                topic.sound = self.place_sound(sound, &topic.sound, sounds)?;
                if let Some(name) = &topic.icon_image {
                    let picture = &self.files[name.to_str().unwrap_or_default()];
                    // Each topic has one of its own, which goes when the topic does.
                    topic.icon_image = Some(add_file(icons, "imported.png", picture, false)?);
                }
                match old {
                    Some(old) => known[old] = topic,
                    None => known.push(topic),
                }
            }
        }
        Ok(config)
    }

    /// How long messages are kept with the settings in the file.
    pub fn history(&self) -> &History {
        &self.config.history
    }

    fn new_rules<'a>(&'a self, here: &'a Config) -> impl Iterator<Item = &'a Rule> {
        self.config.rules.iter().filter(|rule| !here.rules.contains(rule))
    }

    fn same_popups(&self, here: &Config) -> bool {
        let (mut old, new) = (here.popups.clone(), &self.config.popups);
        let same = self.same_sound(&old.sound, &new.sound);
        old.sound.clone_from(&new.sound);
        same && old == *new
    }

    fn same_topic(&self, old: &Topic, new: &Topic) -> bool {
        let icon = old.icon_image.as_ref().and_then(|path| read(path, MAX_ICON));
        let new_icon = new.icon_image.as_ref().and_then(|name| self.files.get(name.to_str()?));
        let mut plain = old.clone();
        plain.sound.clone_from(&new.sound);
        plain.icon_image.clone_from(&new.icon_image);
        plain == *new && icon.as_ref() == new_icon && self.same_sound(&old.sound, &new.sound)
    }

    fn same_sound(&self, old: &str, new: &str) -> bool {
        match new.strip_prefix(INSIDE) {
            Some(name) => {
                Path::new(old).is_absolute() && read(Path::new(old), MAX_SOUND).as_ref() == self.files.get(name)
            }
            None => old == new,
        }
    }

    fn place_sound(&self, old: &str, new: &str, folder: &Path) -> Result<String> {
        let Some(name) = new.strip_prefix(INSIDE) else { return Ok(new.to_owned()) };
        if self.same_sound(old, new) {
            return Ok(old.to_owned());
        }
        let path = add_file(folder, name, &self.files[name], true)?;
        Ok(path.to_str().context("the folder for sounds has an unusual name")?.to_owned())
    }
}

/// The topic as it is in the file, but still locked if it is locked here.
fn keep_lock(old: &Topic, new: &Topic) -> Topic {
    let mut topic = new.clone();
    if old.locked {
        topic.locked_popup_text = old.locked_popup_text && (new.locked_popup_text || !new.locked);
        topic.locked = true;
    }
    topic
}

fn read(path: &Path, most: u64) -> Option<Vec<u8>> {
    let about = fs::metadata(path).ok().filter(|about| about.is_file() && about.len() <= most);
    about.and_then(|_| fs::read(path).ok())
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn has_sound_ending(path: &Path) -> bool {
    path.extension().is_some_and(|e| SOUNDS.iter().any(|sound| e.eq_ignore_ascii_case(sound)))
}

/// Puts a sound among the files, and returns what to call it in the configuration.
fn add_sound(files: &mut BTreeMap<String, Vec<u8>>, path: &Path) -> Option<String> {
    let sound = read(path, MAX_SOUND).filter(|_| has_sound_ending(path))?;
    let name = (1..).map(|i| numbered(&file_name(path), i)).find(|name| !files.contains_key(name))?;
    files.insert(name.clone(), sound);
    Some(format!("{INSIDE}{name}"))
}

/// `a.wav`, `a-2.wav` and so on, with only such signs as every system allows in a name.
fn numbered(name: &str, i: usize) -> String {
    let plain = |c: char| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')') { c } else { '_' };
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, ""));
    let stem: String = stem.chars().map(plain).take(60).collect();
    let ending: String = ending.chars().filter(char::is_ascii_alphanumeric).take(5).collect();
    if i == 1 { format!("{stem}.{ending}") } else { format!("{stem}-{i}.{ending}") }
}

/// Writes a new file. With `share`, one that is there already and holds the same will do.
fn add_file(folder: &Path, name: &str, content: &[u8], share: bool) -> Result<std::path::PathBuf> {
    fs::create_dir_all(folder).with_context(|| format!("cannot create {}", folder.display()))?;
    let mut paths = (1..).map(|i| folder.join(numbered(name, i)));
    let path = paths.find(|path| !path.exists() || share && fs::read(path).is_ok_and(|old| old == content));
    let path = path.context("there is no name left")?;
    fs::write(&path, content).with_context(|| format!("cannot write {}", path.display()))?;
    Ok(path)
}

/// Files as text, in the usual way for JSON.
mod base64 {
    use std::collections::BTreeMap;

    use base64::{Engine, prelude::BASE64_STANDARD};
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    pub fn serialize<S: Serializer>(files: &BTreeMap<String, Vec<u8>>, to: S) -> Result<S::Ok, S::Error> {
        let texts: BTreeMap<_, _> = files.iter().map(|(name, file)| (name, BASE64_STANDARD.encode(file))).collect();
        texts.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<String, Vec<u8>>, D::Error> {
        let texts = BTreeMap::<String, String>::deserialize(from)?;
        let decode = |(name, text)| Ok((name, BASE64_STANDARD.decode::<String>(text).map_err(D::Error::custom)?));
        texts.into_iter().map(decode).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("ntfly-transfer-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn parse(value: &Value) -> Result<Export> {
        Export::parse(value.to_string().as_bytes(), &mut |_| Ok(()))
    }

    /// Settings with everything that needs care.
    fn full(dir: &Path) -> Config {
        fs::write(dir.join("door bell.wav"), b"RIFF bell").unwrap();
        fs::write(dir.join("a.png"), [PNG, b"icon"].concat()).unwrap();
        let mut config = Config::parse(
            "[quiet]\non = true\n[history]\ndays = 7\n[[rule]]\nwords = \"fire\"\ndo = \"always\"\n\
             [[server]]\nurl = \"https://a.example\"\nauth = \"password\"\nusername = \"me\"\n\
             ca_file = \"/home/me/ca.pem\"\nclient_cert = \"/home/me/key.pem\"\n\
             [[server.topic]]\nname = \"one\"\ndisplay_name = \"One\"\nicon = \"image\"\nlocked = true\n\
             [[server.topic]]\nname = \"two\"\n",
        )
        .unwrap();
        config.popups.sound = dir.join("door bell.wav").to_str().unwrap().into();
        config.servers[0].topics[0].sound = config.popups.sound.clone();
        config.servers[0].topics[0].icon_image = Some(dir.join("a.png"));
        config
    }

    #[test]
    fn refuses_what_is_too_large() {
        use ::base64::{Engine, prelude::BASE64_STANDARD};
        let file = |size: u64, topics: usize| {
            let picture = [PNG, &vec![0; size as usize - PNG.len()]].concat();
            let topics: Vec<_> = (0..topics).map(|i| json!({"name": format!("t{i}"), "icon_image": "a.png"})).collect();
            let config = json!({"server": [{"url": "https://a.example", "topic": topics}]});
            let files = json!({"a.png": BASE64_STANDARD.encode(picture)});
            parse(
                &json!({"ntfly_settings": VERSION, "made": 1, "system": "linux", "config": config, "window": {}, "files": files}),
            )
        };
        file(MAX_ICON, 2).unwrap();
        assert!(file(MAX_ICON + 1, 1).is_err() && file(MAX_ICON, 201).is_err());
    }

    #[test]
    fn brings_everything_to_another_computer() {
        let (from, to) = (folder("from"), folder("to"));
        let there = full(&from);
        let (export, left_out) = Export::new(&there, json!({"theme": "darkly"}), 5);
        assert!(left_out.is_empty());
        let file = from.join("export.json");
        export.write(fs::File::create(&file).unwrap()).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        for private in ["pem", from.to_str().unwrap(), "/home"] {
            assert!(!text.contains(private), "{private} is in {text}");
        }

        let export = Export::read(&file, &mut |_| Ok(())).unwrap();
        let here = Config::default();
        let preview = export.preview(&here);
        let url = vec!["https://a.example".to_owned()];
        assert_eq!((&preview.servers, &preview.logins, &preview.certificates), (&url, &url, &url));
        assert!(preview.topics.iter().all(|t| t.change == Change::New) && preview.topics[0].label == "One");
        assert!(preview.settings && preview.locks && preview.rules == 1);
        assert_eq!((preview.shorter.unwrap().days, preview.window), (7, json!({"theme": "darkly"})));

        let (icons, sounds) = (to.join("icons"), to.join("sounds"));
        let merged = export.merge(&here, true, true, &icons, &sounds).unwrap();
        let topic = &merged.servers[0].topics[0];
        assert_eq!(fs::read(topic.icon_image.as_ref().unwrap()).unwrap(), [PNG, b"icon"].concat());
        assert_eq!(topic.sound, sounds.join("door bell.wav").to_str().unwrap());
        assert_eq!((&merged.popups.sound, topic.locked), (&topic.sound, true));
        let server = &merged.servers[0];
        assert_eq!((&server.ca_file, server.auth, server.username.as_deref()), (&None, Auth::Password, Some("me")));
        assert_eq!((&merged.quiet, &merged.history, &merged.rules), (&there.quiet, &there.history, &there.rules));

        // A second time, there is nothing to do.
        let again = export.preview(&merged);
        assert!(again.topics.iter().all(|t| t.change == Change::Same));
        assert!(!again.settings && again.servers.is_empty() && again.rules == 0 && again.shorter.is_none());
        assert_eq!(export.merge(&merged, true, true, &icons, &sounds).unwrap(), merged);
        assert_eq!(fs::read_dir(&icons).unwrap().count(), 1);
        fs::remove_dir_all(from).unwrap();
        fs::remove_dir_all(to).unwrap();
    }

    #[test]
    fn keeps_what_is_only_here() {
        let dir = folder("keeps");
        let (export, _) = Export::new(&full(&dir), Value::Null, 5);
        let mut here = full(&dir);
        let server = &mut here.servers[0];
        (server.auth, server.username) = (Auth::Token, None);
        server.topics[1].name = "three".into();
        server.topics[0].display_name = "Mine".into();
        here.rules[0].words = "smoke".into();
        let merged = export.merge(&here, true, true, &dir, &dir).unwrap();
        let server = &merged.servers[0];
        assert_eq!((server.auth, &server.ca_file), (Auth::Token, &here.servers[0].ca_file));
        let names: Vec<_> = server.topics.iter().map(|t| t.label()).collect();
        assert_eq!((names, merged.rules.len()), (vec!["One", "three", "two"], 2));
        // Only one part of it.
        assert_eq!(export.merge(&here, false, false, &dir, &dir).unwrap(), here);
        assert_eq!(export.merge(&here, false, true, &dir, &dir).unwrap().servers, here.servers);
        assert_eq!(export.merge(&here, true, false, &dir, &dir).unwrap().rules, here.rules);

        // A file must not take a lock away.
        let mut open = full(&dir);
        (open.servers[0].topics[0].locked, open.servers[0].topics[0].locked_popup_text) = (false, true);
        let merged = Export::new(&open, Value::Null, 5).0.merge(&here, true, true, &dir, &dir).unwrap();
        let topic = &merged.servers[0].topics[0];
        assert!(topic.locked && !topic.locked_popup_text);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn leaves_out_what_cannot_be_read() {
        let mut config = Config::default();
        let missing = env::temp_dir().join("ntfly-missing.wav");
        config.popups.sound = missing.to_str().unwrap().into();
        let (export, left_out) = Export::new(&config, Value::Null, 5);
        assert_eq!((left_out, export.config.popups.sound.as_str()), (vec!["ntfly-missing.wav".into()], "none"));
    }

    #[test]
    fn trusts_no_file() {
        assert!(Export::parse(&b"\x89PNG"[..], &mut |_| Ok(())).unwrap_err().to_string().contains("not a file with"));
        assert!(parse(&json!({"some": "json"})).unwrap_err().to_string().contains("not a file with"));
        assert!(parse(&json!({"ntfly_settings": 3})).unwrap_err().to_string().contains("newer"));
        assert!(parse(&json!({"ntfly_settings": 1})).is_err());
        let with = |config: Value| {
            let files = json!({"x.exe": "QQ==", "../y.wav": "QQ==", "no.png": "QQ=="});
            parse(&json!({"ntfly_settings": 1, "made": 1, "system": "x", "config": config, "files": files}))
        };
        assert!(with(json!({"server": [{"url": "https://a", "topic": [{"name": "../b"}]}]})).is_err());
        for sound in ["/etc/passwd", r"\\evil.example\share\a.wav", "file:none.wav", "file:x.exe", "../a.wav"] {
            assert_eq!(with(json!({"popups": {"sound": sound}})).unwrap().config.popups.sound, "none", "{sound}");
        }
        let topic = json!({"name": "t", "icon": "image", "icon_image": r"\\evil.example\a.png", "icon_color": "red"});
        let other = json!({"name": "u", "icon_image": "no.png"});
        let server = json!({"url": "https://a", "ca_file": "/x", "client_cert": "/y", "topic": [topic, other]});
        let server = with(json!({"server": [server]})).unwrap().config.servers.remove(0);
        assert_eq!(server.topics, [Topic::new("t"), Topic::new("u")]);
        assert_eq!((server.ca_file, server.client_cert), (None, None));

        // A name cannot lead out of the folder.
        let dir = folder("trust");
        let export = with(json!({"popups": {"sound": "file:../y.wav"}})).unwrap();
        let sound = export.merge(&Config::default(), true, true, &dir, &dir).unwrap().popups.sound;
        assert_eq!(Path::new(&sound).parent(), Some(dir.as_path()));
        fs::remove_dir_all(dir).unwrap();
    }
}
