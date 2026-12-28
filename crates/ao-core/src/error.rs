//! The error type shared by the store, the service and the CLI.

use std::fmt;

use crate::model::AnswerStatus;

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
    SocketPathTooLong {
        len: usize,
        max: usize,
    },
    AlreadyRunning,
    Io(std::io::Error),
    Db(rusqlite::Error),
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
            Error::SocketPathTooLong { .. } => "socket_path_too_long",
            Error::AlreadyRunning => "already_running",
            Error::Io(_) => "io",
            Error::Db(_) => "db",
        }
    }
}

/// The longest data path shown in `InvalidData`'s text; a longer one (a
/// long `steps` or `items` key, say) is cut short with an ellipsis.
pub const MAX_SHOWN_PATH_CHARS: usize = 200;

/// Shows the code plus the variant's own fields only. Inner I/O and database
/// errors are left to `source()`, so the text never echoes page content.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = self.code();
        match self {
            Error::TooLarge { what } => write!(f, "{code}: {what}"),
            Error::InvalidData { path } if path.chars().count() > MAX_SHOWN_PATH_CHARS => {
                let shown: String = path.chars().take(MAX_SHOWN_PATH_CHARS).collect();
                write!(f, "{code}: {shown}…")
            }
            Error::InvalidData { path } => write!(f, "{code}: {path}"),
            Error::StaleVersion { current } => write!(f, "{code}: current {current}"),
            Error::RevisionMismatch { current } => write!(f, "{code}: current {current}"),
            Error::BadTransition { from, op } => write!(f, "{code}: {op} from {from}"),
            Error::AnswersPending { held, claimed } => {
                write!(f, "{code}: held={held} claimed={claimed}")
            }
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
