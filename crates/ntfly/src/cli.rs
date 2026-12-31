//! Sends from a terminal, without opening the window.

use std::{ffi::OsString, path::PathBuf};

use anyhow::{Context, Result, bail};
use ntfly_core::api::Publish;
use serde_json::{Value, json};

use crate::service;

pub const HELP: &str = "\
Ntfly receives and sends ntfy notifications.

ntfly                              Open the window
ntfly --send FILE                  Open the window and choose a topic to send the file to
ntfly --send FILE --to TOPIC       Send the file right away
ntfly --message TEXT --to TOPIC    Send a message right away

TOPIC is the name or the friendly name of one of your topics, in upper or lower case.
If two servers have a topic of that name, put the server in front: ntfy.example.com/TOPIC

Can be added when sending with --to:
  --message TEXT     The text to send, also together with a file
  --title TEXT       The title
  --tags TAGS        Tags or emoji names, separated by commas: warning,backup
  --priority LEVEL   min, low, default, high or urgent, or 1 to 5

Other options:
  --help             Show this help
  --version          Show the version";

/// What the user typed after `ntfly`.
#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    /// Opens the window: at a topic of a server, with something to search for.
    Open {
        server: String,
        topic: String,
        search: String,
    },
    /// Opens the window to choose where to send a file.
    Choose(PathBuf),
    Send {
        to: String,
        publish: Box<Publish>,
    },
}

pub fn read(arguments: impl Iterator<Item = OsString>) -> Result<Command> {
    let mut arguments = arguments.peekable();
    let mut places = Vec::new();
    let mut publish = Publish::default();
    let mut to = None;
    let mut options = Vec::new();
    while let Some(argument) = arguments.next() {
        let text = argument.to_string_lossy().into_owned();
        // Also takes --to=photos.
        let (name, mut given) = match text.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name.to_owned(), Some(OsString::from(value))),
            _ => (text.clone(), None),
        };
        if !name.starts_with('-') {
            places.push(text);
            continue;
        }
        let mut value = || {
            let next = given.take().or_else(|| arguments.next());
            next.with_context(|| format!("something is missing after {name}"))
        };
        let words = |value: OsString| value.to_string_lossy().into_owned();
        match name.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--send" => publish.file = Some(value()?.into()),
            "--to" => to = Some(words(value()?)),
            "--message" => publish.message = words(value()?),
            "--title" => publish.title = words(value()?),
            "--tags" => {
                let tags = words(value()?);
                publish.tags = tags.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned).collect();
            }
            "--priority" => publish.priority = priority(&words(value()?))?,
            _ => bail!("there is no option {name}; see ntfly --help"),
        }
        options.push(name);
    }
    if options.is_empty() {
        let mut places = places.into_iter();
        let mut next = || places.next().unwrap_or_default();
        return Ok(Command::Open { server: next(), topic: next(), search: next() });
    }
    if let Some(place) = places.first() {
        bail!("“{place}” belongs to no option; put quotes around text with spaces");
    }
    match (to, publish.file.take()) {
        (None, Some(file)) if options == ["--send"] => Ok(Command::Choose(file)),
        (None, _) => bail!("--to is missing, which says what topic to send to"),
        (Some(_), None) if publish.message.is_empty() => bail!("there is nothing to send; add --send or --message"),
        (Some(to), file) => {
            publish.file = file;
            Ok(Command::Send { to, publish: Box::new(publish) })
        }
    }
}

fn priority(text: &str) -> Result<u8> {
    let names: [&[&str]; 5] =
        [&["1", "min"], &["2", "low"], &["3", "default"], &["4", "high"], &["5", "max", "urgent"]];
    let found = names.iter().position(|names| names.contains(&text.to_lowercase().as_str()));
    let level = found.context("the priority must be min, low, default, high or urgent, or 1 to 5")?;
    Ok(level as u8 + 1)
}

