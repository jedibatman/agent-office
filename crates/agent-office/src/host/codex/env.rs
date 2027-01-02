//! What the CLI reads from Codex's environment, and what it tells an agent
//! that runs there.

use std::path::PathBuf;

use crate::cli::{CliError, folder};

/// The variable that holds the session id.
pub const SESSION_VAR: &str = "CODEX_SESSION_ID";

/// Every variable that can name a session. The first one set wins.
pub const SESSION_VARS: [&str; 2] = [SESSION_VAR, "CODEX_THREAD_ID"];

/// When `wait` needs its `--timeout`, for the help.
pub const NO_ENDLESS_WAIT: &str = "in Codex";

/// The `detail` of `wait`'s `wait_not_needed` refusal.
pub const WAIT_NOT_NEEDED_DETAIL: &str = "this session needs no background wait, and the end of \
    one wouldn't wake it: agent-office wakes it when an answer comes. Don't start one; when you \
    are done, end your turn.";

/// The `detail` of `hooks_not_heard` after a publish from a session none of
/// whose hooks was ever heard.
pub const HOOKS_NEVER_HEARD_DETAIL: &str = "Codex hasn't run agent-office's hooks in this \
    session, so answers can't reach it. Ask the owner to trust the hooks: under Settings > Hooks \
    in the app, or with /hooks in the CLI. If they are trusted there already, this version of \
    Codex may not run them. Until then, run agent-office take --host codex to get answers.";

/// The same where hooks were heard before, but not in this turn. Two
/// harmless cases look alike, so it says no more than that.
pub const HOOKS_QUIET_DETAIL: &str = "agent-office heard this session's hooks before, but not in \
    this turn, so they may have stopped. Two harmless causes: a command that ran for over 30 \
    minutes, or a helper agent whose parent has stopped. If it is neither, ask the owner to look \
    at the hooks, under Settings > Hooks in the app or with /hooks in the CLI, and run \
    agent-office take --host codex to get answers.";

/// The most `take` prints, in bytes, line ends included. A model Codex
/// doesn't know gets 10,000 bytes of a command's output, and one it knows
/// 10,000 tokens, which 9,000 bytes can't pass even at a token a byte
/// (add-codex-answers-and-waking D18).
pub const TAKE_LIMIT: usize = 9_000;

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
    SESSION_VARS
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
