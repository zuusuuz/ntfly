//! The log file, for finding out why something does not work. It is off until the user turns it on.
//!
//! People attach it to reports that everybody can read. So it never has the text of a message or a login in it,
//! and servers and topics only have numbers, because whoever knows a topic's name can often read it.

use std::{
    env,
    fmt::Display,
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use crate::config::Config;

pub const FILE: &str = "ntfly.log";
/// The file is never larger than this. When it is full, the older half goes.
const MAX: u64 = 5 * 1024 * 1024;
/// Longer lines are cut off.
const MAX_LINE: usize = 1000;

struct Log {
    /// "service" or "window", which both write into the same file.
    program: &'static str,
    path: PathBuf,
    /// What is worth knowing about this program and the system.
    about: String,
    on: bool,
    /// Whether the configuration was read before.
    followed: bool,
    names: Names,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

fn log() -> MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Says who writes, and where. Nothing is written before [`follow`] turns it on.
pub fn prepare(program: &'static str, folder: &Path, about: String) {
    *log() = Some(Log { program, path: folder.join(FILE), about, on: false, followed: false, names: Names::default() });
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        usual(panic);
        // Its text can hold anything that the program worked with. The place is enough to find it.
        if let (Ok(log), Some(place)) = (LOG.try_lock(), panic.location())
            && let Some(log) = log.as_ref().filter(|log| log.on)
        {
            log.write(&format!("crashed at {place}"));
        }
    }));
}

/// Turns the log on or off, as the configuration says, and learns which names to leave out.
pub fn follow(config: &Config) {
    let mut log = log();
    let Some(log) = log.as_mut() else { return };
    if config.log.on {
        log.names = Names::new(config);
    }
    if config.log.on != log.on {
        if config.log.on {
            log.write(&format!("{}, {}", if log.followed { "log turned on" } else { "started" }, log.about));
        } else {
            log.write("log turned off");
        }
        log.on = config.log.on;
    }
    log.followed = true;
}

/// Writes a line. The text must be our own: what came from elsewhere goes through [`problem`].
pub fn note(text: impl Display) {
    if let Some(log) = log().as_ref().filter(|log| log.on) {
        log.write(&text.to_string());
    }
}

/// Writes that something did not work. Whatever could be private is taken out of `why`.
pub fn problem(what: &str, why: impl Display) {
    if let Some(log) = log().as_ref().filter(|log| log.on) {
        log.write(&format!("{what}: {}", log.names.clean(&why.to_string(), true)));
    }
}

/// Writes what Qt says. The names that it puts between quotes are of its own parts, and tell what is missing.
pub fn qt(why: &str) {
    if let Some(log) = log().as_ref().filter(|log| log.on) {
        log.write(&format!("Qt: {}", log.names.clean(why, false)));
    }
}

/// What a server and a topic are called in the log. Without a topic, it is the server alone.
pub fn place(server: &str, topic: &str) -> String {
    log().as_ref().map(|log| log.names.place(server, topic)).unwrap_or_default()
}

/// Deletes the file. If the log is on, it starts anew.
pub fn delete() -> io::Result<()> {
    let log = log();
    let Some(log) = log.as_ref() else { return Ok(()) };
    match std::fs::remove_file(&log.path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    if log.on {
        log.write(&format!("log deleted and started anew, {}", log.about));
    }
    Ok(())
}

/// Where the log is, if there is one.
pub fn file() -> Option<PathBuf> {
    log().as_ref().map(|log| log.path.clone()).filter(|path| path.exists())
}

impl Log {
    fn write(&self, text: &str) {
        let text: String = text.chars().take(MAX_LINE).map(|c| if c.is_control() { ' ' } else { c }).collect();
        // There is nobody to tell if this fails.
        let _ = append(&self.path, &format!("{} {}: {text}\n", now(), self.program), MAX);
    }
}

fn append(path: &Path, line: &str, max: u64) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // The other program may be writing, too. Where files cannot be locked, a line may get lost.
    let _ = file.lock();
    if file.metadata()?.len() + line.len() as u64 > max {
        drop_older(&mut file, max / 2)?;
    }
    file.seek(SeekFrom::End(0))?;
    file.write_all(line.as_bytes())
}

/// Keeps the last `keep` bytes, from the start of a line on. It needs no second file and little memory.
fn drop_older(file: &mut File, keep: u64) -> io::Result<()> {
    let mut from = file.metadata()?.len().saturating_sub(keep);
    let mut to = 0;
    let mut buffer = vec![0; 64 * 1024];
    let mut started = false;
    loop {
        file.seek(SeekFrom::Start(from))?;
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return file.set_len(to);
        }
        from += read as u64;
        let mut part = &buffer[..read];
        if !started {
            let Some(end) = part.iter().position(|&b| b == b'\n') else { continue };
            (part, started) = (&part[end + 1..], true);
        }
        file.seek(SeekFrom::Start(to))?;
        file.write_all(part)?;
        to += part.len() as u64;
    }
}

