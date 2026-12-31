//! The PIN that keeps other people at the same computer out of locked topics.
//!
//! The PIN itself never gets here. The window turns it into a proof with a slow hash, and only that is
//! sent and kept. This stops curious people, not programs of the same user: they can read the history file.

use std::{
    cell::{Cell, RefCell},
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// How long topics stay open after the window last said that it is still in use. If it crashes, or the
/// computer sleeps, they are locked again by themselves.
pub const LEASE: Duration = Duration::from_secs(60);
/// So many wrong PINs in a row cost nothing. After that, each makes the user wait, longer every time.
const FREE: u32 = 4;
const FIRST_WAIT: i64 = 30;
const LONGEST_WAIT: i64 = 15 * 60;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
struct Pin {
    salt: String,
    proof: String,
    /// Wrong attempts since the last right one. They are kept, so that a restart gives no new ones.
    #[serde(default)]
    wrong: u32,
    /// No attempt counts before this time, in seconds since 1970.
    #[serde(default)]
    wait_until: i64,
}

pub struct Lock {
    path: PathBuf,
    pin: RefCell<Option<Pin>>,
    open_until: Cell<Option<Instant>>,
}

impl Lock {
    pub fn load(path: &Path) -> Result<Self> {
        let pin = match fs::read(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            text => Some(
                serde_json::from_slice(&text.with_context(|| format!("cannot read {}", path.display()))?)
                    .with_context(|| format!("{} is damaged", path.display()))?,
            ),
        };
        Ok(Self { path: path.to_owned(), pin: RefCell::new(pin), open_until: Cell::new(None) })
    }

    pub fn has_pin(&self) -> bool {
        self.pin.borrow().is_some()
    }

    /// What the window has to mix into the PIN, or nothing if there is none.
    pub fn salt(&self) -> String {
        self.pin.borrow().as_ref().map(|pin| pin.salt.clone()).unwrap_or_default()
    }

    /// How much longer locked topics can be read, if they can.
    pub fn left(&self) -> Option<Duration> {
        self.open_until.get()?.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())
    }

    pub fn is_open(&self) -> bool {
        self.left().is_some()
    }

    pub fn open(&self, proof: &str, now: i64) -> Result<()> {
        self.check(proof, now)?;
        self.open_until.set(Some(Instant::now() + LEASE));
        Ok(())
    }

    /// Keeps topics open that are, but opens none.
    pub fn stay(&self) {
        if self.is_open() {
            self.open_until.set(Some(Instant::now() + LEASE));
        }
    }

    pub fn close(&self) {
        self.open_until.set(None);
    }

    /// Refuses a wrong PIN, and any PIN for a while after too many wrong ones.
    pub fn check(&self, proof: &str, now: i64) -> Result<()> {
        let Some(mut pin) = self.pin.borrow().clone() else { bail!("no PIN is set") };
        // The clock may have been changed.
        let wait = (pin.wait_until - now).min(LONGEST_WAIT);
        if wait > 0 {
            bail!("Too many wrong PINs. Try again in {}.", span(wait));
        }
        let right = pin.proof == proof;
        if right && pin.wrong == 0 {
            return Ok(());
        }
        pin.wrong = if right { 0 } else { pin.wrong.saturating_add(1) };
        let wait = match pin.wrong.checked_sub(FREE + 1) {
            Some(more) => (FIRST_WAIT << more.min(10)).min(LONGEST_WAIT),
            None => 0,
        };
        pin.wait_until = if wait > 0 { now + wait } else { 0 };
        self.save(pin)?;
        match (right, wait) {
            (true, _) => Ok(()),
            (_, 0) => bail!("That PIN is wrong."),
            _ => bail!("That PIN is wrong. Try again in {}.", span(wait)),
        }
    }

    /// Sets the first PIN, or another one if `old` proves the one so far. Locked topics are open after this.
    pub fn set(&self, salt: String, proof: String, old: Option<&str>, now: i64) -> Result<()> {
        if salt.len() < 16 || proof.len() < 32 {
            bail!("this is not a PIN");
        }
        if self.has_pin() {
            self.check(old.unwrap_or_default(), now)?;
        }
        self.save(Pin { salt, proof, wrong: 0, wait_until: 0 })?;
        self.open_until.set(Some(Instant::now() + LEASE));
        Ok(())
    }

    pub fn forget(&self) -> Result<()> {
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e).context("cannot remove the PIN"),
            _ => {}
        }
        self.pin.replace(None);
        self.close();
        Ok(())
    }

    fn save(&self, pin: Pin) -> Result<()> {
        let new = self.path.with_extension("new");
        // One that is there already would keep its own permissions.
        let _ = fs::remove_file(&new);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options
            .open(&new)
            .and_then(|mut file| file.write_all(&serde_json::to_vec(&pin)?))
            .and_then(|()| fs::rename(&new, &self.path))
            .with_context(|| format!("cannot write {}", self.path.display()))?;
        self.pin.replace(Some(pin));
        Ok(())
    }
}

fn span(seconds: i64) -> String {
    let (count, unit) = if seconds < 60 { (seconds, "second") } else { ((seconds + 59) / 60, "minute") };
    format!("{count} {unit}{}", if count == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guards_the_pin() {
        let path = std::env::temp_dir().join(format!("ntfly-lock-{}.json", std::process::id()));
        let _ = fs::remove_file(&path);
        let lock = Lock::load(&path).unwrap();
        let (salt, right, other) = ("s".repeat(16), "a".repeat(32), "b".repeat(32));
        assert!(!lock.has_pin() && lock.open(&right, 0).is_err());
        lock.set(salt.clone(), right.clone(), None, 0).unwrap();
        assert!(lock.is_open() && lock.salt() == salt);
        lock.close();
        lock.stay();
        assert!(!lock.is_open(), "staying open must not open anything");
        // Another PIN needs the one so far.
        assert!(lock.set(salt.clone(), other.clone(), None, 0).is_err());
        lock.open(&right, 0).unwrap();
        lock.close();

        for _ in 0..FREE {
            assert_eq!(lock.open(&other, 100).unwrap_err().to_string(), "That PIN is wrong.");
        }
        assert!(lock.open(&other, 100).unwrap_err().to_string().contains("30 seconds"));
        // Even the right one has to wait, also after a restart.
        assert!(lock.open(&right, 129).is_err());
        let lock = Lock::load(&path).unwrap();
        assert!(lock.open(&right, 129).is_err() && !lock.is_open());
        assert!(lock.open(&other, 130).unwrap_err().to_string().contains("1 minute"));
        lock.open(&right, 190).unwrap();
        assert!(lock.is_open());
        assert_eq!(lock.open(&other, 190).unwrap_err().to_string(), "That PIN is wrong.");

        lock.set(salt, other.clone(), Some(&right), 200).unwrap();
        assert!(lock.check(&right, 200).is_err() && lock.check(&other, 200).is_ok());
        lock.forget().unwrap();
        assert!(!lock.has_pin() && !lock.is_open() && !path.exists());
    }
}
