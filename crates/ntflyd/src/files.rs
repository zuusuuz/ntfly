//! Copies of pictures, videos, sounds and documents that came with messages. Servers delete attachments
//! after a few hours, and the window should show them for as long as it shows the message.

use std::{
    cell::RefCell,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use ntfly_core::{
    api::Copy,
    config::Server,
    message::{Attachment, Document, Media, is_safe_link},
};
use reqwest::Response;
use tokio::{io::AsyncWriteExt, sync::Notify};

use crate::{
    outside::{self, Reach},
    server,
};

/// Larger ones wait for the user's click. By default, ntfy takes none that are larger.
pub const MAX_UNASKED: u64 = 15 * 1024 * 1024;
/// Larger ones open in the browser instead.
const MAX_SIZE: u64 = 500 * 1024 * 1024;
/// A picture is unpacked as a whole, unlike a video.
const MAX_PICTURE: u64 = 50 * 1024 * 1024;
/// Editors become slow with larger texts.
const MAX_TEXT: u64 = 20 * 1024 * 1024;
/// So much emptiness may be between the description of a sound and the sound.
const MOST_GAP: u64 = 64 * 1024;
/// Even what the user saves must not fill the disk without an end.
const MAX_SAVED: u64 = 20 * 1024 * 1024 * 1024;

pub struct Files {
    dir: PathBuf,
    /// The folders of files that are being fetched, so that nothing is fetched twice at once.
    coming: RefCell<Vec<PathBuf>>,
    came: Notify,
}

/// Says that a file is no longer being fetched, however that ended.
struct Coming<'a>(&'a Files, PathBuf);

impl Drop for Coming<'_> {
    fn drop(&mut self) {
        self.0.coming.borrow_mut().retain(|folder| *folder != self.1);
        self.0.came.notify_waiters();
    }
}

