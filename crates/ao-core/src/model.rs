//! Core identifiers, enums and read-side views.
//!
//! Wire names are snake_case. Claim tokens never appear in a view.

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Error;
use crate::sessions::Turn;

/// A page id: 1 to 64 characters from `[a-z0-9-]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PageId(pub String);

impl PageId {
    pub const MAX_LEN: usize = 64;

    /// Checks the id format, refusing with `InvalidData{path:"id"}`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let ok = !s.is_empty()
            && s.len() <= Self::MAX_LEN
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if ok {
            Ok(Self(s.to_owned()))
        } else {
            Err(Error::InvalidData { path: "id".into() })
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An answer id; its ULID text form is what the database stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AnswerId(pub ulid::Ulid);

impl fmt::Display for AnswerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// An agent reply's id; its ULID text form is what the database stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReplyId(pub ulid::Ulid);

impl fmt::Display for ReplyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// An agent host's session id: 1 to 128 characters from `[A-Za-z0-9_-]`,
/// not starting with `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SessionId(pub String);

impl SessionId {
    pub const MAX_LEN: usize = 128;

    /// Checks the id format, refusing with `InvalidData{path:"session"}`.
    /// The id later becomes one argument of the program that reopens the
    /// session, and a file name, so anything that could read as an option,
    /// break a line or leave a folder is refused.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let ok = !s.is_empty()
            && s.len() <= Self::MAX_LEN
            && !s.starts_with('-')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if ok {
            Ok(Self(s.to_owned()))
        } else {
            Err(Error::InvalidData {
                path: "session".into(),
            })
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The id of an agent host: 1 to 32 characters from `[a-z0-9-]`, the first
/// a letter. Every value has that form, since the field is private and
/// reading one, from JSON or from the database, checks it. Core knows the
/// form and no names; a host this build doesn't know is as good as any
/// other (serve-several-agent-hosts D5, D10).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct HostId(String);

impl HostId {
    pub const MAX_LEN: usize = 32;

    /// Checks the id format, refusing with `InvalidData{path:"host"}`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let ok = s.len() <= Self::MAX_LEN
            && s.starts_with(|c: char| c.is_ascii_lowercase())
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if ok {
            Ok(Self(s.to_owned()))
        } else {
            Err(Error::InvalidData {
                path: "host".into(),
            })
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HostId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for HostId {
    type Error = Error;

    fn try_from(s: String) -> Result<Self, Error> {
        Self::parse(&s)
    }
}

impl From<HostId> for String {
    fn from(id: HostId) -> Self {
        id.0
    }
}

impl FromSql for HostId {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Self::parse(value.as_str()?)
            .map_err(|_| FromSqlError::Other("stored value is unreadable".into()))
    }
}

/// A claim's fencing token: 128 random bits as lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ClaimToken(pub String);

/// Defines a string-backed enum with `as_str`, `ALL`, `Display` and `FromStr`.
/// `FromStr` refuses unknown text with `InvalidData{path}`.
macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident, $path:literal { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $text),+
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl FromStr for $name {
            type Err = Error;

            fn from_str(s: &str) -> Result<Self, Error> {
                match s {
                    $($text => Ok($name::$variant),)+
                    _ => Err(Error::InvalidData { path: $path.into() }),
                }
            }
        }
    };
}

pub(crate) use string_enum;

string_enum!(
    /// The eight page types.
    PageType, "type" {
        Options => "options",
        Decisions => "decisions",
        Plan => "plan",
        Draft => "draft",
        Checks => "checks",
        Work => "work",
        Report => "report",
        Blocks => "blocks",
    }
);

string_enum!(
    /// What an answer is: an answer to the page, a typed message, or a comment
    /// on words or an item of the page.
    AnswerKind, "kind" {
        Answer => "answer",
        Message => "message",
        Comment => "comment",
    }
);

string_enum!(
    /// Where an answer is in its delivery life cycle.
    AnswerStatus, "status" {
        Held => "held",
        Claimed => "claimed",
        Taken => "taken",
        SetAside => "set_aside",
    }
);

/// Who is deleting a page, which decides the checks that apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteBy {
    /// An agent over the socket: only its own pages, a work page only with
    /// `force`, and never while answers are Held.
    Session { session: SessionId, force: bool },
    /// The person in the browser: any page, discarding the Held answers
    /// only when `held_shown` is how many there are.
    Person { held_shown: u32 },
}

/// A completed delete. `discarded` counts the Held answers a person's delete
/// removed; it is 0 for a session's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deleted {
    pub id: PageId,
    pub last_version: u32,
    pub discarded: u32,
}

/// One page in a listing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageSummary {
    pub id: PageId,
    pub page_type: PageType,
    pub title: String,
    pub session: SessionId,
    pub version: u32,
    pub revision: u64,
    pub closed: bool,
    /// Whether the agent is making its next version
    /// (rewriting-state-and-sent-threads D9).
    pub rewriting: bool,
    pub created_ms: i64,
    /// The last publish or state patch.
    pub updated_ms: i64,
    /// When a person pinned the page; `None` when it isn't pinned.
    pub pinned_ms: Option<i64>,
    /// How many of its answers are Held, and how many Claimed.
    pub held: u32,
    pub claimed: u32,
}

