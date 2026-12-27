//! Message history, in one SQLite file.

use std::path::Path;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::message::{Event, Message};

pub struct Store {
    db: Connection,
}

/// What a message changed.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    /// Already handled earlier, or not something to store.
    Nothing,
    New,
    Updated,
    Cleared,
    Deleted,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::setup(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(db: Connection) -> Result<Self> {
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = -256;
             CREATE TABLE IF NOT EXISTS message (
                 server TEXT NOT NULL, topic TEXT NOT NULL, sequence TEXT NOT NULL,
                 time INTEGER NOT NULL, unread INTEGER NOT NULL, json TEXT NOT NULL,
                 PRIMARY KEY (server, topic, sequence)
             ) WITHOUT ROWID;
             CREATE INDEX IF NOT EXISTS message_time ON message (server, topic, time);
             CREATE INDEX IF NOT EXISTS message_unread ON message (server, topic) WHERE unread;
             -- Message ids already handled, so that a replay after reconnecting changes nothing.
             CREATE TABLE IF NOT EXISTS seen (
                 server TEXT NOT NULL, id TEXT NOT NULL, time INTEGER NOT NULL,
                 PRIMARY KEY (server, id)
             ) WITHOUT ROWID;
             -- The newest server time handled for each topic.
             CREATE TABLE IF NOT EXISTS cursor (
                 server TEXT NOT NULL, topic TEXT NOT NULL, time INTEGER NOT NULL,
                 PRIMARY KEY (server, topic)
             ) WITHOUT ROWID;",
        )?;
        Ok(Self { db })
    }

    /// Server time to continue from, or None if this topic was never fetched.
    pub fn cursor(&self, server: &str, topic: &str) -> Result<Option<i64>> {
        Ok(self
            .db
            .prepare_cached("SELECT time FROM cursor WHERE server = ? AND topic = ?")?
            .query_row(params![server, topic], |r| r.get(0))
            .optional()?)
    }

    /// Remembers that a topic was fetched, even if it held no messages.
    pub fn mark_fetched(&self, server: &str, topic: &str) -> Result<()> {
        self.db.execute("INSERT INTO cursor VALUES (?, ?, 0) ON CONFLICT DO NOTHING", params![server, topic])?;
        Ok(())
    }

    pub fn apply(&mut self, server: &str, m: &Message, unread: bool) -> Result<Change> {
        if !matches!(m.event, Event::Message | Event::MessageClear | Event::MessageDelete) {
            return Ok(Change::Nothing);
        }
        let tx = self.db.transaction()?;
        let fresh =
            tx.execute("INSERT INTO seen VALUES (?, ?, ?) ON CONFLICT DO NOTHING", params![server, m.id, m.time])?;
        if fresh == 0 {
            return Ok(Change::Nothing);
        }
        let key = params![server, m.topic, m.sequence()];
        let change = match m.event {
            Event::MessageDelete => {
                tx.execute("DELETE FROM message WHERE server = ? AND topic = ? AND sequence = ?", key)?;
                Change::Deleted
            }
            Event::MessageClear => {
                tx.execute("UPDATE message SET unread = 0 WHERE server = ? AND topic = ? AND sequence = ?", key)?;
                Change::Cleared
            }
            _ => {
                let existed: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM message WHERE server = ? AND topic = ? AND sequence = ?)",
                    key,
                    |r| r.get(0),
                )?;
                tx.execute(
                    "INSERT OR REPLACE INTO message VALUES (?, ?, ?, ?, ?, ?)",
                    params![server, m.topic, m.sequence(), m.time, unread, serde_json::to_string(m)?],
                )?;
                if existed { Change::Updated } else { Change::New }
            }
        };
        tx.execute(
            "INSERT INTO cursor VALUES (?, ?, ?)
             ON CONFLICT DO UPDATE SET time = max(time, excluded.time)",
            params![server, m.topic, m.time],
        )?;
        tx.commit()?;
        Ok(change)
    }

    pub fn unread(&self, server: &str, topic: &str) -> Result<u32> {
        Ok(self
            .db
            .prepare_cached("SELECT count(*) FROM message WHERE server = ? AND topic = ? AND unread")?
            .query_row(params![server, topic], |r| r.get(0))?)
    }

    pub fn mark_read(&self, server: &str, topic: &str, sequence: Option<&str>) -> Result<()> {
        self.db.execute(
            "UPDATE message SET unread = 0
             WHERE server = ?1 AND topic = ?2 AND unread AND (?3 IS NULL OR sequence = ?3)",
            params![server, topic, sequence],
        )?;
        Ok(())
    }

    /// The newest messages of a topic, newest first.
    pub fn recent(&self, server: &str, topic: &str, limit: u32) -> Result<Vec<Message>> {
        let mut query = self
            .db
            .prepare_cached("SELECT json FROM message WHERE server = ? AND topic = ? ORDER BY time DESC LIMIT ?")?;
        let rows = query.query_map(params![server, topic, limit], |r| r.get::<_, String>(0))?;
        rows.map(|json| Ok(serde_json::from_str(&json?)?)).collect()
    }

    /// Removes messages older than `days`, and ids too old for a server to replay.
    pub fn prune(&self, now: i64, days: u32) -> Result<()> {
        const DAY: i64 = 86_400;
        if days > 0 {
            self.db.execute("DELETE FROM message WHERE time < ?", [now - i64::from(days) * DAY])?;
        }
        self.db.execute(
            "DELETE FROM seen WHERE time < ?1 AND time < (SELECT min(time) FROM cursor WHERE cursor.server = seen.server)",
            [now - 30 * DAY],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "https://s";

    fn msg(id: &str, time: i64, event: &str, seq: Option<&str>) -> Message {
        serde_json::from_value(serde_json::json!({
            "id": id, "time": time, "event": event, "topic": "t", "sequence_id": seq, "message": id,
        }))
        .unwrap()
    }

    #[test]
    fn follows_a_sequence() {
        let mut s = Store::in_memory().unwrap();
        assert_eq!(s.apply(S, &msg("a", 1, "message", None), true).unwrap(), Change::New);
        assert_eq!(s.apply(S, &msg("b", 2, "message", Some("a")), true).unwrap(), Change::Updated);
        // Replays do not bring old text back.
        assert_eq!(s.apply(S, &msg("a", 1, "message", None), true).unwrap(), Change::Nothing);
        assert_eq!(s.recent(S, "t", 9).unwrap()[0].message, "b");
        assert_eq!(s.unread(S, "t").unwrap(), 1);
        assert_eq!(s.apply(S, &msg("c", 3, "message_clear", Some("a")), true).unwrap(), Change::Cleared);
        assert_eq!((s.unread(S, "t").unwrap(), s.recent(S, "t", 9).unwrap().len()), (0, 1));
        assert_eq!(s.apply(S, &msg("d", 4, "message_delete", Some("a")), true).unwrap(), Change::Deleted);
        assert!(s.recent(S, "t", 9).unwrap().is_empty());
        assert_eq!(s.cursor(S, "t").unwrap(), Some(4));
    }

    #[test]
    fn tracks_fetched_and_read() {
        let mut s = Store::in_memory().unwrap();
        assert_eq!(s.cursor(S, "t").unwrap(), None);
        s.mark_fetched(S, "t").unwrap();
        assert_eq!(s.cursor(S, "t").unwrap(), Some(0));
        s.apply(S, &msg("a", 1, "message", None), true).unwrap();
        s.apply(S, &msg("b", 2, "message", None), true).unwrap();
        s.mark_fetched(S, "t").unwrap();
        assert_eq!(s.cursor(S, "t").unwrap(), Some(2));
        s.mark_read(S, "t", Some("a")).unwrap();
        assert_eq!(s.unread(S, "t").unwrap(), 1);
        s.mark_read(S, "t", None).unwrap();
        assert_eq!(s.unread(S, "t").unwrap(), 0);
    }

    #[test]
    fn prunes_old_messages() {
        let mut s = Store::in_memory().unwrap();
        s.apply(S, &msg("old", 0, "message", None), true).unwrap();
        s.apply(S, &msg("new", 86_400 * 100, "message", None), true).unwrap();
        s.prune(86_400 * 100, 90).unwrap();
        assert_eq!(s.recent(S, "t", 9).unwrap().len(), 1);
    }
}
