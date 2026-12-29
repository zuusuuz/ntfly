//! Lets KRunner, the search of KDE's desktop, find messages.

use std::{collections::HashMap, sync::Mutex};

use ntfly_core::api::{APP_ID, Found, Request};
use tokio::sync::{mpsc::UnboundedSender, oneshot};
use zbus::{Variant, interface};

use crate::bus::Answer;

pub const PATH: &str = "/io/github/zuusuuz/Ntfly/Runner";
const MOST: u32 = 6;

pub struct Runner {
    asks: UnboundedSender<(Request, Answer)>,
    /// Lets the window come to the front. KRunner sends it just before a result is opened.
    token: Mutex<String>,
}

impl Runner {
    pub fn new(asks: UnboundedSender<(Request, Answer)>) -> Self {
        Self { asks, token: Mutex::default() }
    }

    async fn ask(&self, request: Request) -> Option<String> {
        let (answer, result) = oneshot::channel();
        self.asks.send((request, answer)).ok()?;
        result.await.ok()?.ok()
    }
}

/// An id, a text, an icon, what kind of match it is, how good it is from 0 to 1, and more to show.
type Match = (String, String, &'static str, i32, f64, HashMap<&'static str, Variant<'static>>);

#[interface(name = "org.kde.krunner1")]
impl Runner {
    #[zbus(name = "Match")]
    async fn find(&self, query: String) -> Vec<Match> {
        // "ntfy backup" finds the same as "backup", but nothing else gets in between.
        let named = query.trim().split_once(' ').filter(|(name, _)| ["ntfy", "ntfly"].contains(&&*name.to_lowercase()));
        let (words, asked) = named.map_or((query.trim(), false), |(_, words)| (words.trim(), true));
        if words.chars().count() < 3 {
            return Vec::new();
        }
        let found = self.ask(Request::Find { search: words.to_owned(), limit: MOST }).await.unwrap_or_default();
        let found: Vec<Found> = serde_json::from_str(&found).unwrap_or_default();
        // Programs and settings with the same name come first, unless the user named us.
        let (kind, best) = if asked { (100, 1.0) } else { (30, 0.5) };
        let matches = found.into_iter().enumerate().filter_map(|(i, found)| {
            let id = serde_json::to_string(&(&found.server, &found.topic, words)).ok()?;
            let more =
                HashMap::from([("subtext", Variant::from(found.about)), ("category", Variant::from("Notifications"))]);
            // Each needs an id of its own.
            Some((format!("{i} {id}"), found.title, APP_ID, kind, best - i as f64 * 0.01, more))
        });
        matches.collect()
    }

    #[zbus(name = "Actions")]
    fn actions(&self) -> Vec<(String, String, String)> {
        Vec::new()
    }

    #[zbus(name = "SetActivationToken")]
    fn set_activation_token(&self, token: String) {
        *self.token.lock().unwrap() = token;
    }

    #[zbus(name = "Run")]
    async fn run(&self, id: String, _action: String) {
        let place = id.split_once(' ').and_then(|(_, place)| serde_json::from_str(place).ok());
        let Some((server, topic, search)) = place else { return };
        let token = std::mem::take(&mut *self.token.lock().unwrap());
        self.ask(Request::Show { server, topic, search, token }).await;
    }
}
