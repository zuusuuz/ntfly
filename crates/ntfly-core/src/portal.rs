//! Asks the desktop for something through its portal, which may show a dialog of its own.

use std::{
    collections::HashMap,
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use anyhow::{Context, Result};
use futures_util::StreamExt;
use zbus::{Connection, MatchRule, MessageStream, OwnedVariant, message::Type};

pub const NAME: &str = "org.freedesktop.portal.Desktop";
pub const PATH: &str = "/org/freedesktop/portal/desktop";

pub struct Request {
    /// Belongs into the call's options as `handle_token`.
    pub token: String,
    answers: MessageStream,
}

impl Request {
    /// Must come before the call, because the answer may come before the call returns.
    pub async fn new(bus: &Connection) -> Result<Self> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let own = bus.unique_name().context("not on the bus")?;
        let token = format!("ntfly{}_{}", process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let path = format!("{PATH}/request/{}/{token}", own.trim_start_matches(':').replace('.', "_"));
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface("org.freedesktop.portal.Request")
            .member("Response")
            .path(path)
            .build()?;
        Ok(Self { token, answers: MessageStream::for_match_rule(rule, bus, None).await? })
    }

    /// What the user decided, or None if they cancelled.
    pub async fn answer(mut self) -> Result<Option<HashMap<String, OwnedVariant>>> {
        let answer = self.answers.next().await.context("the desktop did not answer")??;
        let (code, results): (u32, _) = answer.body().deserialize()?;
        Ok((code == 0).then_some(results))
    }
}
