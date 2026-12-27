//! The JSON messages an ntfy server sends.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Open,
    Keepalive,
    Message,
    /// Remove the notification and its history entry.
    MessageDelete,
    /// Mark the notification as read and dismiss it.
    MessageClear,
    PollRequest,
    /// An event this version does not know. It is ignored.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Message {
    pub id: String,
    pub time: i64,
    pub event: Event,
    #[serde(default)]
    pub topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence_id: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment: Option<Attachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

impl Message {
    /// Identifies the notification this message belongs to. Later messages with
    /// the same sequence replace, clear or delete it.
    pub fn sequence(&self) -> &str {
        self.sequence_id.as_deref().unwrap_or(&self.id)
    }

    pub fn priority(&self) -> u8 {
        self.priority.unwrap_or(3).clamp(1, 5)
    }

    pub fn is_markdown(&self) -> bool {
        self.content_type.as_deref().is_some_and(|t| t.starts_with("text/markdown"))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Attachment {
    pub name: String,
    pub url: String,
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Action {
    #[serde(default)]
    pub id: String,
    /// `view`, `http`, `copy` or `broadcast`.
    pub action: String,
    #[serde(default)]
    pub label: String,
    /// Dismiss the notification once the action has worked.
    #[serde(default)]
    pub clear: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// Whether a link from a message may be opened. Messages can come from anyone
/// who knows a topic, so local files and program-launching schemes are refused.
pub fn is_safe_link(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    !rest.is_empty()
        && !url.chars().any(char::is_control)
        && ["http", "https", "mailto"].iter().any(|ok| scheme.eq_ignore_ascii_case(ok))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_full_message() {
        let m: Message = serde_json::from_str(
            r#"{"id":"a","time":1,"event":"message","topic":"t","sequence_id":"s","priority":9,
                "content_type":"text/markdown","future_field":{"x":1},
                "actions":[{"id":"1","action":"http","label":"Go","url":"https://e.com","headers":{"A":"b"}}]}"#,
        )
        .unwrap();
        assert_eq!((m.sequence(), m.priority()), ("s", 5));
        assert!(m.is_markdown());
        assert_eq!(m.actions[0].headers["A"], "b");
    }

    #[test]
    fn ignores_unknown_events() {
        let m: Message = serde_json::from_str(r#"{"id":"a","time":1,"event":"new_thing"}"#).unwrap();
        assert_eq!(m.event, Event::Unknown);
    }

    #[test]
    fn refuses_dangerous_links() {
        for ok in ["https://a.b", "HTTP://a.b", "mailto:a@b.c"] {
            assert!(is_safe_link(ok), "{ok}");
        }
        for bad in
            ["file:///etc/passwd", "javascript:alert(1)", "/bin/sh", "--help", "https:", "https://a\nb", "smb://x"]
        {
            assert!(!is_safe_link(bad), "{bad}");
        }
    }
}