impl Files {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, coming: RefCell::default(), came: Notify::new() }
    }

    /// The folder of a file's copy, so that the copy can have the file's own name.
    /// Another version of Rust may give other folders. The file is then fetched again if it still exists.
    fn folder(&self, server: &str, url: &str) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        (server, url).hash(&mut hasher);
        self.dir.join(format!("{:016x}", hasher.finish()))
    }

    /// The copy, if there is one.
    pub fn find(&self, server: &str, file: &Attachment) -> Result<Option<PathBuf>> {
        let folder = self.folder(server, &file.url);
        if folder.is_file() {
            // Version 0.1.0 had no folders, and gave no names.
            let old = folder.with_extension("old");
            fs::rename(&folder, &old)?;
            return Ok(Some(put(&old, &folder, file)?));
        }
        Ok(fs::read_dir(folder).ok().and_then(|mut files| files.next()?.ok()).map(|file| file.path()))
    }

    /// A new place for what is not complete yet.
    fn part(&self, server: &str, url: &str) -> Result<PathBuf> {
        fs::create_dir_all(&self.dir)?;
        Ok(self.folder(server, url).with_extension(format!("{:08x}", fastrand::u32(..))))
    }

    /// The local copy of a file, fetched if there is none yet. `reach` can allow other computers
    /// than the ntfy server. They learn that the message was read, so the user decides.
    pub async fn get(&self, server: &Server, file: &Attachment, reach: Reach, most: u64) -> Result<Copy> {
        let media = file.media();
        let document = file.document();
        if media.is_none() && document.is_none() {
            bail!("it cannot be shown here");
        }
        // A document from elsewhere opens in the browser, which shows it if that server lets it.
        let reach = if media.is_some() { reach } else { Reach::Server };
        let folder = self.folder(&server.url, &file.url);
        while self.coming.borrow().contains(&folder) {
            self.came.notified().await;
        }
        let path = if let Some(path) = self.find(&server.url, file)? {
            path
        } else {
            let most = most.min(match (media, document) {
                (Some(Media::Image), _) => MAX_PICTURE,
                (Some(_), _) | (_, Some(Document::Pdf)) => MAX_SIZE,
                _ => MAX_TEXT,
            });
            if file.size.is_some_and(|size| size > most) {
                bail!("it is too large to show here");
            }
            self.coming.borrow_mut().push(folder.clone());
            let _coming = Coming(self, folder.clone());
            let part = self.part(&server.url, &file.url)?;
            let result = async {
                write(fetch(server, file, reach).await?, &part, media, most).await?;
                match document {
                    Some(document) => put_document(&part, &folder, file, document),
                    None => put(&part, &folder, file),
                }
            };
            let result = result.await;
            if result.is_err() {
                let _ = fs::remove_file(&part);
            }
            result?
        };
        let mut start = [0; 21];
        let length = fs::File::open(&path)?.read(&mut start)?;
        let kinds = if document.is_some() { kinds(&path) } else { &[] };
        Ok(Copy { moves: media.is_some() && moves(&start[..length]), path, kinds })
    }

    /// Starts a copy of a file whose content comes from somewhere else, in pieces.
    pub fn receive(&self, server: &str, about: &Attachment) -> Result<Arriving> {
        let part = self.part(server, &about.url)?;
        let file = fs::File::create(&part).context("cannot save the file")?;
        Ok(Arriving { folder: self.folder(server, &about.url), about: about.clone(), part, file, size: 0 })
    }

    /// Saves any kind of file where the user wants it.
    pub async fn save(&self, server: &Server, file: &Attachment, to: PathBuf) -> Result<()> {
        let copy = self.find(&server.url, file)?;
        let part = self.part(&server.url, &file.url)?;
        let result = async {
            let from = match &copy {
                Some(copy) => copy.clone(),
                None => {
                    write(fetch(server, file, Reach::Anywhere).await?, &part, None, MAX_SAVED).await?;
                    part.clone()
                }
            };
            // Only now, so that nothing is lost there if the download fails.
            // Only the content: our copies of documents cannot be written to, but the user's can.
            let mut from = tokio::fs::File::open(from).await.context("cannot read the file")?;
            let mut new = tokio::fs::File::create(&to).await.context("cannot write the file")?;
            tokio::io::copy(&mut from, &mut new).await.context("cannot write the file")?;
            new.flush().await.context("cannot write the file")?;
            drop(new);
            mark(&to);
            anyhow::Ok(())
        };
        let result = result.await;
        let _ = fs::remove_file(&part);
        result
    }

    /// Removes the copies of files, given as their server and address.
    pub fn forget(&self, files: &[(String, String)]) {
        for (server, url) in files {
            let folder = self.folder(server, url);
            let _ = if folder.is_file() { fs::remove_file(folder) } else { fs::remove_dir_all(folder) };
        }
    }

    /// Removes what is left of interrupted downloads.
    pub fn tidy(&self) {
        let Ok(files) = fs::read_dir(&self.dir) else { return };
        for file in files.flatten() {
            let made = file.metadata().and_then(|m| m.modified()).unwrap_or_else(|_| SystemTime::now());
            if file.path().extension().is_some() && made.elapsed().is_ok_and(|age| age > Duration::from_secs(3600)) {
                let _ = fs::remove_file(file.path());
            }
        }
    }
}

/// See [`Files::receive`].
pub struct Arriving {
    folder: PathBuf,
    about: Attachment,
    part: PathBuf,
    file: fs::File,
    size: u64,
}

impl Arriving {
    fn most(&self) -> u64 {
        if self.about.media() == Some(Media::Image) { MAX_PICTURE } else { MAX_SIZE }
    }

    pub fn add(&mut self, data: &[u8]) -> Result<()> {
        self.size += data.len() as u64;
        // What is too large will be thrown away.
        if self.size <= self.most() {
            self.file.write_all(data).context("cannot save the file")?;
        }
        Ok(())
    }

    /// Keeps it if it is what it says. If not, the message is there without it.
    pub fn finish(self) -> Result<()> {
        let mut start = [0; 12];
        let is_whole = fs::File::open(&self.part)?.read_exact(&mut start).is_ok() && self.size <= self.most();
        if is_whole
            && !hides_something(&self.part)?
            && self.about.media().is_some_and(|media| is_what_it_says(&start, media))
        {
            put(&self.part, &self.folder, &self.about)?;
        }
        Ok(())
    }
}

impl Drop for Arriving {
    fn drop(&mut self) {
        // It is gone already if it was kept.
        let _ = fs::remove_file(&self.part);
    }
}