/// The time here, as messages show it. SQLite knows the time zone on every system.
fn now() -> String {
    let time = rusqlite::Connection::open_in_memory()
        .and_then(|db| db.query_row("SELECT strftime('%Y-%m-%d %H:%M:%f', 'now', 'localtime')", [], |row| row.get(0)));
    time.unwrap_or_default()
}

/// What must not be in the log, and what stands there instead.
#[derive(Default)]
struct Names {
    /// The servers' addresses and their topics, in the order of the settings.
    servers: Vec<(String, Vec<String>)>,
    /// The longest first, so that one that is part of another does not get in its way.
    hidden: Vec<(String, String)>,
}

impl Names {
    fn new(config: &Config) -> Self {
        let servers: Vec<_> =
            config.servers.iter().map(|s| (s.url.clone(), s.topics.iter().map(|t| t.name.clone()).collect())).collect();
        let mut names = Self { servers, hidden: Vec::new() };
        let mut hide = |name: &str, instead: &str| {
            if !name.is_empty() {
                names.hidden.push((name.to_owned(), instead.to_owned()));
            }
        };
        for (i, server) in config.servers.iter().enumerate() {
            let number = format!("server {}", i + 1);
            let host = server.url.split_once("://").map_or(&*server.url, |(_, host)| host);
            hide(host, &number);
            hide(host.split([':', '/']).next().unwrap_or_default(), &number);
            hide(server.username.as_deref().unwrap_or_default(), "(username)");
            for (j, topic) in server.topics.iter().enumerate() {
                let number = format!("{number} topic {}", j + 1);
                hide(&topic.name, &number);
                hide(topic.label(), &number);
            }
        }
        for home in ["HOME", "USERPROFILE"] {
            hide(&env::var(home).unwrap_or_default(), "~");
        }
        names.hidden.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        names
    }

    fn place(&self, server: &str, topic: &str) -> String {
        let Some(at) = self.servers.iter().position(|(url, _)| url == server) else { return "unknown server".into() };
        match self.servers[at].1.iter().position(|name| name == topic) {
            Some(number) => format!("server {} topic {}", at + 1, number + 1),
            None => format!("server {}", at + 1),
        }
    }

    /// Takes out everything that could be private, also if that is more than needed.
    fn clean(&self, text: &str, quoted: bool) -> String {
        // Further lines are mostly the part of a file where something is wrong.
        let text = text.lines().next().unwrap_or_default();
        let text = if quoted { without_quoted(text) } else { text.to_owned() };
        let text = self.without_addresses(&text);
        let text = self.hidden.iter().fold(text, |text, (name, instead)| replace_word(&text, name, instead));
        without_tokens(&without_files(&text))
    }

    /// Addresses can have a login or a file's secret name in them. Of a server that is set up, its number stays.
    fn without_addresses(&self, text: &str) -> String {
        let mut clean = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("://") {
            let start = rest[..at].rfind(|c: char| !c.is_ascii_alphanumeric()).map_or(0, |i| {
                // The character before can take several bytes.
                i + rest[i..].chars().next().map_or(1, char::len_utf8)
            });
            let end =
                rest[at..].find(|c: char| c.is_whitespace() || "\"'<>`".contains(c)).map_or(rest.len(), |i| at + i);
            let address = &rest[start..end];
            // What ends a sentence or brackets around it are not part of it.
            let bare = address.trim_end_matches([')', ']', ',', '.', ':', ';']);
            let server = self.servers.iter().position(|(url, _)| {
                bare.strip_prefix(url.as_str()).is_some_and(|path| path.is_empty() || path.starts_with(['/', '?']))
            });
            clean += &rest[..start];
            clean += &server.map_or("(address)".to_owned(), |at| format!("(address on server {})", at + 1));
            clean += &address[bare.len()..];
            rest = &rest[end..];
        }
        clean + rest
    }
}

/// Programs put what they did not expect between quotes, which can be a part of a message.
fn without_quoted(text: &str) -> String {
    let mut clean = String::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        clean.push(letter);
        if letter == '"' {
            clean += "…\"";
            while let Some(inside) = letters.next() {
                match inside {
                    '\\' => drop(letters.next()),
                    '"' => break,
                    _ => {}
                }
            }
        }
    }
    clean
}

/// Replaces a name, but not a part of a longer word.
fn replace_word(text: &str, name: &str, instead: &str) -> String {
    let inside = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut clean = String::new();
    let mut from = 0;
    for at in 0..text.len() {
        let end = at + name.len();
        // Programs write names of computers in small letters, whatever the user wrote.
        if !text.get(at..end).is_some_and(|part| part.eq_ignore_ascii_case(name)) {
            continue;
        }
        let alone =
            !text[..at].chars().next_back().is_some_and(inside) && !text[end..].chars().next().is_some_and(inside);
        if alone && at >= from {
            clean += &text[from..at];
            clean += instead;
            from = end;
        }
    }
    clean + &text[from..]
}

