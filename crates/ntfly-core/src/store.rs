//! Message history, in one SQLite file.

use std::{cell::Cell, path::Path};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::message::{Event, Message};

/// The number in files that have been cleaned once.
const CLEAN: i64 = 1;

pub struct Store {
    db: Connection,
    /// Something was removed, and may still be in the file that SQLite keeps beside the history.
    erased: Cell<bool>,
}

#[derive(Debug)]
struct Damaged(String);

impl std::fmt::Display for Damaged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Damaged {}

/// A message from the history.
pub struct Stored {
    pub server: String,
    pub message: Message,
    pub unread: bool,
    /// It was sent from here.
    pub sent: bool,
    pub pinned: bool,
    /// When its popup comes back, in seconds since 1970.
    pub snoozed: Option<i64>,
    /// When it will be deleted by itself.
    pub expires: Option<i64>,
}

/// A message on its way from one history to another.
#[derive(Debug, Deserialize, Serialize)]
pub struct Kept {
    pub server: String,
    pub message: Message,
    /// It was sent from there.
    #[serde(default)]
    pub sent: bool,
    #[serde(default)]
    pub pinned: bool,
}

/// Something that is to happen to a message at a certain time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Its popup comes back.
    Remind,
    Delete,
}

impl Plan {
    fn name(self) -> &'static str {
        match self {
            Self::Remind => "remind",
            Self::Delete => "delete",
        }
    }
}