/// Gives a complete file its name. Its content decides the ending, because programs go by that.
fn put(file: &Path, folder: &Path, about: &Attachment) -> Result<PathBuf> {
    let mut start = [0; 12];
    fs::File::open(file)?.read_exact(&mut start)?;
    let mut name = about.file_name();
    let fitting = endings(&start);
    let ending = Path::new(&name).extension().and_then(|e| e.to_str()).unwrap_or_default();
    if !fitting.iter().any(|e| e.eq_ignore_ascii_case(ending)) {
        let of_sound = about.media() == Some(Media::Audio) && fitting.contains(&"m4a");
        name = format!("{name}.{}", if of_sound { "m4a" } else { fitting.first().context("unknown content")? });
    }
    fs::create_dir_all(folder)?;
    let path = folder.join(name);
    fs::rename(file, &path)?;
    Ok(path)
}

/// Gives a complete document its name, if it is one. Its ending, which [`Attachment::document`] has checked,
/// stays only where nothing but a harmless program can open it. All else becomes a .txt file.
fn put_document(file: &Path, folder: &Path, about: &Attachment, document: Document) -> Result<PathBuf> {
    let content = || fs::File::open(file).map(BufReader::new);
    if document == Document::Pdf {
        let mut start = [0; 5];
        if content()?.read_exact(&mut start).is_err() || &start != b"%PDF-" {
            bail!("its content is not a PDF");
        }
    } else if !is_text(content()?)? {
        bail!("its content is not plain text");
    }
    let mut name = about.file_name();
    let ending = Path::new(&name).extension().and_then(|end| end.to_str()).unwrap_or_default().to_ascii_lowercase();
    let stays = match document {
        Document::Pdf => true,
        Document::Own => (!matches!(&*ending, "csv" | "tsv") || is_plain_table(content()?)?) && has_program(&ending),
        // Without an editor to ask for, the system goes by the ending.
        Document::Text => matches!(&*ending, "txt" | "log"),
        Document::Script => false,
    };
    if !stays {
        name.push_str(".txt");
    }
    mark(file);
    // Editors then say that it must be saved elsewhere. This copy goes away with its message.
    let mut rights = fs::metadata(file)?.permissions();
    rights.set_readonly(true);
    fs::set_permissions(file, rights)?;
    fs::create_dir_all(folder)?;
    let path = folder.join(name);
    fs::rename(file, &path)?;
    Ok(path)
}

/// Whether there is nothing in it that only programs and other binary files have.
fn is_text(mut file: impl Read) -> Result<bool> {
    let mut piece = [0; 16 * 1024];
    let mut is_first = true;
    loop {
        let length = match file.read(&mut piece)? {
            0 => return Ok(true),
            length => length,
        };
        let piece = &piece[..length];
        // Windows' other way to write text, in which every second byte is often 0.
        if is_first && (piece.starts_with(b"\xff\xfe") || piece.starts_with(b"\xfe\xff")) {
            return Ok(true);
        }
        is_first = false;
        // Tabs, line breaks and the like, and the colours of terminals.
        if piece.iter().any(|&byte| byte < 32 && !matches!(byte, 7..=13 | 27)) {
            return Ok(false);
        }
    }
}

/// Whether nothing in a table can be a formula. In a spreadsheet, those can send the other cells away or even
/// start programs. Any character that separates cells somewhere counts, because each country has its own.
fn is_plain_table(mut file: impl BufRead) -> Result<bool> {
    enum At {
        Start,
        Number,
        Inside,
    }
    let start = file.fill_buf()?;
    let start = start.strip_prefix(b"\xef\xbb\xbf").unwrap_or(start).trim_ascii_start();
    let start: Vec<u8> = start.iter().filter(|&&b| b != b'"').take(4).map(u8::to_ascii_lowercase).collect();
    // Spreadsheets take these for other formats, or for a choice of the separator.
    if [&b"\xff\xfe"[..], b"\xfe\xff", b"sep=", b"id;", b"<", b"{"].iter().any(|other| start.starts_with(other)) {
        return Ok(false);
    }
    let mut at = At::Start;
    for (i, byte) in file.bytes().enumerate() {
        at = match (at, byte?) {
            (_, b',' | b';' | b'\t' | b'|' | b'\n' | b'\r') => At::Start,
            (At::Start, b'+' | b'-') => At::Number,
            (At::Start, b'=' | b'@') => return Ok(false),
            // Starts the wide forms of these signs, or is the mark at the start of a file.
            (At::Start, 0xef) if i > 0 => return Ok(false),
            // Spreadsheets skip some of what nobody sees. Other letters are skipped here too, to be sure.
            (At::Start, 0..=32 | b'"' | b'\'' | 127..) => At::Start,
            (At::Number, b'0'..=b'9' | b'.' | b' ' | b'%' | b'e' | b'E' | b'-' | b'+' | b':' | b'"') => At::Number,
            (At::Number, _) => return Ok(false),
            _ => At::Inside,
        };
    }
    Ok(true)
}