/// A page's current version data and live state, plus the event position
/// it was read at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageView {
    pub id: PageId,
    pub page_type: PageType,
    pub title: String,
    pub session: SessionId,
    pub version: u32,
    pub data: Value,
    pub state: Value,
    pub revision: u64,
    pub created_ms: i64,
    /// The last publish or state patch.
    pub updated_ms: i64,
    /// The version published with the unattended request, if any; it may
    /// be an older one, left from before the per-version rule.
    pub unattended_requested_version: Option<u32>,
    /// True while the current version is the requested one, which is when
    /// the page is eligible for unattended reopen.
    pub unattended_requested: bool,
    pub boot: ulid::Ulid,
    pub seq: u64,
}

/// What the browser is told about a page's owning session. It carries the
/// label made from the session's folder, never the folder itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnerStatus {
    pub label: String,
    /// With the stale-turn rule applied.
    pub turn: Turn,
    pub last_hook_ms: Option<i64>,
    /// The session has an open unattended run.
    pub run_open: bool,
    /// The text of the control that opens the session in its agent host;
    /// `None` when the host has no way to open it.
    pub open_label: Option<String>,
    /// Since when nothing has been able to bring the idle session an answer;
    /// `None` while something can. What that is, a connected wait or a wake by
    /// the service, is its host's to say. It isn't stored, so the store always
    /// leaves it `None` and the service fills it in after the store call.
    pub not_listening_since_ms: Option<i64>,
    /// The session's host, `None` when it has no row. This field and those
    /// below are for the service, which works out from them whether anything
    /// can reach the session; they never go to a browser.
    #[serde(skip)]
    pub host: Option<HostId>,
    /// `None` when the session has no row.
    #[serde(skip)]
    pub records_dir: Option<PathBuf>,
    /// The owner cut the session's last turn short.
    #[serde(skip)]
    pub interrupted: bool,
    /// Since when a Held answer has waited with nothing happening: the
    /// latest of the time the oldest one was made, the last wake and the
    /// last signal. `None` with nothing Held.
    #[serde(skip)]
    pub waiting_since_ms: Option<i64>,
}

/// The agent host of the session that owns a page, and the reference that
/// host gave the session. The service opens the session with it; it never
/// goes to a browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageHost {
    /// `None` when the session has no row.
    pub host: Option<HostId>,
    pub host_ref: Option<String>,
}

/// A page as a preview shows it: the page view's fields without the
/// unattended request or a position of its own, plus `closed`,
/// `rewriting`, `pinned_ms`, `held` and `claimed` as the listing gives them,
/// and its owner status. It carries no answers, tokens, folders or records
/// folders.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PagePreview {
    pub id: PageId,
    pub page_type: PageType,
    pub title: String,
    pub session: SessionId,
    pub version: u32,
    pub data: Value,
    pub state: Value,
    pub revision: u64,
    pub created_ms: i64,
    pub updated_ms: i64,
    pub closed: bool,
    pub rewriting: bool,
    pub pinned_ms: Option<i64>,
    pub held: u32,
    pub claimed: u32,
    pub owner: OwnerStatus,
}

