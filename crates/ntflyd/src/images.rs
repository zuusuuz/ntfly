//! Copies of images that came with messages. Servers delete attachments after a few hours,
//! and the window should show them for as long as it shows the message.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use ntfly_core::{
    config::Server,
    message::{Attachment, is_safe_link},
};
use reqwest::Response;
use tokio::io::AsyncWriteExt;

use crate::server;

/// Larger ones open in the browser instead.
const MAX_SIZE: u64 = 10 * 1024 * 1024;

pub struct Images {
    dir: PathBuf,
}

impl Images {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Another version of Rust may give other names. The image is then fetched again if it still exists.
    fn path(&self, server: &str, url: &str) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        (server, url).hash(&mut hasher);
        self.dir.join(format!("{:016x}", hasher.finish()))
    }

    /// The local copy of an image, fetched if there is none yet. `anywhere` also allows other
    /// computers than the ntfy server. They learn that the message was read, so the user decides.
    pub async fn get(&self, server: &Server, file: &Attachment, anywhere: bool) -> Result<PathBuf> {
        let path = self.path(&server.url, &file.url);
        if path.exists() {
            return Ok(path);
        }
        if file.size.is_some_and(|size| size > MAX_SIZE) {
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
        let result = save(response, &part).await.and_then(|()| Ok(fs::rename(&part, &path)?));
        if result.is_err() {
            let _ = fs::remove_file(&part);
        }
        result.map(|()| path)
    }

    pub fn forget(&self, server: &str, urls: &[String]) {
        for url in urls {
            let _ = fs::remove_file(self.path(server, url));
        }
    }

    /// Removes copies older than `days`, like the history does with messages.
    pub fn prune(&self, days: u32) {
        let limit = Duration::from_secs(u64::from(days) * 24 * 60 * 60);
        let Ok(files) = fs::read_dir(&self.dir) else { return };
        for file in files.flatten() {
            let made = file.metadata().and_then(|m| m.modified()).unwrap_or_else(|_| SystemTime::now());
            // What is left of an interrupted download goes as well.
            let unfinished = file.path().extension().is_some();
            if unfinished || days > 0 && made.elapsed().is_ok_and(|age| age > limit) {
                let _ = fs::remove_file(file.path());
            }
        }
    }
}

/// Without the login or the certificate of any server.
async fn fetch_elsewhere(url: &str) -> Result<Response> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(60)).build()?;
    let response = client.get(url).send().await.map_err(reqwest::Error::without_url)?;
    if !response.status().is_success() {
        bail!("the server answered {}", response.status());
    }
    Ok(response)
}

async fn save(response: Response, path: &std::path::Path) -> Result<()> {
    let mut file = tokio::fs::File::create(path).await.context("cannot save the image")?;
    let mut body = response.bytes_stream();
    let mut size = 0;
    let mut start = Vec::new();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(reqwest::Error::without_url)?;
        size += chunk.len() as u64;
        if size > MAX_SIZE {
            bail!("it is too large to show here");
        }
        if start.len() < 12 {
            start.extend(chunk.iter().take(12 - start.len()));
            if start.len() == 12 && !is_picture(&start) {
                bail!("it is not an image");
            }
        }
        file.write_all(&chunk).await?;
    }
    if start.len() < 12 {
        bail!("it is not an image");
    }
    file.flush().await?;
    Ok(())
}

/// Only plain picture formats. SVG and others can do more than show a picture.
fn is_picture(start: &[u8]) -> bool {
    start.starts_with(b"\x89PNG\r\n\x1a\n")
        || start.starts_with(b"\xff\xd8\xff")
        || start.starts_with(b"GIF8")
        || start.starts_with(b"RIFF") && start[8..].starts_with(b"WEBP")
}
