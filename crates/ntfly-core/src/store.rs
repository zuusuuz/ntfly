//! Message history, in one SQLite file.

use std::path::Path;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::message::{Event, Message};

pub struct Store {
    db: Connection,
}

/// A message from the history.
pub struct Stored {
    pub server: String,
    pub message: Message,
    pub unread: bool,
    /// It was sent from here.
    pub sent: bool,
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
             ) WITHOUT ROWID;
             -- Messages that were sent from here.
             CREATE TABLE IF NOT EXISTS sent (
                 server TEXT NOT NULL, topic TEXT NOT NULL, sequence TEXT NOT NULL,
                 PRIMARY KEY (server, topic, sequence)
             ) WITHOUT ROWID;",
        )?;
        // Added later: the order in which messages of the same second arrived.
        if db.prepare("SELECT arrival FROM message").is_err() {
            db.execute_batch("ALTER TABLE message ADD COLUMN arrival INTEGER NOT NULL DEFAULT 0")?;
        }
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
                    "INSERT OR REPLACE INTO message (server, topic, sequence, time, unread, json, arrival)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, (SELECT coalesce(max(arrival), 0) + 1 FROM message))",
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

    /// The newest messages whose title or text contains `search`, newest first.
    /// They are from one topic, or from all of them if `topic` is empty.
    pub fn recent(&self, server: &str, topic: &str, search: &str, limit: u32) -> Result<Vec<Stored>> {
        let place = if topic.is_empty() { "?1 IS NOT NULL AND ?2 = ''" } else { "server = ?1 AND topic = ?2" };
        let mut query = self.db.prepare_cached(&format!(
            "SELECT json, unread, EXISTS (
                 SELECT 1 FROM sent s WHERE s.server = m.server AND s.topic = m.topic AND s.sequence = m.sequence
             ), server FROM message m
             WHERE {place} AND (?3 = '' OR
                 instr(lower(coalesce(json ->> 'title', '') || char(10) || coalesce(json ->> 'message', '')), lower(?3)))
             ORDER BY time DESC, arrival DESC LIMIT ?4",
        ))?;
        let rows = query.query_map(params![server, topic, search, limit], |r| {
            Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?;
        rows.map(|row| {
            let (json, unread, sent, server) = row?;
            Ok(Stored { server, message: serde_json::from_str(&json)?, unread, sent })
        })
        .collect()
    }

    /// The addresses of the files that came with a message, or with all of a topic's messages up to a time.
    pub fn files(&self, server: &str, topic: &str, sequence: Option<&str>, until: Option<i64>) -> Result<Vec<String>> {
        let mut query = self.db.prepare(
            "SELECT json ->> '$.attachment.url' AS url FROM message
             WHERE server = ?1 AND topic = ?2 AND (?3 IS NULL OR sequence = ?3)
                 AND (?4 IS NULL OR time <= ?4) AND url IS NOT NULL",
        )?;
        let rows = query.query_map(params![server, topic, sequence, until], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Removes a message, or all of a topic's messages up to a time. They stay away when the server sends them again.
    pub fn delete(&self, server: &str, topic: &str, sequence: Option<&str>, until: Option<i64>) -> Result<()> {
        self.db.execute(
            "DELETE FROM message WHERE server = ?1 AND topic = ?2 AND (?3 IS NULL OR sequence = ?3)
                 AND (?4 IS NULL OR time <= ?4)",
            params![server, topic, sequence, until],
        )?;
        Ok(())
    }

    pub fn find(&self, server: &str, topic: &str, sequence: &str) -> Result<Option<Message>> {
        let json: Option<String> = self
            .db
            .query_row(
                "SELECT json FROM message WHERE server = ? AND topic = ? AND sequence = ?",
                params![server, topic, sequence],
                |r| r.get(0),
            )
            .optional()?;
        Ok(json.map(|json| serde_json::from_str(&json)).transpose()?)
    }

    pub fn mark_sent(&self, server: &str, topic: &str, sequence: &str) -> Result<()> {
        self.db
            .execute("INSERT INTO sent VALUES (?, ?, ?) ON CONFLICT DO NOTHING", params![server, topic, sequence])?;
        Ok(())
    }

    pub fn is_sent(&self, server: &str, topic: &str, sequence: &str) -> Result<bool> {
        Ok(self
            .db
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM sent WHERE server = ? AND topic = ? AND sequence = ?)")?
            .query_row(params![server, topic, sequence], |r| r.get(0))?)
    }

    /// Removes everything about a topic.
    pub fn forget_topic(&mut self, server: &str, topic: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        // Its ids go too, or the messages would be missing if the topic is added again.
        tx.execute(
            "DELETE FROM seen WHERE server = ?1 AND id IN
                 (SELECT json ->> 'id' FROM message WHERE server = ?1 AND topic = ?2)",
            params![server, topic],
        )?;
        for table in ["message", "cursor", "sent"] {
            tx.execute(&format!("DELETE FROM {table} WHERE server = ? AND topic = ?"), params![server, topic])?;
        }
        Ok(tx.commit()?)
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
        assert_eq!(s.recent(S, "t", "", 9).unwrap()[0].message.message, "b");
        assert_eq!(s.unread(S, "t").unwrap(), 1);
        assert_eq!(s.apply(S, &msg("c", 3, "message_clear", Some("a")), true).unwrap(), Change::Cleared);
        assert_eq!((s.unread(S, "t").unwrap(), s.recent(S, "t", "", 9).unwrap().len()), (0, 1));
        assert_eq!(s.apply(S, &msg("d", 4, "message_delete", Some("a")), true).unwrap(), Change::Deleted);
        assert!(s.recent(S, "t", "", 9).unwrap().is_empty());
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
    fn searches_and_forgets() {
        let mut s = Store::in_memory().unwrap();
        s.apply(S, &msg("Disk full", 1, "message", None), true).unwrap();
        s.apply(S, &msg("100% done", 2, "message", None), true).unwrap();
        s.mark_sent(S, "t", "100% done").unwrap();
        let found = |s: &Store, text| s.recent(S, "t", text, 9).unwrap().len();
        assert_eq!((found(&s, "disk"), found(&s, "%"), found(&s, "message"), found(&s, "")), (1, 1, 0, 2));
        let newest = &s.recent(S, "t", "", 1).unwrap()[0];
        assert!(newest.sent && newest.unread && newest.message.id == "100% done");
        s.forget_topic(S, "t").unwrap();
        assert_eq!((found(&s, ""), s.cursor(S, "t").unwrap()), (0, None));
        // Subscribing again brings the messages back.
        assert_eq!(s.apply(S, &msg("Disk full", 1, "message", None), true).unwrap(), Change::New);
    }

    #[test]
    fn deletes_and_lists_everything() {
        let mut s = Store::in_memory().unwrap();
        for (server, id) in [(S, "a"), ("https://other", "b"), (S, "c")] {
            s.apply(server, &msg(id, 1, "message", None), true).unwrap();
        }
        let all = |s: &Store| -> Vec<String> {
            s.recent("", "", "", 9).unwrap().into_iter().map(|m| format!("{} {}", m.server, m.message.id)).collect()
        };
        assert_eq!(all(&s), ["https://s c", "https://other b", "https://s a"]);
        s.delete(S, "t", Some("a"), None).unwrap();
        assert_eq!(all(&s), ["https://s c", "https://other b"]);
        // It does not come back when the server repeats it.
        assert_eq!(s.apply(S, &msg("a", 1, "message", None), true).unwrap(), Change::Nothing);
        s.delete(S, "t", None, Some(0)).unwrap();
        assert_eq!(all(&s).len(), 2);
        s.delete(S, "t", None, Some(1)).unwrap();
        assert_eq!(all(&s), ["https://other b"]);
    }

    #[test]
    fn keeps_the_order_within_a_second() {
        let mut s = Store::in_memory().unwrap();
        for id in ["b", "c", "a"] {
            s.apply(S, &msg(id, 1, "message", None), true).unwrap();
        }
        let ids: Vec<String> = s.recent(S, "t", "", 9).unwrap().into_iter().map(|m| m.message.id).collect();
        assert_eq!(ids, ["a", "c", "b"]);
    }

    #[test]
    fn prunes_old_messages() {
        let mut s = Store::in_memory().unwrap();
        s.apply(S, &msg("old", 0, "message", None), true).unwrap();
        s.apply(S, &msg("new", 86_400 * 100, "message", None), true).unwrap();
        s.prune(86_400 * 100, 90).unwrap();
        assert_eq!(s.recent(S, "t", "", 9).unwrap().len(), 1);
    }
}
