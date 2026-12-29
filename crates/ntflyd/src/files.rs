//! Copies of pictures, videos and sounds that came with messages. Servers delete attachments
//! after a few hours, and the window should show them for as long as it shows the message.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Read,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use ntfly_core::{
    api::Copy,
    config::Server,
    message::{Attachment, Media, is_safe_link},
};
use reqwest::Response;
use tokio::io::AsyncWriteExt;

use crate::server;

/// Larger ones wait for the user's click. By default, ntfy takes none that are larger.
pub const MAX_UNASKED: u64 = 15 * 1024 * 1024;
/// Larger ones open in the browser instead.
const MAX_SIZE: u64 = 500 * 1024 * 1024;
/// A picture is unpacked as a whole, unlike a video.
const MAX_PICTURE: u64 = 50 * 1024 * 1024;

pub struct Files {
    dir: PathBuf,
}

impl Files {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Another version of Rust may give other names. The file is then fetched again if it still exists.
    fn path(&self, server: &str, url: &str) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        (server, url).hash(&mut hasher);
        self.dir.join(format!("{:016x}", hasher.finish()))
    }

    /// The local copy of a file, fetched if there is none yet. `anywhere` also allows other
    /// computers than the ntfy server. They learn that the message was read, so the user decides.
    pub async fn get(&self, server: &Server, file: &Attachment, anywhere: bool, most: u64) -> Result<Copy> {
        let media = file.media().context("it cannot be shown here")?;
        let path = self.path(&server.url, &file.url);
        if !path.exists() {
            let most = if media == Media::Image { most.min(MAX_PICTURE) } else { most.min(MAX_SIZE) };
            if file.size.is_some_and(|size| size > most) {
                bail!("it is too large to show here");
            }
            let response = match file.on_server(&server.url) {
                Some(place) => server::download(server, place).await?,
                None if anywhere && is_safe_link(&file.url) => fetch_elsewhere(&file.url).await?,
                None => bail!("it is on another server"),
            };
            fs::create_dir_all(&self.dir)?;
            // Under another name until it is complete.
            let part = path.with_extension(format!("{:08x}", fastrand::u32(..)));
            let result = save(response, &part, media, most).await.and_then(|()| Ok(fs::rename(&part, &path)?));
            if result.is_err() {
                let _ = fs::remove_file(&part);
            }
            result?;
        }
        let mut start = [0; 21];
        let length = fs::File::open(&path)?.read(&mut start)?;
        Ok(Copy { moves: moves(&start[..length]), path })
    }

    /// Removes the copies of files, given as their server and address.
    pub fn forget(&self, files: &[(String, String)]) {
        for (server, url) in files {
            let _ = fs::remove_file(self.path(server, url));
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

/// Without the login or the certificate of any server.
async fn fetch_elsewhere(url: &str) -> Result<Response> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()?;
    let response = client.get(url).send().await.map_err(reqwest::Error::without_url)?;
    if !response.status().is_success() {
        bail!("the server answered {}", response.status());
    }
    Ok(response)
}

async fn save(response: Response, path: &std::path::Path, media: Media, most: u64) -> Result<()> {
    let mut file = tokio::fs::File::create(path).await.context("cannot save the file")?;
    let mut body = response.bytes_stream();
    let mut size = 0;
    let mut start = Vec::new();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(reqwest::Error::without_url)?;
        size += chunk.len() as u64;
        if size > most {
            bail!("it is too large to show here");
        }
        if start.len() < 12 {
            start.extend(chunk.iter().take(12 - start.len()));
            if start.len() == 12 && !is_what_it_says(&start, media) {
                break;
            }
        }
        file.write_all(&chunk).await?;
    }
    if start.len() < 12 || !is_what_it_says(&start, media) {
        bail!("its content is of another kind");
    }
    file.flush().await?;
    Ok(())
}

/// Looks at the first 12 bytes. Only plain formats may pass: SVG and playlists, for example,
/// can make a program open other files and addresses.
fn is_what_it_says(start: &[u8], media: Media) -> bool {
    let riff = |kind: &[u8]| start.starts_with(b"RIFF") && start[8..].starts_with(kind);
    if media == Media::Image {
        return start.starts_with(b"\x89PNG\r\n\x1a\n")
            || start.starts_with(b"\xff\xd8\xff")
            || start.starts_with(b"GIF8")
            || riff(b"WEBP");
    }
    // MP4 and MOV start with a block of any of these kinds. Many containers hold either media.
    [b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip"].iter().any(|kind| start[4..].starts_with(*kind))
        || start.starts_with(b"\x1a\x45\xdf\xa3") // WebM and Matroska
        || start.starts_with(b"OggS")
        || start.starts_with(b"fLaC")
        || start.starts_with(b"ID3")
        || start[0] == 0xff && start[1] & 0xe0 == 0xe0 // MP3 and AAC
        || riff(b"WAVE")
        || riff(b"AVI ")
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
        assert!(moves(b"RIFF....WEBPVP8X....\x12") && !moves(b"RIFF....WEBPVP8X....\x10"));
        assert!(!moves(b"RIFF....WEBPVP8 .......") && moves(b"GIF89a"));
    }
}
