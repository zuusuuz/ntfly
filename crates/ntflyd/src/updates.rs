//! Looks for a newer version of Ntfly.

use std::{cell::RefCell, fs, path::PathBuf, time::Duration};

use anyhow::{Context, Result, bail};
use reqwest::{Client, header, redirect};
use serde_json::{Value, json};

/// Tells the newest version that was published, and neither drafts nor previews.
const LATEST: &str = "https://api.github.com/repos/zuusuuz/ntfly/releases/latest";
/// Far above the description of any release.
const MAX_ANSWER: usize = 1024 * 1024;

/// What is known about the newest version. It is kept in a file, so that a restart is no reason to ask again.
pub struct Updates {
    file: PathBuf,
    known: RefCell<Known>,
}

#[derive(Clone, Default)]
struct Known {
    /// When GitHub was last asked and answered.
    checked: i64,
    latest: String,
    /// The version that a popup was shown for.
    announced: String,
}

impl Updates {
    pub fn load(file: PathBuf) -> Self {
        // Without it, or with a damaged one, the next check makes it anew.
        let value: Value = fs::read(&file).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default();
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        let known = Known {
            checked: value["checked"].as_i64().unwrap_or(0),
            latest: text("latest"),
            announced: text("announced"),
        };
        Self { file, known: RefCell::new(known) }
    }

    pub fn checked(&self) -> i64 {
        self.known.borrow().checked
    }

    /// The newest version, as far as it is known. It can be the one that runs.
    pub fn latest(&self) -> String {
        self.known.borrow().latest.clone()
    }

    /// The version to show a popup for, if the user does not know of it yet.
    pub fn news(&self) -> Option<String> {
        let known = self.known.borrow();
        (is_newer(&known.latest, ntfly_core::VERSION) && known.latest != known.announced).then(|| known.latest.clone())
    }

    pub fn set_announced(&self, version: &str) -> Result<()> {
        self.known.borrow_mut().announced = version.to_owned();
        self.save()
    }

    /// Asks GitHub. It learns our address and version, as from any program that loads something there.
    pub async fn check(&self, now: i64) -> Result<()> {
        let client = Client::builder()
            .user_agent(concat!("ntfly/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            .redirect(redirect::Policy::none())
            .build()?;
        let request = client.get(LATEST).header(header::ACCEPT, "application/vnd.github+json");
        let mut response = request.send().await.map_err(reqwest::Error::without_url).context("cannot reach GitHub")?;
        if !response.status().is_success() {
            bail!("GitHub answered {}", response.status());
        }
        let mut answer = Vec::new();
        while let Some(part) = response.chunk().await.map_err(reqwest::Error::without_url)? {
            answer.extend_from_slice(&part);
            if answer.len() > MAX_ANSWER {
                bail!("GitHub sent too much");
            }
        }
        let latest = version(&answer).context("GitHub named no version")?;
        {
            let mut known = self.known.borrow_mut();
            (known.checked, known.latest) = (now, latest);
        }
        self.save()
    }

    fn save(&self) -> Result<()> {
        let known = self.known.borrow().clone();
        let json = json!({ "checked": known.checked, "latest": known.latest, "announced": known.announced });
        let new = self.file.with_extension("new");
        fs::write(&new, json.to_string())
            .and_then(|()| fs::rename(&new, &self.file))
            .with_context(|| format!("cannot write {}", self.file.display()))
    }
}

/// The page of a version, which has its files and what changed.
pub fn page(version: &str) -> String {
    format!("https://github.com/zuusuuz/ntfly/releases/tag/v{version}")
}

/// Takes only what looks like a version, because it becomes part of an address.
fn version(answer: &[u8]) -> Option<String> {
    let answer: Value = serde_json::from_slice(answer).ok()?;
    let version = answer["tag_name"].as_str()?.strip_prefix('v')?;
    let parts: Vec<&str> = version.split('.').collect();
    let fits = |part: &&str| (1..=6).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
    (parts.len() == 3 && parts.iter().all(fits)).then(|| version.to_owned())
}

/// Versions are like `0.2.0`, or `0.2.0.r150.g4a10532` if they were made between two releases.
fn is_newer(version: &str, than: &str) -> bool {
    let numbers = |version: &str| -> Vec<u32> {
        let version = version.split(".g").next().unwrap_or_default();
        version.split('.').map(|part| part.trim_start_matches('r').parse().unwrap_or(0)).collect()
    };
    numbers(version) > numbers(than)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        for (version, than) in [
            ("0.10.0", "0.9.9"),
            ("0.3.0", "0.2.0.r150.g4a10532"),
            ("0.2.0.r150.g4a10532", "0.2.0"),
            ("0.2.0.r150.g4a10532", "0.2.0.r99.g9999999"),
            ("1.0.0", "0.9.0"),
        ] {
            assert!(is_newer(version, than) && !is_newer(than, version), "{version} {than}");
        }
        assert!(!is_newer("0.2.0", "0.2.0") && !is_newer("", "0.2.0"));
    }

    #[test]
    fn takes_only_versions() {
        let named = |tag: &str| version(json!({ "tag_name": tag }).to_string().as_bytes());
        assert_eq!(named("v0.3.0").as_deref(), Some("0.3.0"));
        for tag in ["0.3.0", "v0.3", "v0.3.0/../x", "v0.3.0-beta", "v0..0", "v1.2.3.4", "flatpak"] {
            assert_eq!(named(tag), None, "{tag}");
        }
        assert!(version(b"{}").is_none() && version(b"<html>").is_none());
    }

    #[test]
    fn tells_of_a_version_once() {
        let file = std::env::temp_dir().join(format!("ntfly-updates-{}.json", std::process::id()));
        fs::write(&file, r#"{"checked": 5, "latest": "999.0.0", "announced": "0.1.0"}"#).unwrap();
        let updates = Updates::load(file.clone());
        assert_eq!((updates.checked(), updates.news().as_deref()), (5, Some("999.0.0")));
        updates.set_announced("999.0.0").unwrap();
        assert_eq!((updates.news(), Updates::load(file.clone()).news()), (None, None));
        fs::write(&file, "damaged").unwrap();
        assert_eq!(Updates::load(file.clone()).checked(), 0);
        fs::remove_file(&file).unwrap();
    }
}