/// Where a message is: its server, its topic and its sequence.
pub type Place = (String, String, String);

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
    /// Only those that are pinned.
    pub pinned: bool,
    /// None of these topics, given as their server and name.
    pub without: &'a [(String, String)],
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

    /// Like [`Store::open`], but always comes up with something, because alerts must still come. Also returns what
    /// to tell the user if that is not the history from before.
    pub fn rescue(path: &Path, now: i64) -> Result<(Self, Option<String>)> {
        let opened = Self::open(path).and_then(|store| {
            // SQLite itself only notices damage once it comes across it.
            let state: String = store.db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
            if state == "ok" { Ok(store) } else { Err(Damaged(state).into()) }
        });
        let error = match opened {
            Ok(store) => return Ok((store, None)),
            Err(e) => e,
        };
        let is_damaged = error.is::<Damaged>()
            || error.downcast_ref::<rusqlite::Error>().and_then(|e| e.sqlite_error_code()).is_some_and(|code| {
                matches!(code, rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
            });
        let aside = format!("history.damaged-{now}.db");
        if is_damaged && std::fs::rename(path, path.with_file_name(&aside)).is_ok() {
            // What was not yet in the file itself belongs to the old one.
            for end in ["-wal", "-shm"] {
                let with = |path: &Path| {
                    let mut name = path.as_os_str().to_owned();
                    name.push(end);
                    name
                };
                let _ = std::fs::rename(with(path), with(&path.with_file_name(&aside)));
            }
            let told = format!(
                "The file with your messages was damaged, so Ntfly started a new one. It fetches what the servers still \
                 have. The old file is kept as {aside}."
            );
            return Ok((Self::open(path)?, Some(told)));
        }
        let told =
            format!("The file with your messages cannot be opened: {error:#}. New messages are lost when Ntfly ends.");
        Ok((Self::in_memory()?, Some(told)))
    }

    pub fn in_memory() -> Result<Self> {
        Self::setup(Connection::open_in_memory()?)
    }

    fn setup(db: Connection) -> Result<Self> {
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = -256;
             -- What is removed for good, such as a login code, must not stay readable in the file.
             PRAGMA secure_delete = ON;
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
             ) WITHOUT ROWID;
             -- What is to happen to messages, and when.
             CREATE TABLE IF NOT EXISTS plan (
                 server TEXT NOT NULL, topic TEXT NOT NULL, sequence TEXT NOT NULL,
                 what TEXT NOT NULL, time INTEGER NOT NULL,
                 PRIMARY KEY (server, topic, sequence, what)
             ) WITHOUT ROWID;
             -- When topics that should not be silent were last heard of, and when the user was last warned.
             CREATE TABLE IF NOT EXISTS heard (
                 server TEXT NOT NULL, topic TEXT NOT NULL, time INTEGER NOT NULL, warned INTEGER NOT NULL,
                 PRIMARY KEY (server, topic)
             ) WITHOUT ROWID;
             -- When there was last a connection to each server.
             CREATE TABLE IF NOT EXISTS contact (
                 server TEXT NOT NULL PRIMARY KEY, time INTEGER NOT NULL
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
        if db.prepare("SELECT pinned FROM message").is_err() {
            db.execute_batch("ALTER TABLE message ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0")?;
        }
        // Older versions left removed messages in the free parts of the file.
        if db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? < CLEAN {
            // It works without, for example on a full disk, and is tried again the next time.
            let _ = db.execute_batch(&format!("VACUUM; PRAGMA user_version = {CLEAN};"));
        }
        Ok(Self { db, erased: Cell::new(true) })
    }

    /// Frees the memory that is only there to make the next questions faster.
    pub fn rest(&self) -> Result<()> {
        if self.erased.replace(false) {
            // It answers with a row, which does not matter: if somebody still reads, the next time will do.
            self.db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        }
        self.db.flush_prepared_statement_cache();
        Ok(self.db.release_memory()?)
    }

    /// The time of day on the user's clock, in minutes since midnight.
    pub fn minute_of_day(&self, time: i64) -> Result<u16> {
        let query = "SELECT strftime('%H', ?1, 'unixepoch', 'localtime') * 60
            + strftime('%M', ?1, 'unixepoch', 'localtime')";
        Ok(self.db.query_row(query, [time], |r| r.get(0))?)
    }

    /// The day of the week on the user's clock, where 0 is Monday.
    pub fn weekday(&self, time: i64) -> Result<usize> {
        let query = "SELECT (strftime('%w', ?1, 'unixepoch', 'localtime') + 6) % 7";
        Ok(self.db.query_row(query, [time], |r| r.get::<_, u8>(0))?.into())
    }

    /// The next moment after `time` when the user's clock shows this, `days` days later. Days may have
    /// 23 or 25 hours.
    pub fn next_clock(&self, time: i64, minute: u16, days: u8) -> Result<i64> {
        let clock = format!("{:02}:{:02}", minute / 60, minute % 60);
        let mut query = self.db.prepare_cached(
            "SELECT CAST(strftime('%s', date(?1, 'unixepoch', 'localtime', ?3) || ' ' || ?2, 'utc') AS INTEGER)",
        )?;
        let mut on = |day: u8| query.query_row(params![time, clock, format!("+{day} day")], |r| r.get::<_, i64>(0));
        let over = on(0)? <= time;
        Ok(on(days + u8::from(over))?)
    }

    /// A moment in words, on the user's clock.
    pub fn moment(&self, time: i64) -> Result<String> {
        let query = "SELECT ifnull(CASE julianday('now', 'localtime', 'start of day') - julianday(?1, 'unixepoch', 'localtime', 'start of day')
                WHEN 0 THEN 'today' WHEN 1 THEN 'yesterday' ELSE date(?1, 'unixepoch', 'localtime') END
            || strftime(' %H:%M', ?1, 'unixepoch', 'localtime'), 'an unknown time')";
        Ok(self.db.query_row(query, [time], |r| r.get(0))?)
    }

    /// Plans what is to happen to a message, or nothing anymore without a time.
    pub fn plan(&self, server: &str, topic: &str, sequence: &str, what: Plan, time: Option<i64>) -> Result<()> {
        match time {
            Some(time) => self.db.execute(
                "INSERT OR REPLACE INTO plan VALUES (?, ?, ?, ?, ?)",
                params![server, topic, sequence, what.name(), time],
            )?,
            None => self.db.execute(
                "DELETE FROM plan WHERE server = ? AND topic = ? AND sequence = ? AND what = ?",
                params![server, topic, sequence, what.name()],
            )?,
        };
        Ok(())
    }

    /// Forgets all plans of one kind.
    pub fn drop_plans(&self, what: Plan) -> Result<()> {
        self.db.execute("DELETE FROM plan WHERE what = ?", [what.name()])?;
        Ok(())
    }

    pub fn next_plan(&self) -> Result<Option<i64>> {
        Ok(self.db.query_row("SELECT min(time) FROM plan", [], |r| r.get(0))?)
    }

    /// The plans whose time has come. They are done with after this. Deleted messages do not come
    /// back, but those that should vanish still do.
    pub fn take_plans(&mut self, now: i64) -> Result<Vec<(Place, Plan)>> {
        let tx = self.db.transaction()?;
        let due = {
            let mut query = tx.prepare(
                "SELECT p.server, p.topic, p.sequence, p.what FROM plan p JOIN message m USING (server, topic, sequence)
                 WHERE p.time <= ? AND (m.deleted IS NULL OR p.what = 'delete') ORDER BY p.time",
            )?;
            let rows = query.query_map([now], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get::<_, String>(3)?)))?;
            rows.map(|row| row.map(|(at, what)| (at, if what == "delete" { Plan::Delete } else { Plan::Remind })))
                .collect::<rusqlite::Result<_>>()?
        };
        tx.execute("DELETE FROM plan WHERE time <= ?", [now])?;
        tx.commit()?;
        Ok(due)
    }

    /// Keeps a message at the top of its topic, and safe from being removed for its age.
    pub fn pin(&self, server: &str, topic: &str, sequence: &str, on: bool) -> Result<()> {
        self.db.execute(
            "UPDATE message SET pinned = ?4 WHERE server = ?1 AND topic = ?2 AND sequence = ?3",
            params![server, topic, sequence, on],
        )?;
        Ok(())
    }

    pub fn is_pinned(&self, server: &str, topic: &str, sequence: &str) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM message WHERE server = ? AND topic = ? AND sequence = ? AND pinned)",
            params![server, topic, sequence],
            |r| r.get(0),
        )?)
    }

    /// When the last message came that was not sent from here.
    pub fn last_heard(&self, server: &str, topic: &str) -> Result<Option<i64>> {
        Ok(self.db.query_row(
            "SELECT max(time) FROM message m WHERE server = ?1 AND topic = ?2 AND NOT EXISTS (
                 SELECT 1 FROM sent s WHERE s.server = m.server AND s.topic = m.topic AND s.sequence = m.sequence)",
            params![server, topic],
            |r| r.get(0),
        )?)
    }

    /// Remembers when a topic was heard of, and that the user knows it was silent before.
    pub fn set_heard(&self, server: &str, topic: &str, time: i64) -> Result<()> {
        self.db.execute(
            "INSERT INTO heard VALUES (?, ?, ?, 0) ON CONFLICT DO UPDATE SET time = excluded.time, warned = 0",
            params![server, topic, time],
        )?;
        Ok(())
    }

    pub fn set_warned(&self, server: &str, topic: &str, time: i64) -> Result<()> {
        self.db.execute("UPDATE heard SET warned = ? WHERE server = ? AND topic = ?", params![time, server, topic])?;
        Ok(())
    }

    /// When a topic was last heard of, and when the user was warned after that, or 0.
    pub fn heard(&self, server: &str, topic: &str) -> Result<Option<(i64, i64)>> {
        Ok(self
            .db
            .prepare_cached("SELECT time, warned FROM heard WHERE server = ? AND topic = ?")?
            .query_row(params![server, topic], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?)
    }

    pub fn set_contact(&self, server: &str, time: i64) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO contact VALUES (?, ?)", params![server, time])?;
        Ok(())
    }

    pub fn forget_contact(&self, server: &str) -> Result<()> {
        self.db.execute("DELETE FROM contact WHERE server = ?", [server])?;
        Ok(())
    }

    /// When there was last a connection to a server.
    pub fn contact(&self, server: &str) -> Result<Option<i64>> {
        Ok(self.db.query_row("SELECT time FROM contact WHERE server = ?", [server], |r| r.get(0)).optional()?)
    }

    /// Server time to continue from, or None if this topic was never fetched.
    pub fn cursor(&self, server: &str, topic: &str) -> Result<Option<i64>> {
        Ok(self
            .db
            .prepare_cached("SELECT time FROM cursor WHERE server = ? AND topic = ?")?
            .query_row(params![server, topic], |r| r.get(0))
            .optional()?
            .map(|time: i64| time.min(now())))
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
        if m.event == Event::MessageDelete {
            self.erased.set(true);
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
                    "INSERT OR REPLACE INTO message (server, topic, sequence, time, unread, json, arrival, pinned)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, (SELECT coalesce(max(arrival), 0) + 1 FROM message),
                         coalesce((SELECT pinned FROM message WHERE server = ?1 AND topic = ?2 AND sequence = ?3), 0))",
                    params![server, m.topic, m.sequence(), m.time, unread, serde_json::to_string(m)?],
                )?;
                if existed { Change::Updated } else { Change::New }
            }
        };
        tx.execute(
            "INSERT INTO cursor VALUES (?, ?, ?)
             ON CONFLICT DO UPDATE SET time = max(time, excluded.time)",
            // With a wrong clock, a server could otherwise make us skip what comes until that time.
            params![server, m.topic, m.time.min(now())],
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
             ), server, pinned,
             (SELECT p.time FROM plan p WHERE p.server = m.server AND p.topic = m.topic AND p.sequence = m.sequence
                 AND p.what = 'remind'),
             (SELECT p.time FROM plan p WHERE p.server = m.server AND p.topic = m.topic AND p.sequence = m.sequence
                 AND p.what = 'delete') FROM (
                 SELECT *, strftime('%H', time, 'unixepoch', 'localtime') * 60
                     + strftime('%M', time, 'unixepoch', 'localtime') AS minute FROM message
             ) m
             WHERE {place} AND deleted IS {state} AND (?3 = '' OR
                 instr(lower(coalesce(json ->> 'title', '') || char(10) || coalesce(json ->> 'message', '')), lower(?3)))
             AND (?4 IS NULL OR time >= ?4) AND (?5 IS NULL OR time < ?5)
             AND (?6 IS NULL OR CASE WHEN ?6 <= ?7 THEN minute BETWEEN ?6 AND ?7 ELSE minute >= ?6 OR minute <= ?7 END)
             AND (pinned OR NOT ?9)
             AND NOT EXISTS (SELECT 1 FROM json_each(?10) w WHERE w.value ->> 0 = m.server AND w.value ->> 1 = m.topic)
             ORDER BY time DESC, arrival DESC LIMIT ?8",
        ))?;
        let rows = query.query_map(
            params![
                filter.server,
                filter.topic,
                filter.search,
                filter.from,
                filter.to,
                start,
                end,
                limit,
                filter.pinned,
                serde_json::to_string(filter.without)?
            ],
            |r| {
                let json: String = r.get(0)?;
                let message =
                    serde_json::from_str(&json).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
                let (unread, sent, server) = (r.get(1)?, r.get(2)?, r.get(3)?);
                Ok(Stored { server, message, unread, sent, pinned: r.get(4)?, snoozed: r.get(5)?, expires: r.get(6)? })
            },
        )?;
        rows.map(|row| Ok(row?)).collect()
    }

    /// Goes through the messages, oldest first, except those of some topics, deleted ones, and those that will be
    /// deleted by themselves soon.
    pub fn each_kept(&self, without: &[(String, String)], mut each: impl FnMut(Kept) -> Result<()>) -> Result<()> {
        let mut query = self.db.prepare(
            "SELECT server, json, pinned, EXISTS (
                 SELECT 1 FROM sent s WHERE s.server = m.server AND s.topic = m.topic AND s.sequence = m.sequence)
             FROM message m WHERE deleted IS NULL
             AND (pinned OR NOT EXISTS (SELECT 1 FROM plan p WHERE p.server = m.server AND p.topic = m.topic
                 AND p.sequence = m.sequence AND p.what = 'delete'))
             AND NOT EXISTS (SELECT 1 FROM json_each(?) w WHERE w.value ->> 0 = m.server AND w.value ->> 1 = m.topic)
             ORDER BY time, arrival",
        )?;
        let mut rows = query.query([serde_json::to_string(without)?])?;
        while let Some(row) = rows.next()? {
            let message = serde_json::from_str(row.get_ref(1)?.as_str()?)?;
            each(Kept { server: row.get(0)?, message, pinned: row.get(2)?, sent: row.get(3)? })?;
        }
        Ok(())
    }

    /// Whether a message is here, perhaps among the deleted ones.
    pub fn has(&self, server: &str, topic: &str, sequence: &str) -> Result<bool> {
        Ok(self
            .db
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM message WHERE server = ? AND topic = ? AND sequence = ?)")?
            .query_row(params![server, topic, sequence], |r| r.get(0))?)
    }

    /// Adds messages from another history, as read ones. Those that are here stay as they are. The server may still
    /// send the same ones, and then they count as if they were new to us: only so the last state of each wins.
    pub fn add(&mut self, all: &[Kept]) -> Result<()> {
        let tx = self.db.transaction()?;
        let mut arrival: i64 = tx.query_row("SELECT coalesce(max(arrival), 0) FROM message", [], |r| r.get(0))?;
        for Kept { server, message: m, sent, pinned } in all {
            arrival += 1;
            let new = tx
                .prepare_cached(
                    "INSERT INTO message (server, topic, sequence, time, unread, json, arrival, pinned)
                     VALUES (?, ?, ?, ?, 0, ?, ?, ?) ON CONFLICT DO NOTHING",
                )?
                .execute(params![server, m.topic, m.sequence(), m.time, serde_json::to_string(m)?, arrival, pinned])?;
            if new > 0 && *sent {
                tx.prepare_cached("INSERT INTO sent VALUES (?, ?, ?) ON CONFLICT DO NOTHING")?.execute(params![
                    server,
                    m.topic,
                    m.sequence()
                ])?;
            }
        }
        Ok(tx.commit()?)
    }

    /// Puts a message, or all of a topic's messages that are not pinned, away with the deleted ones. They stay away
    /// when the server sends them again. `now` is in milliseconds and names this deletion.
    pub fn delete(&self, server: &str, topic: &str, sequence: Option<&str>, now: i64) -> Result<()> {
        self.db.execute(
            "UPDATE message SET deleted = ?4, unread = 0
             WHERE server = ?1 AND topic = ?2 AND (sequence = ?3 OR ?3 IS NULL AND NOT pinned) AND deleted IS NULL",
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

    /// Removes deleted messages for good, except those of some topics. Returns the server and the address of
    /// the files they came with.
    pub fn purge(
        &self,
        server: &str,
        topic: &str,
        sequence: Option<&str>,
        without: &[(String, String)],
    ) -> Result<Vec<(String, String)>> {
        self.remove(
            "deleted IS NOT NULL AND (?2 = '' OR server = ?1 AND topic = ?2) AND (?3 IS NULL OR sequence = ?3)
             AND NOT EXISTS (SELECT 1 FROM json_each(?4) w
                 WHERE w.value ->> 0 = message.server AND w.value ->> 1 = message.topic)",
            params![server, topic, sequence, serde_json::to_string(without)?],
        )
    }

    /// Removes all messages of a topic for good, also pinned and deleted ones. Those that the server still has
    /// do not come again.
    pub fn clear_topic(&self, server: &str, topic: &str) -> Result<Vec<(String, String)>> {
        self.db.execute("DELETE FROM plan WHERE server = ? AND topic = ?", params![server, topic])?;
        self.remove("server = ?1 AND topic = ?2", params![server, topic])
    }

    /// Removes messages, and returns the server and the address of the files they came with.
    fn remove(&self, which: &str, params: impl rusqlite::Params) -> Result<Vec<(String, String)>> {
        self.erased.set(true);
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

    /// How many deleted messages there are, except those of some topics.
    pub fn count_deleted(&self, without: &[(String, String)]) -> Result<u32> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT count(*) FROM message m WHERE deleted IS NOT NULL AND NOT EXISTS (
                     SELECT 1 FROM json_each(?) w WHERE w.value ->> 0 = m.server AND w.value ->> 1 = m.topic)",
            )?
            .query_row([serde_json::to_string(without)?], |r| r.get(0))?)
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
        for table in ["cursor", "sent", "plan", "heard"] {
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
        for table in ["sent", "plan", "heard"] {
            tx.execute(
                &format!("UPDATE OR REPLACE {table} SET topic = ?3 WHERE server = ?1 AND topic = ?2"),
                params![server, from, to],
            )?;
        }
        tx.execute("DELETE FROM cursor WHERE server = ?1 AND topic IN (?2, ?3)", params![server, from, to])?;
        Ok(tx.commit()?)
    }

    /// Removes messages older than `keep` seconds, messages that were deleted longer than
    /// `keep_deleted` seconds ago, and ids too old for a server to replay. 0 removes none.
    /// Returns the server and the address of the files that came with them.
    pub fn prune(&self, now: i64, keep: i64, keep_deleted: i64) -> Result<Vec<(String, String)>> {
        let files = self.remove(
            "?2 > 0 AND time < ?1 - ?2 AND NOT (pinned AND deleted IS NULL) OR ?3 > 0 AND deleted < (?1 - ?3) * 1000",
            params![now, keep, keep_deleted],
        )?;
        self.db.execute(
            "DELETE FROM seen WHERE time < ?1 AND time < (SELECT min(time) FROM cursor WHERE cursor.server = seen.server)",
            [now - 30 * 24 * 60 * 60],
        )?;
        Ok(files)
    }
}

