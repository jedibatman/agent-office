//! The error type shared by the store, the service and the CLI.

use std::borrow::Cow;
use std::fmt;

use crate::model::{AnswerStatus, PageType};

#[derive(Debug)]
pub enum Error {
    NotFound,
    Exists,
    /// `what` names the limit: `"bytes"`, `"chars"`, `"depth"`, `"nodes"`,
    /// `"asset"` (an image's bytes), `"asset_pixels"` (its sides) or
    /// `"page_assets"` (the images a page's kept versions use).
    TooLarge {
        what: &'static str,
    },
    /// A shape error, with the path of the offending field.
    InvalidData {
        path: String,
    },
    /// A publish refused because the recommended option at `path` doesn't
    /// say why (require-recommendation-reasons D4).
    MissingWhy {
        path: String,
    },
    /// A publish refused because the option at `path` says why it is
    /// recommended, and isn't (D5).
    StrayWhy {
        path: String,
    },
    /// A publish refused because the ask or draft at `path` doesn't say what
    /// its buttons do, or which one the agent recommends
    /// (separate-yes-no-from-choices D11).
    UnclearChoice {
        path: String,
    },
    StaleVersion {
        current: u32,
    },
    RevisionMismatch {
        current: u64,
    },
    ClientIdReused,
    VersionGone,
    LeaseLost,
    BadTransition {
        from: AnswerStatus,
        op: &'static str,
    },
    /// A take-over refused because the page's owning session has an open
    /// unattended run.
    RunOpen,
    /// A session tried to delete a page another session owns.
    NotOwner,
    /// A session tried to delete a work page without force.
    Protected,
    /// A delete refused because answers of the page are not yet delivered.
    AnswersPending {
        held: u32,
        claimed: u32,
    },
    /// An `Answer` refused because the page's agent is making its next
    /// version (rewriting-state-and-sent-threads D10).
    PageRewriting,
    /// A publish refused because it would change the page's type, which is
    /// `current` (change-page-type D5).
    TypeChangeRefused {
        current: PageType,
        why: TypeChangeRefusal,
    },
    SocketPathTooLong {
        len: usize,
        max: usize,
    },
    AlreadyRunning,
    Io(std::io::Error),
    Db(rusqlite::Error),
}

/// Why a page kept its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeChangeRefusal {
    /// The page is a checks or work page, or would become one.
    LiveRows,
    /// Another session owns the page.
    NotOwner,
}

impl Error {
    /// The fixed lowercase code for this error. These strings are part of the
    /// wire format (`{code, detail}`) and never change.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound => "not_found",
            Error::Exists => "exists",
            Error::TooLarge { .. } => "too_large",
            Error::InvalidData { .. } => "invalid_data",
            Error::MissingWhy { .. } => "missing_why",
            Error::StrayWhy { .. } => "stray_why",
            Error::UnclearChoice { .. } => "unclear_choice",
            Error::StaleVersion { .. } => "stale_version",
            Error::RevisionMismatch { .. } => "revision_mismatch",
            Error::ClientIdReused => "client_id_reused",
            Error::VersionGone => "version_gone",
            Error::LeaseLost => "lease_lost",
            Error::BadTransition { .. } => "bad_transition",
            Error::RunOpen => "run_open",
            Error::NotOwner => "not_owner",
            Error::Protected => "protected",
            Error::AnswersPending { .. } => "answers_pending",
            Error::PageRewriting => "page_rewriting",
            Error::TypeChangeRefused { .. } => "type_change_refused",
            Error::SocketPathTooLong { .. } => "socket_path_too_long",
            Error::AlreadyRunning => "already_running",
            Error::Io(_) => "io",
            Error::Db(_) => "db",
        }
    }
}

/// The longest data path shown in an error's text; a longer one (a long
/// `steps` or `items` key, say) is cut short with an ellipsis.
pub const MAX_SHOWN_PATH_CHARS: usize = 200;

fn shown_path(path: &str) -> Cow<'_, str> {
    match path.char_indices().nth(MAX_SHOWN_PATH_CHARS) {
        Some((end, _)) => format!("{}…", &path[..end]).into(),
        None => path.into(),
    }
}

