//! Exported files with messages, and with the pictures, videos and sounds that came with them. That can be a
//! lot, so these are written and read one at a time.

use std::{
    cell::{Cell, RefCell},
    fmt,
    io::{self, Read, Write},
};

use anyhow::{Error, Result};
use serde::{
    Deserialize, Serialize,
    de::{DeserializeOwned, DeserializeSeed, Deserializer, Error as _, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value};

use crate::store::{Kept, Place};

/// The names of the two lists. Everything else in the file is settings.
pub const MESSAGES: &str = "messages";
pub const ATTACHMENTS: &str = "attachments";
/// All of the settings, each message and each piece of a file must be smaller than this.
const MOST: u64 = 64 * 1024 * 1024;
/// How much of a file is in one piece. It can be divided by three, so that base64 needs no filling.
const PIECE: u64 = 768 * 1024;

/// What is read one at a time.
// It is taken apart as soon as it was read.
#[allow(clippy::large_enum_variant)]
pub enum Part {
    Message(Kept),
    Piece(Piece),
}

/// A part of a file that came with a message. The pieces of one file follow each other.
#[derive(Debug, Deserialize, Serialize)]
pub struct Piece {
    pub server: String,
    pub topic: String,
    pub sequence: String,
    #[serde(with = "base64")]
    pub data: Vec<u8>,
}

impl Piece {
    pub fn place(&self) -> Place {
        (self.server.clone(), self.topic.clone(), self.sequence.clone())
    }
}

/// Writes the settings, then the messages, then the files.
pub struct Writer<W> {
    out: W,
    /// What stands before the next item.
    before: &'static str,
}

impl<W: Write> Writer<W> {
    pub fn new(mut out: W, settings: &impl Serialize) -> Result<Self> {
        let settings = serde_json::to_string_pretty(settings)?;
        // The lists go in before its end.
        let open = settings.strip_suffix("\n}").unwrap_or(&settings);
        write!(out, "{open},\n  \"{MESSAGES}\": [")?;
        Ok(Self { out, before: "\n" })
    }

    fn item(&mut self, item: &impl Serialize) -> Result<()> {
        self.out.write_all(self.before.as_bytes())?;
        self.before = ",\n";
        Ok(serde_json::to_writer(&mut self.out, item)?)
    }

    pub fn message(&mut self, message: &Kept) -> Result<()> {
        self.item(message)
    }

    /// From here on, there are only files.
    pub fn end_messages(&mut self) -> Result<()> {
        self.before = "\n";
        Ok(write!(self.out, "\n  ],\n  \"{ATTACHMENTS}\": [")?)
    }

    pub fn file(&mut self, (server, topic, sequence): Place, mut from: impl Read) -> Result<()> {
        let mut piece = Piece { server, topic, sequence, data: Vec::new() };
        loop {
            piece.data.clear();
            from.by_ref().take(PIECE).read_to_end(&mut piece.data)?;
            if piece.data.is_empty() {
                return Ok(());
            }
            self.item(&piece)?;
        }
    }

    pub fn finish(mut self) -> Result<W> {
        self.out.write_all(b"\n  ]\n}\n")?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// Reads such a file, or one without messages. Returns the settings, as far as it got, and `each` gets the rest.
pub fn read(from: impl Read, each: &mut dyn FnMut(Part) -> Result<()>) -> (Map<String, Value>, Result<()>) {
    let (mut settings, left, failed) = (Map::new(), Cell::new(MOST), RefCell::new(None));
    let scan = Scan { settings: &mut settings, left: &left, each: &RefCell::new(each), failed: &failed };
    let mut json = serde_json::Deserializer::from_reader(Limited { from, left: &left });
    let result = json.deserialize_map(scan).and_then(|()| json.end());
    // What `each` said tells more than that it stopped the reading.
    let result = match failed.take() {
        Some(e) => Err(e),
        None => result.map_err(Error::from),
    };
    (settings, result)
}

/// Refuses to read on when a single part is too large.
struct Limited<'a, R> {
    from: R,
    left: &'a Cell<u64>,
}

impl<R: Read> Read for Limited<'_, R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let size = self.from.read(to)?;
        let left = self.left.get().checked_sub(size as u64);
        self.left.set(left.ok_or_else(|| io::Error::other("a part of it is too large"))?);
        Ok(size)
    }
}

struct Scan<'a, 'f> {
    settings: &'a mut Map<String, Value>,
    left: &'a Cell<u64>,
    each: &'a RefCell<&'f mut dyn FnMut(Part) -> Result<()>>,
    failed: &'a RefCell<Option<Error>>,
}