/// Access tokens of ntfy start with `tk_`, and those that other gates in front of it use mostly with `eyJ`.
fn without_tokens(text: &str) -> String {
    let without = |text: &str, start: &str, more: &str| {
        let mut parts = text.split(start);
        let mut clean = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            clean += "(token)";
            clean += part.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || more.contains(c));
        }
        clean
    };
    without(&without(text, "tk_", ""), "eyJ", "._-")
}

/// The user's own files have telling names. Those of programs are in folders that begin with a dot, or in `AppData`.
fn without_files(text: &str) -> String {
    let mut parts = text.split("~");
    let mut clean = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let inside = part.strip_prefix(['/', '\\']);
        if inside.is_some_and(|path| !path.starts_with('.') && !path.starts_with("AppData")) {
            let end = part.find(|c: char| "\"'<>`:".contains(c)).unwrap_or(part.len());
            clean += "~/(file)";
            clean += &part[end..];
        } else {
            clean.push('~');
            clean += part;
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        let config = "[[server]]\nurl = \"https://ntfy.home.example\"\nauth = \"password\"\nusername = \"anna\"\n\
            [[server.topic]]\nname = \"door\"\n[[server.topic]]\nname = \"door-back\"\ndisplay_name = \"Back door\"\n\
            [[server]]\nurl = \"http://10.0.0.2:8080\"\n[[server.topic]]\nname = \"door\"\n";
        Names::new(&Config::parse(config).unwrap())
    }

    #[test]
    fn leaves_out_files() {
        for (text, clean) in [
            ("Cannot open ~/Pictures/my secret.png: gone", "Cannot open ~/(file): gone"),
            ("cannot read ~/.config/ntfly/config.toml", "cannot read ~/.config/ntfly/config.toml"),
            ("~\\AppData\\a ~\\b", "~\\AppData\\a ~/(file)"),
            ("about ~5", "about ~5"),
        ] {
            assert_eq!(without_files(text), clean);
        }
    }

    #[test]
    fn leaves_out_what_is_private() {
        let names = names();
        for (text, clean) in [
            ("https://ntfy.home.example: no answer", "(address on server 1): no answer"),
            ("error for url (https://ntfy.home.example/door/json?auth=abc)", "error for url ((address on server 1))"),
            ("at https://ntfy.home.example.evil.example/x, twice", "at (address), twice"),
            ("héhttps://user:secret@other.example/a\"b", "hé(address)\"…\""),
            ("no certificate for ntfy.home.example", "no certificate for server 1"),
            ("10.0.0.2:8080 and 10.0.0.2 refused", "server 2 and server 2 refused"),
            ("no topic door-back, Back door or doors", "no topic server 1 topic 2, server 1 topic 2 or doors"),
            ("anna may not use tk_abc123XYZ.", "(username) may not use (token)."),
            (
                "NTFY.Home.Example and Anna: Bearer eyJh.eyJi-_x refused",
                "server 1 and (username): Bearer (token)(token) refused",
            ),
            (r#"invalid type: string "my \"secret\" text", expected u8"#, r#"invalid type: string "…", expected u8"#),
            (r#"never closed: "secret"#, r#"never closed: "…""#),
            ("TOML parse error at line 2\n  |\n2 | url = secret", "TOML parse error at line 2"),
        ] {
            assert_eq!(names.clean(text, true), clean);
        }
        assert_eq!(
            names.clean(r#"module "QtQuick.Dialogs" is missing"#, false),
            r#"module "QtQuick.Dialogs" is missing"#
        );
        assert_eq!(names.place("http://10.0.0.2:8080", "door"), "server 2 topic 1");
        assert_eq!(names.place("https://ntfy.home.example", ""), "server 1");
    }

    #[test]
    fn stays_small() {
        let path = env::temp_dir().join(format!("ntfly-log-{}.log", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let max = 300_000;
        for i in 0..20_000 {
            append(&path, &format!("line {i}, which is a little longer\n"), max).unwrap();
            if i % 1000 == 0 {
                assert!(std::fs::metadata(&path).unwrap().len() <= max);
            }
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let numbers: Vec<u32> = text
            .lines()
            .map(|l| l.strip_prefix("line ").unwrap().split(',').next().unwrap().parse().unwrap())
            .collect();
        assert!(text.len() as u64 <= max && text.len() as u64 > max / 3);
        assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1) && numbers.last() == Some(&19_999));
        std::fs::remove_file(&path).unwrap();
    }
}
