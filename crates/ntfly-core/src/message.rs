//! The JSON messages an ntfy server sends.

use std::{collections::BTreeMap, path::Path};

use serde::{Deserialize, Serialize};

/// What ntfy writes when a message came without a text.
pub const EMPTY: &str = "triggered";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Open,
    Keepalive,
    Message,
    /// Remove the notification and its history entry.
    MessageDelete,
    /// Mark the notification as read and dismiss it.
    MessageClear,
    PollRequest,
    /// An event this version does not know. It is ignored.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Message {
    pub id: String,
    pub time: i64,
    pub event: Event,
    #[serde(default)]
    pub topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence_id: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment: Option<Attachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

impl Message {
    /// Identifies the notification this message belongs to. Later messages with
    /// the same sequence replace, clear or delete it.
    pub fn sequence(&self) -> &str {
        self.sequence_id.as_deref().unwrap_or(&self.id)
    }

    pub fn priority(&self) -> u8 {
        self.priority.unwrap_or(3).clamp(1, 5)
    }

    /// Whether the text is only what ntfy writes when a file came without a message.
    pub fn only_names_file(&self) -> bool {
        self.attachment.as_ref().is_some_and(|a| self.message == format!("You received a file: {}", a.name))
    }

    /// The text, without the word that ntfy put into GIFs sent from here before Ntfly avoided it.
    ///
    /// Those were always Markdown. Ntfly sends the same word as plain text if the user wrote it.
    pub fn text(&self) -> &str {
        let is_gif = self.attachment.as_ref().is_some_and(Attachment::is_from_giphy);
        if is_gif && self.is_markdown() && self.message == EMPTY { "" } else { &self.message }
    }

    pub fn is_markdown(&self) -> bool {
        self.content_type.as_deref().is_some_and(|t| t.starts_with("text/markdown"))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Attachment {
    pub name: String,
    pub url: String,
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<i64>,
}

/// What a file can be shown as in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Media {
    Image,
    Video,
    Audio,
}

/// How a file can be opened in another program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Document {
    /// Text, in the program for its kind.
    Own,
    /// Text, in the text editor.
    Text,
    /// Text that a system could run. Only ever in the text editor, and never under a name that can be run.
    Script,
    Pdf,
}

impl Attachment {
    /// Goes by the type that the server gives, or else by the file's name.
    pub fn media(&self) -> Option<Media> {
        const IMAGES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp"];
        const VIDEOS: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv", "avi", "quicktime", "x-matroska", "x-msvideo"];
        const SOUNDS: &[&str] =
            &["mp3", "ogg", "oga", "opus", "wav", "flac", "m4a", "aac", "mpeg", "mp4", "wave", "x-wav", "x-flac"];
        let is = |known: &[&str], name: &str| known.iter().any(|k| k.eq_ignore_ascii_case(name));
        if let Some((group, kind)) = self.mime.as_deref().and_then(|m| m.split(';').next()?.trim().split_once('/')) {
            match group {
                "image" if is(IMAGES, kind) => return Some(Media::Image),
                "video" if is(VIDEOS, kind) || kind == "ogg" => return Some(Media::Video),
                "audio" if is(SOUNDS, kind) => return Some(Media::Audio),
                "image" | "video" | "audio" | "text" => return None,
                // Such as application/octet-stream, which says nothing.
                _ => {}
            }
        }
        [&self.name, &self.url].iter().find_map(|name| {
            let name = name.split(['?', '#']).next().unwrap_or_default();
            let (_, end) = name.rsplit_once('.')?;
            match end {
                _ if is(IMAGES, end) => Some(Media::Image),
                _ if is(VIDEOS, end) => Some(Media::Video),
                _ if is(SOUNDS, end) => Some(Media::Audio),
                _ => None,
            }
        })
    }