/// Whether Windows has a program for files with this ending. Otherwise it would ask for one.
#[cfg(windows)]
fn has_program(ending: &str) -> bool {
    use windows::{
        Win32::UI::Shell::{ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR, ASSOCSTR_COMMAND, ASSOCSTR_PROGID, AssocQueryStringW},
        core::{HSTRING, PWSTR},
    };
    let ending = HSTRING::from(format!(".{ending}"));
    let answer = |what: ASSOCSTR| {
        let mut text = [0u16; 1024];
        let mut size = text.len() as u32;
        // SAFETY: the buffer is as large as stated, and Windows ends the text with a 0.
        unsafe {
            let place = Some(PWSTR(text.as_mut_ptr()));
            let found = AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, what, &ending, None, place, &mut size).is_ok();
            found.then(|| PWSTR(text.as_mut_ptr()).to_string().ok()).flatten()
        }
    };
    // Apps from the store have no command.
    answer(ASSOCSTR_COMMAND).is_some_and(|command| !command.is_empty())
        || answer(ASSOCSTR_PROGID).is_some_and(|name| name.starts_with("AppX"))
}

/// The window looks for the program, and takes the text editor if there is none.
#[cfg(unix)]
fn has_program(_ending: &str) -> bool {
    true
}

/// The kinds whose program may open our copy of a document, going by the name that [`put_document`] gave it.
fn kinds(path: &Path) -> &'static [&'static str] {
    match path.extension().and_then(|end| end.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "pdf" => &["application/pdf"],
        "md" | "markdown" => &["text/markdown", "text/plain"],
        "json" => &["application/json", "text/plain"],
        "yaml" | "yml" => &["application/yaml", "application/x-yaml", "text/plain"],
        "toml" => &["application/toml", "text/plain"],
        "csv" => &["text/csv", "text/plain"],
        "tsv" => &["text/tab-separated-values", "text/plain"],
        _ => &["text/plain"],
    }
}

/// Windows then asks before it runs a program from there, as it does for a browser's downloads.
#[cfg(windows)]
fn mark(file: &Path) {
    let mut mark = file.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    let _ = fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n");
}

#[cfg(unix)]
fn mark(_file: &Path) {}

async fn fetch(server: &Server, file: &Attachment, reach: Reach) -> Result<Response> {
    match file.on_server(&server.url) {
        Some(place) => server::download(server, place).await,
        None if reach != Reach::Server && is_safe_link(&file.url) => outside::fetch(&file.url, reach).await,
        None => bail!("it is on another server"),
    }
}

/// Writes down what a server sends. If it should be something to show, its content is checked.
async fn write(response: Response, path: &Path, media: Option<Media>, most: u64) -> Result<()> {
    let mut file = tokio::fs::File::create(path).await.context("cannot save the file")?;
    let mut body = response.bytes_stream();
    let mut size = 0;
    let mut start = Vec::new();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(reqwest::Error::without_url)?;
        size += chunk.len() as u64;
        if size > most {
            bail!("it is too large");
        }
        if start.len() < 12 {
            start.extend(chunk.iter().take(12 - start.len()));
            if start.len() == 12 && media.is_some_and(|media| !is_what_it_says(&start, media)) {
                break;
            }
        }
        file.write_all(&chunk).await?;
    }
    if media.is_some_and(|media| start.len() < 12 || !is_what_it_says(&start, media)) {
        bail!("its content is of another kind");
    }
    file.flush().await?;
    if media.is_some() && hides_something(path)? {
        bail!("its content is of another kind");
    }
    Ok(())
}