impl<'de> Visitor<'de> for Scan<'_, '_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an exported file")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let (left, each, failed) = (self.left, self.each, self.failed);
        while let Some(key) = map.next_key::<String>()? {
            match &*key {
                MESSAGES => map.next_value_seed(List { left, each, failed, part: Part::Message })?,
                ATTACHMENTS => map.next_value_seed(List { left, each, failed, part: Part::Piece })?,
                _ => {
                    let value = map.next_value()?;
                    self.settings.insert(key, value);
                    continue;
                }
            }
            self.settings.insert(key, Value::Bool(true));
        }
        Ok(())
    }
}

/// A list of which only one item at a time is in memory.
struct List<'a, 'f, T> {
    left: &'a Cell<u64>,
    each: &'a RefCell<&'f mut dyn FnMut(Part) -> Result<()>>,
    failed: &'a RefCell<Option<Error>>,
    part: fn(T) -> Part,
}

impl<'de, T: DeserializeOwned> DeserializeSeed<'de> for List<'_, '_, T> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<(), D::Error> {
        from.deserialize_seq(self)
    }
}

impl<'de, T: DeserializeOwned> Visitor<'de> for List<'_, '_, T> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a list")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<(), A::Error> {
        loop {
            self.left.set(MOST);
            let Some(item) = list.next_element()? else { return Ok(()) };
            if let Err(e) = (self.each.borrow_mut())((self.part)(item)) {
                self.failed.replace(Some(e));
                return Err(A::Error::custom("stopped"));
            }
        }
    }
}

/// Bytes as text, in the usual way for JSON.
mod base64 {
    use base64::{Engine, prelude::BASE64_STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(data: &[u8], to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&BASE64_STANDARD.encode(data))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<u8>, D::Error> {
        BASE64_STANDARD.decode(String::deserialize(from)?).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::bail;
    use serde_json::json;

    use super::*;

    fn message(id: &str) -> Kept {
        let message = json!({"id": id, "time": 1, "event": "message", "topic": "t", "message": "Grüße ]}"});
        Kept {
            server: "https://s".into(),
            message: serde_json::from_value(message).unwrap(),
            sent: false,
            pinned: true,
        }
    }

    #[test]
    fn brings_back_what_it_wrote() {
        let big: Vec<u8> = (0..PIECE * 2 + 5).map(|i| (i % 251) as u8).collect();
        let place = |sequence: &str| ("https://s".into(), "t".into(), sequence.into());
        let mut writer = Writer::new(Vec::new(), &json!({"a": {"b": 1}})).unwrap();
        for id in ["1", "2"] {
            writer.message(&message(id)).unwrap();
        }
        writer.end_messages().unwrap();
        writer.file(place("1"), &*big).unwrap();
        writer.file(place("2"), &b"small"[..]).unwrap();
        let file = writer.finish().unwrap();

        let (mut ids, mut files) = (Vec::new(), Vec::<(Place, Vec<u8>)>::new());
        let (settings, result) = read(&*file, &mut |part| {
            match part {
                Part::Message(m) => ids.push((m.message.id, m.pinned)),
                Part::Piece(piece) => match files.last_mut().filter(|(place, _)| *place == piece.place()) {
                    Some((_, data)) => data.extend(piece.data),
                    None => files.push((piece.place(), piece.data)),
                },
            }
            Ok(())
        });
        result.unwrap();
        assert_eq!(Value::from(settings), json!({"a": {"b": 1}, "messages": true, "attachments": true}));
        assert_eq!(ids, [("1".into(), true), ("2".into(), true)]);
        assert!(files == [(place("1"), big), (place("2"), b"small".to_vec())]);

        // Without any of them, and with an end that is missing.
        let mut empty = Writer::new(Vec::new(), &json!({"a": 1})).unwrap();
        empty.end_messages().unwrap();
        assert!(read(&*empty.finish().unwrap(), &mut |_| bail!("nothing is in it")).1.is_ok());
        let (settings, result) = read(&file[..file.len() / 2], &mut |_| Ok(()));
        assert!(result.is_err() && settings["a"]["b"] == 1);
        let why = read(&*file, &mut |_| bail!("the disk is full")).1.unwrap_err();
        assert_eq!(why.to_string(), "the disk is full");
    }

    #[test]
    fn stops_at_what_is_too_large() {
        let endless = br#"{"a": ""#.chain(io::repeat(b'x'));
        assert!(read(endless, &mut |_| Ok(())).1.unwrap_err().to_string().contains("too large"));
    }
}