/// The pages asked for, in the order asked with each id once, the ids with
/// no page, and the event position they were all read at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Previews {
    pub boot: ulid::Ulid,
    pub seq: u64,
    pub pages: Vec<PagePreview>,
    pub missing: Vec<PageId>,
}

/// One answer as the store reports it, without its claim token.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerView {
    pub id: AnswerId,
    /// The id the submitter made to dedupe resends. Read only by the paired
    /// browser's page read, which matches its own sends against it; agents
    /// never get it.
    pub client_id: String,
    pub page: PageId,
    pub version: u32,
    /// The type of the version it was made on, which may not be the page's
    /// type now, and is kept after that version has gone.
    pub page_type: PageType,
    pub kind: AnswerKind,
    pub data: Value,
    pub anchor: Option<Value>,
    pub made_ms: i64,
    pub made_by_person: bool,
    pub status: AnswerStatus,
    pub taken_ms: Option<i64>,
    pub set_aside_ms: Option<i64>,
    pub set_aside_reason: Option<String>,
}

/// One agent reply as a page read shows it: what it answers, the thread
/// it belongs to, its text and when the service stored it. It never
/// carries the reply's client id or the session that wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplyView {
    pub id: ReplyId,
    /// The answer replied to.
    pub to: AnswerId,
    /// The thread's first entry; differs from `to` only when the reply
    /// answers a reply-back message.
    pub thread: AnswerId,
    pub text: String,
    pub made_ms: i64,
}

/// Held answers of one session: how many, and on which pages. Also its pages
/// still being rewritten, which no answer tells an agent that has lost its
/// context (rewriting-state-and-sent-threads D16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldSummary {
    pub count: usize,
    pub pages: Vec<PageId>,
    pub rewriting: Vec<PageId>,
}

/// A session that needs a reconnect if it has no wait running, which the
/// store can't tell (add-session-reconnect D4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietSession {
    pub id: SessionId,
    pub label: String,
    /// With the stale-turn rule applied.
    pub turn: Turn,
    /// `None` for a session seen only through publishing.
    pub last_hook_ms: Option<i64>,
    pub held: usize,
    /// The agent host the session runs in; `None` for an owner with no
    /// session row.
    pub host: Option<HostId>,
    /// The agent host's opaque reference for the session.
    pub host_ref: Option<String>,
    /// The pages that made it qualify, oldest first.
    pub pages: Vec<QuietPage>,
    /// Another session of the same host with the same `host_ref` was heard
    /// from later, so the reference now leads to that one
    /// (add-session-reconnect D7).
    pub ref_moved_on: bool,
}

/// A page that made its session a [`QuietSession`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietPage {
    pub id: PageId,
    pub title: String,
}

/// Every page plus the event position it was read at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub boot: ulid::Ulid,
    pub seq: u64,
    pub pages: Vec<PageSummary>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn host_id_accepts_only_its_form() {
        let longest = format!("a{}", "-9z".repeat(10)) + "b";
        assert_eq!(longest.len(), HostId::MAX_LEN);
        for good in ["a", "host", "host-b2", &longest] {
            let id = HostId::parse(good).unwrap();
            assert_eq!((id.as_str(), id.to_string().as_str()), (good, good));
            assert_eq!(serde_json::to_value(&id).unwrap(), json!(good));
            assert_eq!(serde_json::from_value::<HostId>(json!(good)).unwrap(), id);
        }
        let too_long = "a".repeat(33);
        for bad in [
            "", &too_long, "Host", "hoSt", "a b", "a/b", "1a", "-a", "a_b", "a\n", "é",
        ] {
            assert!(
                matches!(HostId::parse(bad), Err(Error::InvalidData { path }) if path == "host"),
                "{bad:?}"
            );
            assert!(
                serde_json::from_value::<HostId>(json!(bad)).is_err(),
                "{bad:?}"
            );
        }
    }
}
