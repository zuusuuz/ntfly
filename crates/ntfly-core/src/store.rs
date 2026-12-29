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

/// Which messages to list.
#[derive(Default)]
pub struct Filter<'a> {
    pub server: &'a str,
    /// Empty for all topics of all servers.
    pub topic: &'a str,
    /// Must be in the title or the text.
    pub search: &'a str,
    /// Seconds since 1970, from the first and before the second.
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// Between these times of any day, in minutes since midnight. It may run past midnight.
    pub clock: Option<(u16, u16)>,
    /// Those that were deleted, instead of the others.
    pub deleted: bool,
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
        // When the user deleted it, in milliseconds. Such messages can be brought back for a while.
        if db.prepare("SELECT deleted FROM message").is_err() {
            db.execute_batch("ALTER TABLE message ADD COLUMN deleted INTEGER")?;
        }
        Ok(Self { db })
    }

    /// Server time to continue from, or None if this topic was never fetched.
    /// The time of day on the user's clock, in minutes since midnight.
    pub fn minute_of_day(&self, time: i64) -> Result<u16> {
        let query = "SELECT strftime('%H', ?1, 'unixepoch', 'localtime') * 60
            + strftime('%M', ?1, 'unixepoch', 'localtime')";
        Ok(self.db.query_row(query, [time], |r| r.get(0))?)
    }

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
                    "SELECT EXISTS (SELECT 1 FROM message
                         WHERE server = ? AND topic = ? AND sequence = ? AND deleted IS NULL)",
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

    /// The newest messages that match, newest first.
    pub fn list(&self, filter: &Filter<'_>, limit: u32) -> Result<Vec<Stored>> {
        let place = if filter.topic.is_empty() { "?1 IS NOT NULL AND ?2 = ''" } else { "server = ?1 AND topic = ?2" };
        let state = if filter.deleted { "NOT NULL" } else { "NULL" };
        let (start, end) = filter.clock.unzip();
        let mut query = self.db.prepare_cached(&format!(
            "SELECT json, unread, EXISTS (
                 SELECT 1 FROM sent s WHERE s.server = m.server AND s.topic = m.topic AND s.sequence = m.sequence
             ), server FROM (
                 SELECT *, strftime('%H', time, 'unixepoch', 'localtime') * 60
                     + strftime('%M', time, 'unixepoch', 'localtime') AS minute FROM message
             ) m
             WHERE {place} AND deleted IS {state} AND (?3 = '' OR
                 instr(lower(coalesce(json ->> 'title', '') || char(10) || coalesce(json ->> 'message', '')), lower(?3)))
             AND (?4 IS NULL OR time >= ?4) AND (?5 IS NULL OR time < ?5)
             AND (?6 IS NULL OR CASE WHEN ?6 <= ?7 THEN minute BETWEEN ?6 AND ?7 ELSE minute >= ?6 OR minute <= ?7 END)
             ORDER BY time DESC, arrival DESC LIMIT ?8",
        ))?;
        let rows = query.query_map(
            params![filter.server, filter.topic, filter.search, filter.from, filter.to, start, end, limit],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        rows.map(|row| {
            let (json, unread, sent, server) = row?;
            Ok(Stored { server, message: serde_json::from_str(&json)?, unread, sent })
        })
        .collect()
    }

    /// Puts a message, or all of a topic's messages, away with the deleted ones. They stay away
    /// when the server sends them again. `now` is in milliseconds and names this deletion.
    pub fn delete(&self, server: &str, topic: &str, sequence: Option<&str>, now: i64) -> Result<()> {
        self.db.execute(
            "UPDATE message SET deleted = ?4, unread = 0
             WHERE server = ?1 AND topic = ?2 AND (?3 IS NULL OR sequence = ?3) AND deleted IS NULL",
            params![server, topic, sequence, now],
        )?;
        Ok(())
    }

    /// Brings back a deleted message, those of one deletion, or all of a topic's.
    pub fn restore(&self, server: &str, topic: &str, sequence: Option<&str>, deletion: Option<i64>) -> Result<()> {
        self.db.execute(
            "UPDATE message SET deleted = NULL
             WHERE server = ?1 AND topic = ?2 AND (?3 IS NULL OR sequence = ?3) AND (?4 IS NULL OR deleted = ?4)",
            params![server, topic, sequence, deletion],
        )?;
        Ok(())
    }

    /// Removes deleted messages for good. Returns the server and the address of the files they came with.
    pub fn purge(&self, server: &str, topic: &str, sequence: Option<&str>) -> Result<Vec<(String, String)>> {
        self.remove(
            "deleted IS NOT NULL AND (?2 = '' OR server = ?1 AND topic = ?2) AND (?3 IS NULL OR sequence = ?3)",
            params![server, topic, sequence],
        )
    }

    /// Removes messages, and returns the server and the address of the files they came with.
    fn remove(&self, which: &str, params: impl rusqlite::Params) -> Result<Vec<(String, String)>> {
        let mut query = self
            .db
            .prepare(&format!("DELETE FROM message WHERE {which} RETURNING server, json ->> '$.attachment.url'"))?;
        let rows = query.query_map(params, |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?)))?;
        let mut files = Vec::new();
        for row in rows {
            let (server, url) = row?;
            files.extend(url.map(|url| (server, url)));
        }
        Ok(files)
    }

    pub fn count_deleted(&self) -> Result<u32> {
        Ok(self
            .db
            .prepare_cached("SELECT count(*) FROM message WHERE deleted IS NOT NULL")?
            .query_row([], |r| r.get(0))?)
    }

    /// The address of the file that came with a message.
    pub fn file(&self, server: &str, topic: &str, sequence: &str) -> Result<Option<String>> {
        Ok(self.find(server, topic, sequence)?.and_then(|m| m.attachment).map(|a| a.url))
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

    /// Removes everything about a topic. Returns the server and the address of the files that came with it.
    pub fn forget_topic(&mut self, server: &str, topic: &str) -> Result<Vec<(String, String)>> {
        // Its ids go too, or the messages would be missing if the topic is added again.
        self.db.execute(
            "DELETE FROM seen WHERE server = ?1 AND id IN
                 (SELECT json ->> 'id' FROM message WHERE server = ?1 AND topic = ?2)",
            params![server, topic],
        )?;
        let files = self.remove("server = ?1 AND topic = ?2", params![server, topic])?;
        for table in ["cursor", "sent"] {
            self.db.execute(&format!("DELETE FROM {table} WHERE server = ? AND topic = ?"), params![server, topic])?;
        }
        Ok(files)
    }

    /// Gives a topic's messages to another topic. That one is then fetched from its start.
    pub fn rename_topic(&mut self, server: &str, from: &str, to: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "UPDATE OR REPLACE message SET topic = ?3, json = json_set(json, '$.topic', ?3)
             WHERE server = ?1 AND topic = ?2",
            params![server, from, to],
        )?;
        tx.execute(
            "UPDATE OR REPLACE sent SET topic = ?3 WHERE server = ?1 AND topic = ?2",
            params![server, from, to],
        )?;
        tx.execute("DELETE FROM cursor WHERE server = ?1 AND topic IN (?2, ?3)", params![server, from, to])?;
        Ok(tx.commit()?)
    }

    /// Removes messages older than `keep` seconds, messages that were deleted longer than
    /// `keep_deleted` seconds ago, and ids too old for a server to replay. 0 removes none.
    /// Returns the server and the address of the files that came with them.
    pub fn prune(&self, now: i64, keep: i64, keep_deleted: i64) -> Result<Vec<(String, String)>> {
        let files = self.remove(
            "?2 > 0 AND time < ?1 - ?2 OR ?3 > 0 AND deleted < (?1 - ?3) * 1000",
            params![now, keep, keep_deleted],
        )?;
        self.db.execute(
            "DELETE FROM seen WHERE time < ?1 AND time < (SELECT min(time) FROM cursor WHERE cursor.server = seen.server)",
            [now - 30 * 24 * 60 * 60],
        )?;
        Ok(files)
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

    impl Store {
        fn recent(&self, server: &str, topic: &str, search: &str, limit: u32) -> Result<Vec<Stored>> {
            self.list(&Filter { server, topic, search, ..Default::default() }, limit)
        }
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
    fn filters_by_time() {
        let mut s = Store::in_memory().unwrap();
        // The same minute of three days, and one three hours later.
        let times = [("a", 0), ("b", 86_400), ("c", 2 * 86_400), ("d", 2 * 86_400 + 3 * 3600)];
        for (id, time) in times {
            s.apply(S, &msg(id, 86_400 * 1000 + time, "message", None), true).unwrap();
        }
        let find = |from: Option<i64>, to: Option<i64>, clock| -> String {
            let day = |t: i64| 86_400 * (1000 + t);
            let filter = Filter { from: from.map(day), to: to.map(day), clock, ..Default::default() };
            s.list(&filter, 9).unwrap().into_iter().map(|m| m.message.id).collect()
        };
        assert_eq!(find(None, None, None), "dcba");
        assert_eq!(find(Some(1), None, None), "dcb");
        assert_eq!(find(Some(1), Some(2), None), "b");
        // Wherever this test runs, midnight there is some minute here.
        let minute = s.minute_of_day(0).unwrap();
        assert_eq!(find(None, None, Some((minute, minute))), "cba");
        assert_eq!(find(None, None, Some(((minute + 1) % 1440, (minute + 1439) % 1440))), "d");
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
        s.delete(S, "t", Some("a"), 1000).unwrap();
        assert_eq!(all(&s), ["https://s c", "https://other b"]);
        // It does not come back when the server repeats it.
        assert_eq!(s.apply(S, &msg("a", 1, "message", None), true).unwrap(), Change::Nothing);
        s.delete(S, "t", None, 2000).unwrap();
        assert_eq!((all(&s), s.unread(S, "t").unwrap()), (vec!["https://other b".into()], 0));
        assert_eq!(
            (s.count_deleted().unwrap(), s.list(&Filter { deleted: true, ..Default::default() }, 9).unwrap().len()),
            (2, 2)
        );
        // Taking back the second deletion leaves the first one.
        s.restore(S, "t", None, Some(2000)).unwrap();
        assert_eq!(all(&s), ["https://s c", "https://other b"]);
        s.purge("", "", None).unwrap();
        s.restore(S, "t", None, None).unwrap();
        assert_eq!((s.count_deleted().unwrap(), all(&s).len()), (0, 2));
    }

    #[test]
    fn gives_back_files() {
        let mut s = Store::in_memory().unwrap();
        for id in ["a", "b"] {
            let mut m = msg(id, 1, "message", None);
            m.attachment = serde_json::from_value(serde_json::json!({ "name": id, "url": id })).unwrap();
            s.apply(S, &m, true).unwrap();
        }
        s.delete(S, "t", Some("a"), 5000).unwrap();
        assert_eq!(s.purge(S, "t", None).unwrap(), [(S.into(), "a".into())]);
        assert_eq!(s.forget_topic(S, "t").unwrap(), [(S.into(), "b".into())]);
    }

    #[test]
    fn renames_a_topic() {
        let mut s = Store::in_memory().unwrap();
        s.apply(S, &msg("a", 1, "message", None), true).unwrap();
        s.mark_sent(S, "t", "a").unwrap();
        s.rename_topic(S, "t", "new").unwrap();
        let found = s.recent(S, "new", "", 9).unwrap();
        assert!(found[0].sent && found[0].message.topic == "new");
        assert_eq!((s.recent(S, "t", "", 9).unwrap().len(), s.cursor(S, "t").unwrap()), (0, None));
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
        s.prune(86_400 * 100, 86_400 * 90, 0).unwrap();
        assert_eq!(s.recent(S, "t", "", 9).unwrap().len(), 1);
        // Deleted ones go by the time of their deletion.
        s.delete(S, "t", None, 86_400_000 * 100).unwrap();
        s.prune(86_400 * 110, 0, 86_400 * 30).unwrap();
        assert_eq!(s.count_deleted().unwrap(), 1);
        s.prune(86_400 * 131, 0, 86_400 * 30).unwrap();
        assert_eq!(s.count_deleted().unwrap(), 0);
    }
}
