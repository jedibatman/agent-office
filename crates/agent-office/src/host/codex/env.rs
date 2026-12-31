//! What the CLI reads from Codex's environment.

use std::path::PathBuf;

use crate::cli::{CliError, folder};

/// The session id Codex gives a command's process (see [`session_from`]).
/// Not for a hook, where the variables can only be another session's
/// (add-codex-answers-and-waking D4).
pub fn session_from_env() -> Option<String> {
    session_from(|name| std::env::var(name).ok())
}

/// `CODEX_SESSION_ID`, else `CODEX_THREAD_ID`, when set and not empty. In a
/// helper agent the first is its parent's id, the one hooks report, and the
/// second is the helper's own, which no hook reports
/// (add-codex-answers-and-waking D2).
fn session_from(get: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["CODEX_SESSION_ID", "CODEX_THREAD_ID"]
        .into_iter()
        .find_map(|name| get(name).filter(|id| !id.is_empty()))
}

/// Whether `id` has the form of a Codex session id, a UUID. Codex also takes
/// a session's name where it takes an id, so anything else could reach
/// another session.
pub fn is_session_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(at, b)| match at {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// `CODEX_HOME`, else `~/.codex`, as an absolute path.
pub fn records_dir() -> Result<PathBuf, CliError> {
    if let Some(dir) = std::env::var_os("CODEX_HOME").filter(|d| !d.is_empty()) {
        return absolute(PathBuf::from(dir));
    }
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".codex"))
        .ok_or_else(|| CliError::Usage("neither CODEX_HOME nor HOME is set".into()))
}

/// `path`, taken from the current directory when it is relative, since the
/// service records only absolute paths.
pub fn absolute(path: PathBuf) -> Result<PathBuf, CliError> {
    if path.is_relative() {
        return Ok(folder()?.join(path));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARENT: &str = "01a2cdd4-fc70-7993-a345-ce9c25805c5d";
    const HELPER: &str = "01a2cdd4-fe0c-7310-a9cd-4ea4a9156ae7";

    #[test]
    fn codex_session_id_wins_over_thread_id() {
        let session = |session: Option<&str>, thread: Option<&str>| {
            session_from(|name| {
                let id = match name {
                    "CODEX_SESSION_ID" => session,
                    "CODEX_THREAD_ID" => thread,
                    _ => panic!("read {name}"),
                };
                id.map(str::to_owned)
            })
        };
        assert_eq!(
            session(Some(PARENT), Some(HELPER)).as_deref(),
            Some(PARENT),
            "a helper agent acts for its parent"
        );
        assert_eq!(session(None, Some(HELPER)).as_deref(), Some(HELPER));
        assert_eq!(session(Some(""), Some(HELPER)).as_deref(), Some(HELPER));
        assert_eq!(session(None, None), None);
        assert_eq!(session(Some(""), Some("")), None);
    }

    #[test]
    fn only_a_uuid_is_a_codex_session() {
        for good in [PARENT, HELPER, "01A2CDD4-FC70-7993-A345-CE9C25805C5D"] {
            assert!(is_session_id(good), "{good}");
        }
        for bad in [
            "",
            "my-session",
            "01a2cdd4fc707993a345ce9c25805c5d",
            "01a2cdd4-fc70-7993-a345-ce9c25805c5",
            "01a2cdd4-fc70-7993-a345-ce9c25805c5d0",
            "01a2cdd4-fc70-7993-a345-ce9c25805c5g",
            "01a2cdd4-fc70-7993-a3450ce9c25805c5d",
            "01a2cdd-4fc70-7993-a345-ce9c25805c5d",
            "------------------------------------",
            "{1a2cdd4-fc70-7993-a345-ce9c25805c5}",
        ] {
            assert!(!is_session_id(bad), "{bad}");
        }
    }
}