/// What a refused agent does about [`Error::MissingWhy`]. Its skill text may
/// be older than the field, so this says all it needs.
const MISSING_WHY_HELP: &str = "every recommended option needs a `why` (Markdown): in full \
     sentences the owner can weigh without reading code, why it beats the other options here, \
     what it costs, and what would change your pick. A \"Because...\" fragment isn't enough. \
     Add one to each and publish again; don't drop `recommended` instead";

/// What a refused agent does about [`Error::StrayWhy`].
const STRAY_WHY_HELP: &str = "only a recommended option takes a `why`. If this is your pick, \
     set its `recommended` to true; if not, move the text to its `summary`, or to `effect` on an \
     ask's choice";

/// What a refused agent does about [`Error::UnclearChoice`] on an ask. Its
/// skill text may know neither kind of card, so this says all it needs.
const UNCLEAR_ASK_HELP: &str = "a card is a yes or no, or a choice. Yes or no, only for a change \
     you recommend: leave out `choices`, name the card after the change, and give `reason` (why \
     you recommend approving) and `ifRejected` (what happens if the owner rejects). Choice, for \
     anything else: `choices` holds 2 to 4 of {`name`, `effect`, `recommended`?, `why`?}, at most \
     one `recommended`, each `name` up to 80 characters and named after what it does, never \
     Approve, Reject, Defer, Yes or No, nor ending in \"(Recommended)\", with a different `name` \
     and `effect` for each, the effect saying what happens; no `reason` or `ifRejected`, so put \
     background and what the choice turns on in `change`. Only a page that just confirms facts \
     keeps plain text choices, with `confirmOnly` true on the page, beside `asks`: two or more \
     different ones, never Approve, Reject or Defer, nor ending in \"(Recommended)\", no \
     `ifRejected`, and never to skip writing effects";

/// The same on a draft.
const UNCLEAR_DRAFT_HELP: &str = "`recommend` says which button you recommend, \"approve\" or \
     \"skip\", never \"change\" (make that change first), and always needs a `why` in full \
     sentences. On a page with two or more drafts, each needs it";

/// Shows the code plus the variant's own fields only. Inner I/O and database
/// errors are left to `source()`, so the text never echoes page content.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = self.code();
        match self {
            Error::TooLarge { what } => write!(f, "{code}: {what}"),
            Error::InvalidData { path } => write!(f, "{code}: {}", shown_path(path)),
            Error::MissingWhy { path } => write!(f, "{code}: {path}: {MISSING_WHY_HELP}"),
            Error::StrayWhy { path } => write!(f, "{code}: {path}: {STRAY_WHY_HELP}"),
            Error::UnclearChoice { path } => {
                let help = if path.starts_with("drafts[") {
                    UNCLEAR_DRAFT_HELP
                } else {
                    UNCLEAR_ASK_HELP
                };
                write!(f, "{code}: {}: {help}", shown_path(path))
            }
            Error::StaleVersion { current } => write!(f, "{code}: current {current}"),
            Error::RevisionMismatch { current } => write!(f, "{code}: current {current}"),
            Error::BadTransition { from, op } => write!(f, "{code}: {op} from {from}"),
            Error::AnswersPending { held, claimed } => {
                write!(f, "{code}: held={held} claimed={claimed}")
            }
            Error::TypeChangeRefused { current, why } => match why {
                TypeChangeRefusal::LiveRows => write!(
                    f,
                    "{code}: this page's type is `{current}`, and checks and work pages can't \
                     change type, nor can another page become one: their rows are live state, \
                     which a change would erase. Publish under a new id"
                ),
                TypeChangeRefusal::NotOwner => write!(
                    f,
                    "{code}: this page's type is `{current}` and another session owns it. Only \
                     the owner can change its type. If you meant a page of your own, use another \
                     id. If you mean to take this one over, publish it as `{current}` first, \
                     then change its type"
                ),
            },
            Error::SocketPathTooLong { len, max } => write!(f, "{code}: {len} > {max}"),
            _ => f.write_str(code),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            Error::Db(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e)
    }
}