/// Sends, and returns what to tell the user.
pub fn send(to: &str, mut publish: Publish) -> Result<String> {
    if let Some(file) = &publish.file {
        let path = std::path::absolute(file)?;
        let about = std::fs::metadata(&path).with_context(|| format!("cannot send {}", file.display()))?;
        if !about.is_file() {
            bail!("cannot send {}: only single files can be sent", file.display());
        }
        publish.file = Some(path);
    }
    service::ask_once(async |ask| {
        let state: Value = serde_json::from_str(&ask(json!({ "do": "state" })).await?)?;
        let label;
        (publish.server, publish.topic, label) = find(&state, to)?;
        let mut request = serde_json::to_value(&publish)?;
        request["do"] = "publish".into();
        ask(request).await?;
        Ok(format!("Sent to {label}"))
    })
}

/// The server, the name and the label of the topic that the user means.
fn find(state: &Value, to: &str) -> Result<(String, String, String)> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let to = to.trim().trim_start_matches("https://").trim_start_matches("http://").to_lowercase();
    let mut topics = Vec::new();
    for server in state["servers"].as_array().into_iter().flatten() {
        let url = text(&server["server"]["url"]);
        for topic in server["topics"].as_array().into_iter().flatten() {
            topics.push((url.clone(), text(&topic["name"]), text(&topic["display_name"])));
        }
    }
    let host = |url: &str| url.split_once("://").map_or(url, |(_, host)| host).to_lowercase();
    // Names are told apart by upper and lower case, so one that fits exactly is meant.
    let named = |(url, name, label): &&(String, String, String)| {
        let (name, label) = (name.to_lowercase(), label.to_lowercase());
        name == to
            || label == to
            || to.strip_prefix(&format!("{}/", host(url))).is_some_and(|t| t == name || t == label)
    };
    let found: Vec<_> = topics.iter().filter(named).collect();
    let (url, name, label) = match found[..] {
        [one] => one,
        [] if topics.is_empty() => bail!("you have no topics yet; add one in the window first"),
        [] => {
            let known = topics.iter().map(|(_, name, label)| {
                if label.is_empty() || label == name { format!("  {name}") } else { format!("  {name} ({label})") }
            });
            bail!("you have no topic “{to}”. Your topics:\n{}", known.collect::<Vec<_>>().join("\n"))
        }
        _ => {
            let places = found.iter().map(|(url, name, _)| format!("  {}/{name}", host(url)));
            bail!("several topics fit “{to}”. Choose one of:\n{}", places.collect::<Vec<_>>().join("\n"))
        }
    };
    Ok((url.clone(), name.clone(), if label.is_empty() { name.clone() } else { label.clone() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(line: &[&str]) -> Result<Command> {
        read(line.iter().map(OsString::from))
    }

    #[test]
    fn reads_arguments() {
        assert_eq!(of(&["--send", "a b.txt"]).unwrap(), Command::Choose("a b.txt".into()));
        let open = Command::Open { server: "https://x".into(), topic: "t".into(), search: String::new() };
        assert_eq!(of(&["https://x", "t"]).unwrap(), open);
        let Command::Send { to, publish } =
            of(&["--send", "f", "--to=photos", "--tags", "a, b", "--priority", "High"]).unwrap()
        else {
            panic!("not sent")
        };
        assert_eq!((to.as_str(), publish.tags.len(), publish.priority), ("photos", 2, 4));
        assert_eq!(publish.file, Some("f".into()));
        for wrong in [
            &["--send"][..],
            &["--to", "x"],
            &["--message", "x"],
            &["--sned", "x"],
            &["--to", "x", "--message", "a", "b"],
        ] {
            assert!(of(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn finds_topics() {
        let topic = |name: &str, label: &str| json!({ "name": name, "display_name": label });
        let state = json!({ "servers": [
            { "server": { "url": "https://one.example" }, "topics": [topic("photos", "Storage box"), topic("same", "")] },
            { "server": { "url": "https://two.example:81" }, "topics": [topic("same", "")] },
        ] });
        for name in ["photos", "PHOTOS", "storage BOX", "one.example/photos", "https://one.example/photos"] {
            assert_eq!(find(&state, name).unwrap().2, "Storage box");
        }
        assert_eq!(find(&state, "two.example:81/same").unwrap().0, "https://two.example:81");
        assert!(find(&state, "same").unwrap_err().to_string().contains("one.example/same"));
        assert!(find(&state, "nothing").unwrap_err().to_string().contains("photos (Storage box)"));
    }
}
