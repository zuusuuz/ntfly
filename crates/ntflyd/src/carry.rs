//! Brings messages, and what came with them, into an exported file and out of it again. That can take a while,
//! so it has a connection to the history of its own, and runs next to everything else.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use ntfly_core::{
    config::Config,
    message::{Attachment, Event, Message},
    parts::Part,
    store::{Kept, Place, Store},
    transfer::{Count, Export, Preview, Size},
};

use crate::files::{Arriving, Files};

/// So many messages are added at once. In between, others can write to the history.
const BATCH: usize = 500;

/// Where messages and their files are.
#[derive(Clone)]
pub struct Carrier {
    pub history: PathBuf,
    pub images: PathBuf,
}

/// Topics, as their server and name.
type Topics = [(String, String)];

/// Runs something that may take a while, without holding up the rest.
pub async fn aside<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work).await.context("it was interrupted")?
}

/// Only counts what is written.
#[derive(Default)]
struct Counter(u64);

impl Write for Counter {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.0 += from.len() as u64;
        Ok(from.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Creates a file with `write`, or none if that fails.
pub fn create(to: &Path, write: impl FnOnce(BufWriter<&fs::File>) -> Result<()>) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // It is as private as the history itself.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(to).context("cannot write the file")?;
    // Also where there was one. Some sticks and network folders know no permissions.
    #[cfg(unix)]
    let _ = file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600));
    // The disk may turn out to be full only when everything has to be on it.
    let result = write(BufWriter::new(&file)).and_then(|()| Ok(file.sync_all()?)).context("cannot write the file");
    if result.is_err() {
        drop(file);
        let _ = fs::remove_file(to);
    }
    result
}

impl Carrier {
    fn open(&self) -> Result<(Store, Files)> {
        Ok((Store::open(&self.history)?, Files::new(self.images.clone())))
    }

    /// Passes on the messages, and returns where the files are that came with them.
    fn messages(&self, without: &Topics, mut each: impl FnMut(&Kept) -> Result<()>) -> Result<Vec<(Place, PathBuf)>> {
        let (store, files) = self.open()?;
        let (mut copies, mut known) = (Vec::new(), HashSet::new());
        store.each_kept(without, |kept| {
            each(&kept)?;
            let Kept { server, message: m, .. } = kept;
            let Some(file) = m.attachment.as_ref().filter(|file| can_travel(file)) else { return Ok(()) };
            if let Some(copy) = files.find(&server, file)?
                && known.insert(copy.clone())
            {
                copies.push(((server, m.topic.clone(), m.sequence().to_owned()), copy));
            }
            Ok(())
        })?;
        Ok(copies)
    }

    pub fn export(&self, export: Export, to: &Path, without: &Topics, attachments: bool) -> Result<()> {
        create(to, |out| {
            let mut writer = export.write_with(out)?;
            let copies = self.messages(without, |kept| writer.message(kept))?;
            writer.end_messages()?;
            for (place, copy) in copies.into_iter().filter(|_| attachments) {
                // Its message may have been deleted in the meantime.
                if let Ok(copy) = fs::File::open(copy) {
                    writer.file(place, copy)?;
                }
            }
            writer.finish().map(drop)
        })
    }

    pub fn measure(&self, export: Export, without: &Topics) -> Result<Size> {
        let mut size = Size::default();
        let mut settings = Counter::default();
        export.write(&mut settings)?;
        size.settings = settings.0;
        let mut messages = Counter::default();
        let copies = self.messages(without, |kept| {
            size.messages += 1;
            serde_json::to_writer(&mut messages, kept)?;
            // The comma and the new line.
            messages.0 += 2;
            Ok(())
        })?;
        size.messages_size = messages.0;
        for (_, copy) in copies {
            if let Ok(about) = fs::metadata(copy) {
                size.files += 1;
                // As text, three bytes take four.
                size.files_size += about.len().div_ceil(3) * 4;
            }
        }
        Ok(size)
    }