    /// Whether it can be opened in another program, and how. The name decides, because programs go by that.
    pub fn document(&self) -> Option<Document> {
        // What their programs do with them is harmless. Tables are looked at more closely.
        const OWN: &[&str] = &["md", "markdown", "json", "yaml", "yml", "toml", "csv", "tsv"];
        // Windows opens NFO files in a program for something else, and XML can be an Office file with macros.
        const TEXTS: &[&str] = &[
            "txt",
            "text",
            "log",
            "nfo",
            "diz",
            "ini",
            "conf",
            "cfg",
            "cnf",
            "properties",
            "xml",
            "jsonl",
            "ndjson",
            "diff",
            "patch",
            "srt",
            "vtt",
            "rst",
            "adoc",
            "org",
            "tex",
            "bib",
            "sql",
        ];
        const SCRIPTS: &[&str] = &[
            "sh",
            "bash",
            "zsh",
            "fish",
            "bat",
            "cmd",
            "ps1",
            "psm1",
            "psd1",
            "vbs",
            "vbe",
            "js",
            "jse",
            "mjs",
            "cjs",
            "wsf",
            "wsh",
            "py",
            "pyw",
            "rb",
            "pl",
            "pm",
            "php",
            "lua",
            "tcl",
            "awk",
            "r",
            "ahk",
            "applescript",
            "reg",
            "inf",
            "desktop",
            "service",
            "html",
            "htm",
            "xhtml",
            "css",
            "c",
            "h",
            "cpp",
            "hpp",
            "cs",
            "rs",
            "go",
            "java",
            "kt",
            "swift",
            "qml",
            "gradle",
            "cmake",
            "nix",
        ];
        if self.media().is_some() {
            return None;
        }
        let name = self.file_name();
        let ending = Path::new(&name).extension()?.to_str()?;
        let is = |known: &[&str]| known.iter().any(|k| k.eq_ignore_ascii_case(ending));
        match () {
            () if is(OWN) => Some(Document::Own),
            () if is(TEXTS) => Some(Document::Text),
            () if is(SCRIPTS) => Some(Document::Script),
            () if is(&["pdf"]) => Some(Document::Pdf),
            () => None,
        }
    }

    /// The name as the sender wrote it, without what could make it look like another one.
    pub fn shown_name(&self) -> String {
        self.name.chars().filter(|&c| !c.is_control() && !is_hidden(c)).collect()
    }

    /// Giphy does not allow copies, so its pictures always have to come from there.
    pub fn is_from_giphy(&self) -> bool {
        let host = self.url.strip_prefix("https://").and_then(|rest| rest.split_once('/')).map(|(host, _)| host);
        let name = host.and_then(|host| host.strip_suffix(".giphy.com")).unwrap_or_default();
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
    }

    /// A name that the file can have on this computer. The sender chose it, so it may hold anything.
    pub fn file_name(&self) -> String {
        const MOST: usize = 120;
        let own = self.name.rsplit(['/', '\\']).next().unwrap_or_default();
        let clean: String = own
            .chars()
            .filter(|&c| !c.is_control() && !is_hidden(c))
            .map(|c| if "<>:\"|?*".contains(c) { '_' } else { c })
            .collect();
        let clean = clean.trim_matches([' ', '.']);
        let ending = |name: &str| {
            let (_, end) = name.rsplit_once('.')?;
            ((1..=8).contains(&end.len()) && end.chars().all(|c| c.is_ascii_alphanumeric())).then(|| end.to_owned())
        };
        let address = self.url.split(['?', '#']).next().unwrap_or_default().rsplit('/').next().unwrap_or_default();
        let end = ending(clean);
        let mut stem = end.as_ref().map_or(clean, |end| &clean[..clean.len() - end.len() - 1]);
        while stem.len() > MOST {
            stem = &stem[..stem.char_indices().next_back().map_or(0, |(at, _)| at)];
        }
        let stem = if stem.is_empty() { "file" } else { stem };
        // Windows takes these for devices, whatever their ending.
        let first = stem.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
        let is_port =
            ["COM", "LPT"].iter().any(|port| first.strip_prefix(port).is_some_and(|n| n.chars().count() == 1));
        let reserved = is_port || ["CON", "PRN", "AUX", "NUL"].contains(&&*first);
        let stem = if reserved { format!("_{stem}") } else { stem.to_owned() };
        end.or_else(|| ending(address)).map_or_else(|| stem.clone(), |end| format!("{stem}.{end}"))
    }

