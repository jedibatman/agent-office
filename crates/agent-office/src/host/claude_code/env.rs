//! What the CLI reads from Claude Code's environment, and the help and
//! refusal texts that name it.

use std::path::PathBuf;

use crate::cli::{CliError, folder};

/// `--session` help.
pub const SESSION_HELP: &str = "The session id; defaults to `CLAUDE_CODE_SESSION_ID`";

/// `wait --timeout` help.
pub const WAIT_TIMEOUT_HELP: &str = "Give up after this many seconds; without it, wait \
    forever (refused without it when CLAUDE_CODE_SESSION_ATTENDED is 0, as in `claude -p`)";

/// The `detail` of `wait`'s `unattended` refusal.
pub const UNATTENDED_DETAIL: &str = "nobody attends this session (claude -p), so a background \
    wait would keep it running for good. Don't start one, with or without --timeout: run \
    agent-office take for held answers, act on them, then end your turn.";

/// `CLAUDE_CODE_SESSION_ID`, when set and not empty.
pub fn session_from_env() -> Option<String> {
    std::env::var("CLAUDE_CODE_SESSION_ID")
        .ok()
        .filter(|s| !s.is_empty())
}

/// `CLAUDE_CODE_HOST_SESSION_ID`, the desktop app's id for the session,
/// when it has the form of one. A terminal session has none.
pub fn host_ref() -> Option<String> {
    std::env::var("CLAUDE_CODE_HOST_SESSION_ID")
        .ok()
        .filter(|id| is_desktop_id(id))
}

/// Whether `id` is a desktop app session id: `local_`, then 1 to 64 of
/// `A-Za-z0-9-`.
pub fn is_desktop_id(id: &str) -> bool {
    id.strip_prefix("local_").is_some_and(|rest| {
        (1..=64).contains(&rest.len())
            && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

/// `CLAUDE_PROJECT_DIR`, when set and not empty.
pub fn project_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_PROJECT_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
}

/// `CLAUDE_CONFIG_DIR`, else `~/.claude`. A relative `CLAUDE_CONFIG_DIR`
/// is taken from the current directory, since the service records only
/// absolute paths.
pub fn records_dir() -> Result<PathBuf, CliError> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        let dir = PathBuf::from(dir);
        if dir.is_relative() {
            return Ok(folder()?.join(dir));
        }
        return Ok(dir);
    }
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".claude"))
        .ok_or_else(|| CliError::Usage("neither CLAUDE_CONFIG_DIR nor HOME is set".into()))
}

/// Whether Claude Code runs this session with nobody attending it:
/// `CLAUDE_CODE_SESSION_ATTENDED` is exactly `0`, as in `claude -p`
/// (including the runs agent-office reopens). There a background task
/// keeps the process from exiting and wakes the agent again when it ends,
/// so a background `wait` would keep the session running for good. Unset
/// or any other value: attended.
pub fn unattended() -> bool {
    std::env::var_os("CLAUDE_CODE_SESSION_ATTENDED").is_some_and(|v| v == "0")
}