/// In seconds since 1970.
fn now() -> i64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    #[test]
    fn distrusts_odd_times() {
        let mut s = Store::in_memory().unwrap();
        s.apply(S, &msg("a", 250_000_000_000, "message", None), true).unwrap();
        assert!(s.cursor(S, "t").unwrap().unwrap() <= now());
        assert_eq!(s.moment(i64::MAX).unwrap(), "an unknown time");
    }

    use super::*;

    #[test]
    fn always_opens() {
        let dir = std::env::temp_dir().join(format!("ntfly-store-{}", std::process::id()));
        let path = dir.join("history.db");
        std::fs::create_dir_all(&dir).unwrap();
        let (mut store, told) = Store::rescue(&path, 1).unwrap();
        assert!(told.is_none());
        for i in 0..200 {
            store.apply(S, &msg(&format!("m{i}"), i, "message", None), true).unwrap();
        }
        store.set_contact(S, 5).unwrap();
        drop(store);
        let (store, told) = Store::rescue(&path, 2).unwrap();
        assert!(told.is_none() && store.unread(S, "t").unwrap() == 200 && store.contact(S).unwrap() == Some(5));
        drop(store);
        // Damage in the middle, where opening alone does not notice it.
        let mut bytes = std::fs::read(&path).unwrap();
        let length = bytes.len();
        bytes[8192..length].fill(0x5a);
        std::fs::write(&path, bytes).unwrap();
        let (store, told) = Store::rescue(&path, 3).unwrap();
        assert!(told.unwrap().contains("history.damaged-3.db") && store.unread(S, "t").unwrap() == 0);
        assert!(dir.join("history.damaged-3.db").exists());
        drop(store);
        std::fs::write(&path, "nonsense".repeat(1000)).unwrap();
        assert!(Store::rescue(&path, 4).unwrap().1.is_some());
        // Something else is wrong, such as a full disk.
        let (store, told) = Store::rescue(&dir.join("missing/history.db"), 5).unwrap();
        assert!(told.unwrap().contains("cannot be opened") && store.unread(S, "t").unwrap() == 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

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
    fn keeps_pinned_messages() {
        let mut s = Store::in_memory().unwrap();
        for (id, time) in [("a", 1), ("b", 2)] {
            s.apply(S, &msg(id, time, "message", None), true).unwrap();
        }
        s.pin(S, "t", "a", true).unwrap();
        // An update leaves the pin in its place.
        s.apply(S, &msg("a2", 3, "message", Some("a")), true).unwrap();
        s.delete(S, "t", None, 5).unwrap();
        s.prune(1000, 10, 10).unwrap();
        let pinned = s.list(&Filter { server: S, topic: "t", pinned: true, ..Default::default() }, 9).unwrap();
        assert!(pinned.len() == 1 && pinned[0].pinned && pinned[0].message.message == "a2");
        assert_eq!(s.recent(S, "t", "", 9).unwrap().len(), 1);
        s.delete(S, "t", Some("a"), 6).unwrap();
        assert!(s.recent(S, "t", "", 9).unwrap().is_empty());
    }

    #[test]
    fn moves_to_another_history() {
        let mut from = Store::in_memory().unwrap();
        for (id, time) in [("old", 1), ("b", 2), ("gone", 3), ("code", 4), ("pinned code", 5), ("last", 6)] {
            from.apply(S, &msg(id, time, "message", None), true).unwrap();
        }
        let mut other = msg("secret", 7, "message", None);
        other.topic = "locked".into();
        from.apply(S, &other, true).unwrap();
        from.apply(S, &msg("b2", 8, "message", Some("b")), true).unwrap();
        from.delete(S, "t", Some("gone"), 1).unwrap();
        for id in ["code", "pinned code"] {
            from.plan(S, "t", id, Plan::Delete, Some(99)).unwrap();
        }
        from.pin(S, "t", "pinned code", true).unwrap();
        from.mark_sent(S, "t", "last").unwrap();
        let mut kept = Vec::new();
        from.each_kept(&[(S.into(), "locked".into())], |m| {
            kept.push(m);
            Ok(())
        })
        .unwrap();
        let ids: Vec<_> = kept.iter().map(|m| m.message.id.as_str()).collect();
        assert_eq!(ids, ["old", "pinned code", "last", "b2"]);

        let mut to = Store::in_memory().unwrap();
        to.apply(S, &msg("last", 6, "message", None), true).unwrap();
        to.apply(S, &msg("old", 1, "message", None), true).unwrap();
        to.delete(S, "t", Some("old"), 1).unwrap();
        for _ in 0..2 {
            to.add(&kept).unwrap();
            let all = to.recent(S, "t", "", 9).unwrap();
            let all: Vec<_> = all.iter().map(|m| (m.message.id.as_str(), m.unread, m.sent, m.pinned)).collect();
            // What is here stays as it is, and what was deleted stays away.
            let expected =
                [("b2", false, false, false), ("last", true, false, false), ("pinned code", false, false, true)];
            assert_eq!(all, expected);
        }
        assert!(to.has(S, "t", "old").unwrap() && !to.has(S, "t", "code").unwrap());
        // The server still has both states of a message, and sends them again.
        to.apply(S, &msg("b", 2, "message", None), false).unwrap();
        to.apply(S, &msg("b2", 8, "message", Some("b")), false).unwrap();
        assert_eq!(to.recent(S, "t", "", 9).unwrap()[0].message.id, "b2");
    }

    #[test]
    fn plans_ahead() {
        let mut s = Store::in_memory().unwrap();
        for id in ["a", "b", "c"] {
            s.apply(S, &msg(id, 1, "message", None), true).unwrap();
        }
        s.plan(S, "t", "a", Plan::Remind, Some(20)).unwrap();
        s.plan(S, "t", "a", Plan::Delete, Some(40)).unwrap();
        s.plan(S, "t", "b", Plan::Remind, Some(10)).unwrap();
        s.plan(S, "t", "c", Plan::Remind, Some(10)).unwrap();
        s.plan(S, "t", "c", Plan::Remind, None).unwrap();
        s.delete(S, "t", Some("b"), 1).unwrap();
        assert_eq!(s.next_plan().unwrap(), Some(10));
        assert!(s.take_plans(15).unwrap().is_empty());
        let a = s.list(&Filter { server: S, topic: "t", ..Default::default() }, 9).unwrap().pop().unwrap();
        assert_eq!((a.snoozed, a.expires), (Some(20), Some(40)));
        assert_eq!(s.take_plans(30).unwrap(), [((S.into(), "t".into(), "a".into()), Plan::Remind)]);
        s.drop_plans(Plan::Delete).unwrap();
        assert_eq!(s.next_plan().unwrap(), None);
    }

    #[test]
    fn knows_the_clock() {
        let s = Store::in_memory().unwrap();
        let now = 1_798_538_400;
        let next = s.next_clock(now, 7 * 60 + 30, 0).unwrap();
        assert!(next > now && next <= now + 90_000 && s.minute_of_day(next).unwrap() == 450);
        assert_eq!(s.next_clock(next, 450, 0).unwrap(), s.next_clock(now, 450, 1).unwrap());
        assert!(s.moment(now).unwrap().contains(':'));
        // The first noon of 1970 was on a Thursday, nearly everywhere.
        assert_eq!(s.weekday(s.next_clock(0, 720, 0).unwrap()).unwrap(), 3);
        assert_eq!(s.weekday(s.next_clock(0, 720, 4).unwrap()).unwrap(), 0);
    }

    #[test]
    fn remembers_who_was_heard() {
        let mut s = Store::in_memory().unwrap();
        assert_eq!((s.last_heard(S, "t").unwrap(), s.heard(S, "t").unwrap()), (None, None));
        s.apply(S, &msg("a", 5, "message", None), true).unwrap();
        s.apply(S, &msg("mine", 9, "message", None), true).unwrap();
        s.mark_sent(S, "t", "mine").unwrap();
        assert_eq!(s.last_heard(S, "t").unwrap(), Some(5));
        s.set_heard(S, "t", 5).unwrap();
        s.set_warned(S, "t", 50).unwrap();
        assert_eq!(s.heard(S, "t").unwrap(), Some((5, 50)));
        s.set_heard(S, "t", 60).unwrap();
        assert_eq!(s.heard(S, "t").unwrap(), Some((60, 0)));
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
            (s.count_deleted(&[]).unwrap(), s.list(&Filter { deleted: true, ..Default::default() }, 9).unwrap().len()),
            (2, 2)
        );
        // Taking back the second deletion leaves the first one.
        s.restore(S, "t", None, Some(2000)).unwrap();
        assert_eq!(all(&s), ["https://s c", "https://other b"]);
        s.purge("", "", None, &[]).unwrap();
        s.restore(S, "t", None, None).unwrap();
        assert_eq!((s.count_deleted(&[]).unwrap(), all(&s).len()), (0, 2));
    }

    #[test]
    fn leaves_topics_out() {
        let mut s = Store::in_memory().unwrap();
        for (server, topic, id) in [(S, "t", "a"), (S, "other", "b"), ("https://b", "t", "c")] {
            s.apply(server, &Message { topic: topic.into(), ..msg(id, 1, "message", None) }, true).unwrap();
        }
        let without = [(S.to_owned(), "t".to_owned())];
        let list = |s: &Store, deleted| {
            let filter = Filter { without: &without, deleted, ..Default::default() };
            s.list(&filter, 9).unwrap().into_iter().map(|m| m.message.id).collect::<Vec<_>>()
        };
        assert_eq!(list(&s, false), ["c", "b"]);
        s.delete(S, "t", None, 1).unwrap();
        s.delete(S, "other", None, 1).unwrap();
        assert_eq!((list(&s, true), s.count_deleted(&without).unwrap()), (vec!["b".to_owned()], 1));
        s.purge("", "", None, &without).unwrap();
        assert_eq!(s.count_deleted(&[]).unwrap(), 1);
        // Cleared for good, and it does not come again.
        s.clear_topic(S, "t").unwrap();
        assert_eq!(s.count_deleted(&[]).unwrap(), 0);
        assert_eq!(s.apply(S, &msg("a", 1, "message", None), true).unwrap(), Change::Nothing);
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
        assert_eq!(s.purge(S, "t", None, &[]).unwrap(), [(S.into(), "a".into())]);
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
        assert_eq!(s.count_deleted(&[]).unwrap(), 1);
        s.prune(86_400 * 131, 0, 86_400 * 30).unwrap();
        assert_eq!(s.count_deleted(&[]).unwrap(), 0);
    }
}