    /// What an import would do, with the messages counted.
    pub fn preview(&self, from: &Path, here: &Config, now: i64) -> Result<Preview> {
        let (store, files) = self.open()?;
        // How long messages are kept is known only at the end, so their times have to wait.
        let mut found: HashMap<(String, String), (Count, Vec<i64>)> = HashMap::new();
        let mut last = None;
        let export = Export::read(from, &mut |part| {
            match part {
                Part::Message(Kept { server, message: m, pinned, .. }) => {
                    if m.event == Event::Message && !store.has(&server, &m.topic, m.sequence())? {
                        let (count, times) = found.entry((server, m.topic)).or_default();
                        count.new += 1;
                        times.extend((!pinned).then_some(m.time));
                    }
                }
                Part::Piece(piece) => {
                    let place = Some(piece.place()).filter(|place| last.as_ref() != Some(place));
                    let Some(place) = place else { return Ok(()) };
                    let here = store.find(&place.0, &place.1, &place.2)?;
                    if here.is_none_or(|m| wanted(&files, &place.0, &m).is_some()) {
                        found.entry((place.0.clone(), place.1.clone())).or_default().0.files += 1;
                    }
                    last = Some(place);
                }
            }
            Ok(())
        })?;
        let mut preview = export.preview(here);
        let (keep, keep_there) = (here.history.seconds(), export.history().seconds());
        for topic in &mut preview.topics {
            let Some((count, times)) = found.remove(&(topic.server.clone(), topic.name.clone())) else { continue };
            let older = |keep| times.iter().filter(|time| is_old(**time, keep, now)).count() as u32;
            topic.messages = Count { old: older(keep), old_there: older(keep_there), ..count };
        }
        Ok(preview)
    }

    /// Adds the messages in a file to the topics that are here, and what came with them.
    pub fn import(&self, from: &Path, here: &Config, now: i64) -> Result<()> {
        let (mut store, files) = self.open()?;
        let topics: HashSet<(&str, &str)> =
            here.servers.iter().flat_map(|s| s.topics.iter().map(|t| (&*s.url, &*t.name))).collect();
        let keep = here.history.seconds();
        let mut batch = Vec::new();
        let mut last: Option<Place> = None;
        let mut arriving: Option<Arriving> = None;
        Export::read(from, &mut |part| {
            match part {
                Part::Message(kept) => {
                    let m = &kept.message;
                    let fits = m.event == Event::Message && topics.contains(&(&*kept.server, &*m.topic));
                    if fits && (kept.pinned || !is_old(m.time, keep, now)) {
                        batch.push(kept);
                    }
                    if batch.len() >= BATCH {
                        store.add(&std::mem::take(&mut batch))?;
                    }
                }
                Part::Piece(piece) => {
                    let place = piece.place();
                    if last.as_ref() != Some(&place) {
                        store.add(&std::mem::take(&mut batch))?;
                        arriving.take().map_or(Ok(()), Arriving::finish)?;
                        let message = store.find(&place.0, &place.1, &place.2)?;
                        let file = message.as_ref().and_then(|m| wanted(&files, &place.0, m));
                        arriving = file.map(|file| files.receive(&place.0, file)).transpose()?;
                        last = Some(place);
                    }
                    if let Some(arriving) = &mut arriving {
                        arriving.add(&piece.data)?;
                    }
                }
            }
            Ok(())
        })?;
        arriving.map_or(Ok(()), Arriving::finish)?;
        store.add(&batch)
    }
}

fn is_old(time: i64, keep: i64, now: i64) -> bool {
    keep > 0 && time < now - keep
}

fn can_travel(file: &Attachment) -> bool {
    file.media().is_some() && !file.is_from_giphy()
}

/// The file of a message, if it can be kept here and is not here yet.
fn wanted<'a>(files: &Files, server: &str, message: &'a Message) -> Option<&'a Attachment> {
    message.attachment.as_ref().filter(|file| can_travel(file) && files.find(server, file).is_ok_and(|f| f.is_none()))
}
