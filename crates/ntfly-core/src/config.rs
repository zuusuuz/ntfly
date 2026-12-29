//! The configuration file, `ntfly/config.toml` in the user's config folder.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub popups: Popups,
    pub history: History,
    #[serde(rename = "server")]
    pub servers: Vec<Server>,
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
        }
    }

    pub fn is_muted(&self, now: i64) -> bool {
        self.muted || now < self.muted_until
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
    /// Say only which topic has a new message, for a screen that others can see.
    pub hide_text: bool,
}

impl Default for Popups {
    fn default() -> Self {
        Self {
            markdown: Markdown::Auto,
            sound: "none".into(),
            sound_priority: lowest(),
            min_priority: lowest(),
            hide_text: false,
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
        let new = path.with_extension("toml.new");
        fs::write(&new, format!("# Ntfly rewrites this file when you change something in its window.\n\n{text}"))
            .and_then(|()| fs::rename(&new, path))
            .with_context(|| format!("cannot write {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut config: Self = toml::from_str(text)?;
        for server in &mut config.servers {
            server.normalize()?;
        }
        for (i, server) in config.servers.iter().enumerate() {
            if config.servers[..i].iter().any(|other| other.url == server.url) {
                bail!("{} is listed twice", server.url);
            }
        }
        Ok(config)
    }
}

impl Server {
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
    fn mutes_for_a_while() {
        let mut topic = Topic::new("t");
        assert!(!topic.is_muted(100));
        topic.muted_until = 101;
        assert!(topic.is_muted(100) && !topic.is_muted(101));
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