    /// The path on the ntfy server, if the server keeps the file itself.
    pub fn on_server(&self, server: &str) -> Option<&str> {
        let path = self.url.strip_prefix(server)?.strip_prefix('/')?;
        let name = path.strip_prefix("file/")?;
        // Nothing that leads to another place on the server.
        let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) && !name.starts_with('.');
        (plain && !name.is_empty()).then_some(path)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Action {
    #[serde(default)]
    pub id: String,
    /// `view`, `http`, `copy` or `broadcast`.
    pub action: String,
    #[serde(default)]
    pub label: String,
    /// Dismiss the notification once the action has worked.
    #[serde(default)]
    pub clear: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

impl Action {
    /// What a `copy` button copies. Signs that control a terminal or that nobody sees are left out, and so are line
    /// ends at the end: pasted into a terminal, they would run what the sender wrote.
    pub fn text_to_copy(&self) -> Option<String> {
        let text: String =
            self.value.as_ref()?.chars().filter(|&c| matches!(c, '\n' | '\t') || !is_misleading(c)).collect();
        Some(text.trim_end().to_owned())
    }
}

/// Characters that nobody sees, and that can hide the real ending of a file's name.
fn is_hidden(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// Characters that have no place in a text for people. Those that join letters and emoji may stay.
pub fn is_misleading(c: char) -> bool {
    c.is_control() || is_hidden(c) && !matches!(c, '\u{200c}' | '\u{200d}')
}

/// Whether a link from a message may be opened. Messages can come from anyone
/// who knows a topic, so local files and program-launching schemes are refused.
pub fn is_safe_link(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    if rest.is_empty() || url.chars().any(char::is_control) {
        return false;
    }
    if scheme.eq_ignore_ascii_case("mailto") {
        // Some mail programs attach a file of this computer if the link names one.
        const FIELDS: [&str; 6] = ["to", "cc", "bcc", "subject", "body", "in-reply-to"];
        let fields = rest.split_once('?').map_or("", |(_, fields)| fields).split('&').filter(|f| !f.is_empty());
        return fields
            .map(|field| field.split('=').next().unwrap_or_default())
            .all(|name| FIELDS.iter().any(|ok| name.eq_ignore_ascii_case(ok)));
    }
    // Browsers also take other numbers of slashes, which hides from people where the name of the server begins.
    let host = rest.strip_prefix("//").filter(|host| !host.is_empty() && !host.starts_with(['/', '\\', '?', '#', '@']));
    host.is_some() && ["http", "https"].iter().any(|ok| scheme.eq_ignore_ascii_case(ok))
}

/// Where a link leads, for people to read. It begins with the name of the server, without the parts that can make
/// it look like another one.
pub fn shown_link(url: &str) -> String {
    let url: String = url.chars().filter(|c| !c.is_control() && !is_hidden(*c)).collect();
    let web = ["http://", "https://"].iter().find(|s| url.get(..s.len()).is_some_and(|u| u.eq_ignore_ascii_case(s)));
    let Some(scheme) = web else { return url };
    let rest = &url[scheme.len()..];
    let (host, rest) = rest.split_at(rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len()));
    // A name in front of the server's, as in https://bank.example@other.example
    let host = host.rsplit('@').next().unwrap_or_default();
    // Some letters of other alphabets look the same as ours.
    let note = if host.is_ascii() { "" } else { "(special letters) " };
    format!("{note}{scheme}{host}{rest}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn shows_where_links_lead() {
        for (link, shown) in [
            ("https://a.example/b?c=d@e#f", "https://a.example/b?c=d@e#f"),
            ("https://bank.example@b.example/x", "https://b.example/x"),
            ("HTTPS://bank.example:a@b.example", "https://b.example"),
            ("https://b.example\\@bank.example", "https://b.example\\@bank.example"),
            ("https://a.example/\u{202e}gpj", "https://a.example/gpj"),
            ("http://b\u{430}nk.example/", "(special letters) http://b\u{430}nk.example/"),
            ("mailto:a@b.example", "mailto:a@b.example"),
        ] {
            assert_eq!(super::shown_link(link), shown);
        }
    }

    use super::*;

    #[test]
    fn knows_what_can_be_shown() {
        let file = |name: &str, url: &str, mime: Option<&str>| Attachment {
            name: name.into(),
            url: url.into(),
            mime: mime.map(Into::into),
            size: None,
            expires: None,
        };
        assert_eq!(file("a", "https://s/file/a", Some("image/png")).media(), Some(Media::Image));
        assert_eq!(file("x", "https://e.example/Cat.GIF?size=2", None).media(), Some(Media::Image));
        assert_eq!(file("a.png", "https://s/file/a", Some("image/svg+xml")).media(), None);
        assert_eq!(file("notes.txt", "https://s/file/a.txt", None).media(), None);
        assert_eq!(file("a", "https://s/file/a", Some("video/quicktime")).media(), Some(Media::Video));
        assert_eq!(file("a.mp4", "https://s/file/a", Some("application/octet-stream")).media(), Some(Media::Video));
        assert_eq!(file("a", "https://s/file/a", Some("audio/mpeg")).media(), Some(Media::Audio));
        assert_eq!(file("list.m3u8", "https://s/file/a", Some("audio/x-mpegurl")).media(), None);
        let place = |url| file("a", url, None).on_server("https://s").map(str::to_owned);
        assert_eq!(place("https://s/file/abc.png").as_deref(), Some("file/abc.png"));
        for other in [
            "https://s.evil/file/a",
            "https://s/file/../topic",
            "https://s/file/a?x=1",
            "https://s/file/",
            "https://s/t",
        ] {
            assert_eq!(place(other), None, "{other}");
        }
    }

    #[test]
    fn knows_what_can_be_opened() {
        let how = |name: &str, mime: Option<&str>| {
            let url = "https://s/file/a".into();
            Attachment { name: name.into(), url, mime: mime.map(Into::into), size: None, expires: None }.document()
        };
        for (names, kind) in [
            (&["Read me.MD", "a.json", "a.yaml", "a.csv"][..], Some(Document::Own)),
            (&["notes.txt", "Backup.LOG", "run.bat.txt", "a.nfo", "a.xml"], Some(Document::Text)),
            (&["a.sh", "a.txt.bat", "a.PS1", "a.js", "a.reg", "a.desktop", "a.html"], Some(Document::Script)),
            (&["a.pdf"], Some(Document::Pdf)),
            (&["a.txt.exe", "a.txt .lnk", "a\u{202e}txt.exe", "a.url", "a.scr", "a.docm", "a.svg", "a.zip", "a"], None),
        ] {
            for name in names {
                // Whatever the sender or the server says about them, and however the name looks.
                assert_eq!((how(name, None), how(name, Some("text/plain; charset=utf-8"))), (kind, kind), "{name}");
            }
        }
        assert_eq!(how("a.txt", Some("image/png")), None);
        let odd = Attachment {
            name: "a\u{202e}txt\u{61c}\n.exe".into(),
            url: String::new(),
            mime: None,
            size: None,
            expires: None,
        };
        assert_eq!(odd.shown_name(), "atxt.exe");
    }

    #[test]
    fn makes_names_for_files() {
        let named = |name: &str, url: &str| {
            Attachment { name: name.into(), url: url.into(), mime: None, size: None, expires: None }.file_name()
        };
        assert_eq!(named("My cat (1).gif", ""), "My cat (1).gif");
        assert_eq!(named("backup", "https://s/file/a1.pdf?x=1.y"), "backup.pdf");
        assert_eq!(named("../../etc/pass\0wd", "https://s/file/a1"), "passwd");
        assert_eq!(named("..", "https://s.example/"), "file");
        assert_eq!(
            named("nul.txt", "") + &named("COM1.tar.gz", "") + &named("console", ""),
            "_nul.txt_COM1.tar.gzconsole"
        );
        assert_eq!(named("a:b\u{202e}gpj.exe", ""), "a_bgpj.exe");
        let long = named(&format!("{}.png", "ä".repeat(200)), "");
        assert!(long.len() <= 124 && long.ends_with("ä.png"), "{long}");
    }

    #[test]
    fn reads_a_full_message() {
        let m: Message = serde_json::from_str(
            r#"{"id":"a","time":1,"event":"message","topic":"t","sequence_id":"s","priority":9,
                "content_type":"text/markdown","future_field":{"x":1},
                "actions":[{"id":"1","action":"http","label":"Go","url":"https://e.com","headers":{"A":"b"}}]}"#,
        )
        .unwrap();
        assert_eq!((m.sequence(), m.priority()), ("s", 5));
        assert!(m.is_markdown());
        assert_eq!(m.actions[0].headers["A"], "b");
    }

    #[test]
    fn leaves_out_only_what_ntfy_wrote() {
        let text = |message: &str, kind: &str, url: &str| {
            let m: Message = serde_json::from_value(serde_json::json!({"id": "a", "time": 1, "event": "message",
                "message": message, "content_type": kind, "attachment": {"name": "a.gif", "url": url}}))
            .unwrap();
            m.text().to_owned()
        };
        let gif = "https://media1.giphy.com/media/a/giphy.gif";
        assert_eq!(text("triggered", "text/markdown", gif), "");
        assert_eq!(text("triggered", "", gif), "triggered");
        assert_eq!(text("Triggered!", "text/markdown", gif), "Triggered!");
        assert_eq!(text("triggered", "text/markdown", "https://e.example/a.gif"), "triggered");
    }

    #[test]
    fn ignores_unknown_events() {
        let m: Message = serde_json::from_str(r#"{"id":"a","time":1,"event":"new_thing"}"#).unwrap();
        assert_eq!(m.event, Event::Unknown);
    }

    #[test]
    fn copies_only_text() {
        let copy = |value: &str| {
            let action: Action =
                serde_json::from_value(serde_json::json!({ "action": "copy", "value": value })).unwrap();
            action.text_to_copy().unwrap()
        };
        assert_eq!(copy("rm -rf x\u{1b}[201~\r\n\n"), "rm -rf x[201~");
        assert_eq!(copy("a\n\tb\n "), "a\n\tb");
        assert_eq!(copy("a\u{202e}b \u{1f468}\u{200d}\u{1f469}"), "ab \u{1f468}\u{200d}\u{1f469}");
    }

    #[test]
    fn refuses_dangerous_links() {
        for ok in ["https://a.b", "HTTP://a.b", "mailto:a@b.c", "mailto:a@b.c?Subject=Hi%20you&body=x&cc=d@e.f"] {
            assert!(is_safe_link(ok), "{ok}");
        }
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "/bin/sh",
            "--help",
            "https:",
            "https://a\nb",
            "smb://x",
            "https:/bank.example@b.example",
            "https:bank.example@b.example",
            "https:///bank.example@b.example",
            "https:/\\b.example",
            "mailto:a@b.c?attach=/etc/passwd",
            "mailto:a@b.c?subject=x&Attachment=/etc/passwd",
            "mailto:?%61ttach=/etc/passwd",
        ] {
            assert!(!is_safe_link(bad), "{bad}");
        }
    }
}