/// The endings that a file's name may have, going by its first 12 bytes. Only plain formats are known
/// here: SVG and playlists, for example, can make a program open other files and addresses.
fn endings(start: &[u8]) -> &'static [&'static str] {
    let riff = |kind: &[u8]| start.starts_with(b"RIFF") && start[8..].starts_with(kind);
    // MP4 and MOV start with a block of any of these kinds. Many containers hold either media.
    let blocks: [&[u8]; 6] = [b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip"];
    match start {
        _ if start.len() < 12 => &[],
        _ if start.starts_with(b"\x89PNG\r\n\x1a\n") => &["png"],
        _ if start.starts_with(b"\xff\xd8\xff") => &["jpg", "jpeg"],
        _ if start.starts_with(b"GIF8") => &["gif"],
        _ if riff(b"WEBP") => &["webp"],
        _ if blocks.iter().any(|kind| start[4..].starts_with(kind)) => &["mp4", "m4v", "mov", "m4a"],
        _ if start.starts_with(b"\x1a\x45\xdf\xa3") => &["mkv", "webm"],
        _ if start.starts_with(b"OggS") => &["ogg", "oga", "ogv", "opus"],
        _ if start.starts_with(b"fLaC") => &["flac"],
        _ if start.starts_with(b"ID3") || is_sound(start) => &["mp3", "aac"],
        _ if riff(b"WAVE") => &["wav"],
        _ if riff(b"AVI ") => &["avi"],
        _ => &[],
    }
}

/// Whether a piece of an MP3 or AAC file starts here.
fn is_sound(start: &[u8]) -> bool {
    let [0xff, second, third, ..] = *start else { return false };
    let is_mp3 = second & 0xe0 == 0xe0
        && second & 0x18 != 0x08
        && second & 0x06 != 0
        && third >> 4 != 15
        && third & 0x0c != 0x0c;
    is_mp3 || second & 0xf6 == 0xf0
}

/// Whether something else than sound follows the description that MP3 files begin with. Players skip it and go by
/// what comes then, which can be a playlist: a list of other files and addresses for the player to open.
fn hides_something(path: &Path) -> Result<bool> {
    let mut file = fs::File::open(path)?;
    let mut at = 0;
    loop {
        let mut head = Vec::new();
        file.seek(SeekFrom::Start(at))?;
        (&file).take(10).read_to_end(&mut head)?;
        if head.len() < 10 || !head.starts_with(b"ID3") {
            break;
        }
        let size = head[6..].iter().fold(0, |size, byte| size << 7 | u64::from(byte & 0x7f));
        at += 10 + size + if head[5] & 0x10 == 0 { 0 } else { 10 };
    }
    if at == 0 {
        return Ok(false);
    }
    // Some programs leave a gap, which is empty.
    let mut next = Vec::new();
    file.seek(SeekFrom::Start(at))?;
    file.take(MOST_GAP).read_to_end(&mut next)?;
    let next = next.iter().position(|&b| b != 0).map_or(&[][..], |at| &next[at..]);
    Ok(!(is_sound(next) || next.starts_with(b"fLaC")))
}

fn is_what_it_says(start: &[u8], media: Media) -> bool {
    let is_image = |ending: &&str| ["png", "jpg", "gif", "webp"].contains(ending);
    endings(start).first().is_some_and(|ending| is_image(ending) == (media == Media::Image))
}

/// Whether a picture is one that may move.
fn moves(start: &[u8]) -> bool {
    start.starts_with(b"GIF8")
        || start.starts_with(b"RIFF") && start.get(12..16) == Some(b"VP8X") && start.get(20).is_some_and(|f| f & 2 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_at_the_content() {
        assert!(is_what_it_says(b"GIF89a......", Media::Image));
        assert!(is_what_it_says(b"\0\0\0\x20ftypisom", Media::Video));
        assert!(!is_what_it_says(b"\0\0\0\x20ftypisom", Media::Image));
        for playlist in [b"#EXTM3U\n#EXT", b"ffconcat ver", b"<svg xmlns=\""] {
            assert!(!is_what_it_says(playlist, Media::Video) && !is_what_it_says(playlist, Media::Image));
        }
        assert!(!is_what_it_says(b"GIF89a......", Media::Video));
        assert!(moves(b"RIFF....WEBPVP8X....\x12") && !moves(b"RIFF....WEBPVP8X....\x10"));
        assert!(!moves(b"RIFF....WEBPVP8 .......") && moves(b"GIF89a"));
    }

    #[test]
    fn keeps_the_name() {
        let dir = std::env::temp_dir().join(format!("ntfly-files-{:08x}", fastrand::u32(..)));
        fs::create_dir_all(&dir).unwrap();
        let named = |name: &str, content: &[u8]| {
            let file = dir.join("new.part");
            fs::write(&file, content).unwrap();
            let about: Attachment =
                serde_json::from_value(serde_json::json!({ "name": name, "url": "https://s/file/a" })).unwrap();
            let path = put(&file, &dir.join("folder"), &about).unwrap();
            path.file_name().unwrap().to_str().unwrap().to_owned()
        };
        assert_eq!(named("My cat.GIF", b"GIF89a......"), "My cat.GIF");
        assert_eq!(named("cat", b"GIF89a......"), "cat.gif");
        // Nothing that is run or shown as a page when it is opened.
        assert_eq!(named("cat.html", b"GIF89a......"), "cat.html.gif");
        assert_eq!(named("../../.bashrc", b"\xff\xd8\xff........."), "bashrc.jpg");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_documents() {
        let dir = std::env::temp_dir().join(format!("ntfly-texts-{:08x}", fastrand::u32(..)));
        let keep = |name: &str, content: &[u8]| {
            fs::create_dir_all(&dir).unwrap();
            let file = dir.join("new.part");
            fs::write(&file, content).unwrap();
            let about = serde_json::from_value(serde_json::json!({ "name": name, "url": "https://s/file/a" }));
            let about: Attachment = about.unwrap();
            let kept = put_document(&file, &dir.join("folder"), &about, about.document().unwrap()).ok();
            let kept = kept.map(|path| {
                assert!(fs::metadata(&path).unwrap().permissions().readonly());
                (path.file_name().unwrap().to_str().unwrap().to_owned(), kinds(&path)[0])
            });
            fs::remove_dir_all(&dir).unwrap();
            kept
        };
        let text = |name: &str| Some((name.to_owned(), "text/plain"));
        assert_eq!(keep("My notes.txt", b"a\tb\r\n"), text("My notes.txt"));
        assert_eq!(keep("old.LOG", b"\x1b[31mGr\xfc\xdfe"), text("old.LOG"));
        assert_eq!(keep("empty.txt", b""), text("empty.txt"));
        assert_eq!(keep("other.txt", b"\xff\xfea\0b\0"), text("other.txt"));
        assert_eq!(keep("a.nfo", b"\xdb\xdb"), text("a.nfo.txt"));
        assert_eq!(keep("a.xml", b"<?xml version='1.0'?>"), text("a.xml.txt"));
        // Nothing that could be run, on any system.
        for script in ["a.sh", "a.bat", "a.ps1", "a.desktop", "a.html"] {
            assert_eq!(keep(script, b"echo hi"), text(&format!("{script}.txt")));
        }
        assert_eq!(keep("a.pdf", b"%PDF-1.7"), Some(("a.pdf".into(), "application/pdf")));
        assert_eq!(keep("a.pdf", b"<html>"), None);
        // Which of these have a program of their own depends on the Windows.
        if cfg!(unix) {
            assert_eq!(keep("a.MD", b"# Hi"), Some(("a.MD".into(), "text/markdown")));
            assert_eq!(keep("a.csv", b"a;b\n1;-2,5"), Some(("a.csv".into(), "text/csv")));
        }
        assert_eq!(keep("a.csv", b"a;b\n1;=2"), text("a.csv.txt"));
        // Programs for Windows and Linux, also behind a long piece of text.
        assert_eq!(keep("a.txt", b"MZ\x90\0\x03\0"), None);
        assert_eq!(keep("a.sh", b"\x7fELF\x02\x01\x01\0"), None);
        assert_eq!(keep("a.txt", &[&[b'a'; 40_000][..], b"\0"].concat()), None);
    }

    #[test]
    #[cfg(windows)]
    fn asks_windows_for_programs() {
        assert!(has_program("txt") && !has_program("ntfly-knows-none"));
    }

    /// Windows refuses to delete files that cannot be written to, unless it is asked in the right way.
    #[test]
    fn forgets_documents() {
        let files = Files::new(std::env::temp_dir().join(format!("ntfly-forget-{:08x}", fastrand::u32(..))));
        let (server, url) = ("https://s", "https://s/file/a");
        let about: Attachment = serde_json::from_value(serde_json::json!({ "name": "a.txt", "url": url })).unwrap();
        let part = files.part(server, url).unwrap();
        fs::write(&part, "private").unwrap();
        let copy = put_document(&part, &files.folder(server, url), &about, Document::Text).unwrap();
        assert_eq!(files.find(server, &about).unwrap(), Some(copy));
        files.forget(&[(server.into(), url.into())]);
        assert_eq!(fs::read_dir(&files.dir).unwrap().count(), 0, "the copy is still there");

        // Nor does one stay that was about to get its name.
        fs::write(&part, "private").unwrap();
        let mut rights = fs::metadata(&part).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&part, rights).unwrap();
        fs::remove_file(&part).unwrap();
        fs::remove_dir_all(&files.dir).unwrap();
    }

    #[test]
    fn finds_formulas() {
        for plain in [
            "",
            "name,size\nAnna,3\n",
            "\u{feff}\"a b\";\"x=y\";-1.5e-3;+49 30 1234",
            "a,-3%,2027-01-01,me@example.com",
            "- \n",
        ] {
            assert!(is_plain_table(plain.as_bytes()).unwrap(), "{plain}");
        }
        for formula in [
            "=1",
            "\u{feff}=1",
            "a,\" =1\"",
            "a\n@SUM(1)",
            "a;+cmd|' /C calc'!A0",
            "a|-1+cmd",
            "a\t\u{ff1d}1",
            "a,\u{a0}\u{200b}=1",
            "sep=x\nax=1",
            "\"SEP=x\"",
            "ID;PWXL",
            " <table>",
        ] {
            assert!(!is_plain_table(formula.as_bytes()).unwrap(), "{formula}");
        }
    }

    #[test]
    fn takes_only_what_it_says() {
        let files = Files::new(std::env::temp_dir().join(format!("ntfly-arriving-{:08x}", fastrand::u32(..))));
        let about = |name: &str| -> Attachment {
            serde_json::from_value(serde_json::json!({ "name": name, "url": format!("https://s/file/{name}") }))
                .unwrap()
        };
        let arrive = |name: &str, pieces: &[&[u8]]| {
            let mut file = files.receive("https://s", &about(name)).unwrap();
            pieces.iter().for_each(|piece| file.add(piece).unwrap());
            file.finish().unwrap();
            files.find("https://s", &about(name)).unwrap().map(|path| fs::read(path).unwrap())
        };
        assert_eq!(arrive("a.gif", &[b"GIF89a", b"......more"]).as_deref(), Some(&b"GIF89a......more"[..]));
        assert_eq!(arrive("b.gif", &[b"#!/bin/sh\nrm -rf"]), None);
        assert_eq!(arrive("c.gif", &[b"GIF"]), None);
        drop(files.receive("https://s", &about("d.gif")).unwrap());
        assert_eq!(fs::read_dir(&files.dir).unwrap().count(), 1, "something was left behind");
        fs::remove_dir_all(files.dir).unwrap();
    }

    #[test]
    fn finds_hidden_playlists() {
        let path = std::env::temp_dir().join(format!("ntfly-sound-{:08x}", fastrand::u32(..)));
        let tag = |size: u8| [b"ID3\x04\0\0\0\0\0", &[size][..], &vec![b'x'; size.into()]].concat();
        let hides = |parts: &[&[u8]]| {
            fs::write(&path, parts.concat()).unwrap();
            hides_something(&path).unwrap()
        };
        let sound = b"\xff\xfb\x90\x64\0\0\0\0";
        assert!(!hides(&[sound]) && !hides(&[&tag(40), sound]) && !hides(&[&tag(4), &tag(5), &[0; 900], sound]));
        assert!(!hides(&[&tag(40), b"fLaC...."]));
        for list in [&b"#EXTM3U\nhttp://x/"[..], b"<?xml version='1.0'?><MPD>", b"ffconcat version 1.0", b""] {
            assert!(hides(&[&tag(40), list]) && hides(&[&tag(4), &tag(5), &[0; 900], list]));
        }
        // A tag that claims to be longer than the file.
        assert!(hides(&[b"ID3\x04\0\0\x7f\x7f\x7f\x7f", sound]));
        assert!(!is_what_it_says(b"\xff\xff\xff\xff12345678", Media::Audio));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn names_older_copies() {
        let files = Files::new(std::env::temp_dir().join(format!("ntfly-old-{:08x}", fastrand::u32(..))));
        let about: Attachment =
            serde_json::from_value(serde_json::json!({ "name": "cat.gif", "url": "https://s/file/a" })).unwrap();
        fs::create_dir_all(&files.dir).unwrap();
        let old = files.folder("https://s", &about.url);
        fs::write(&old, "GIF89a......").unwrap();
        for _ in 0..2 {
            assert_eq!(files.find("https://s", &about).unwrap(), Some(old.join("cat.gif")));
        }
        files.forget(&[("https://s".into(), about.url.clone())]);
        assert_eq!(files.find("https://s", &about).unwrap(), None);
        fs::remove_dir_all(files.dir).unwrap();
    }
}
