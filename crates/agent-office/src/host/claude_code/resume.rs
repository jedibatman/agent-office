//! How a Claude Code session is resumed headless: finding the `claude`
//! program, its arguments and its environment, and recognising a resume on
//! a process's command line.

use std::path::{Path, PathBuf};

use ao_core::model::SessionId;
use ao_core::runs::RunCandidate;
use tokio::process::Command;

use crate::service::process::is_executable;

/// The program's arguments after `--resume <session>`.
const RUN_FLAGS: [&str; 5] = [
    "--print",
    "--permission-mode",
    "dontAsk",
    "--allowedTools",
    "Bash(agent-office:*)",
];
/// Folders searched for `claude` after the session's `PATH`; the first is
/// under the user's home.
const FALLBACK_HOME_DIR: &str = ".local/bin";
const FALLBACK_DIRS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
/// launchd's default `PATH`, after the fallback folders when the session
/// reported none.
const LAUNCHD_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// The folders searched after the session's `PATH`.
fn fallback_dirs(home: Option<&Path>) -> Vec<PathBuf> {
    home.map(|h| h.join(FALLBACK_HOME_DIR))
        .into_iter()
        .chain(FALLBACK_DIRS.iter().map(PathBuf::from))
        .collect()
}

/// The first `claude` that is an executable file in `path_env`'s folders
/// (absolute ones only), else in the fallback folders.
pub fn find_claude(path_env: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
    path_env
        .into_iter()
        .flat_map(|p| p.split(':'))
        .map(PathBuf::from)
        .chain(fallback_dirs(home))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("claude"))
        .find(|program| is_executable(program))
}

/// The run's `PATH`: the session's, else the fallback folders and then
/// launchd's default.
fn run_path(path_env: Option<&str>, home: Option<&Path>) -> String {
    match path_env {
        Some(path) => path.to_owned(),
        None => {
            let mut parts: Vec<String> = fallback_dirs(home)
                .iter()
                .map(|d| d.to_string_lossy().into_owned())
                .collect();
            parts.push(LAUNCHD_PATH.to_owned());
            parts.join(":")
        }
    }
}

/// `program --resume <session>` and the run flags, argv only, with the
/// session's `PATH` and, for a config dir other than `~/.claude`,
/// `CLAUDE_CONFIG_DIR` (removed otherwise). The desktop app's session id is
/// removed: a service started by hand inside a desktop session has that
/// session's, and the run's hooks would report it as their own. The caller
/// sets the folder, the process group and the stdio.
pub fn resume_command(program: &Path, run: &RunCandidate, home: Option<&Path>) -> Command {
    let mut cmd = Command::new(program);
    cmd.arg("--resume")
        .arg(run.session.as_str())
        .args(RUN_FLAGS)
        .env("PATH", run_path(run.path_env.as_deref(), home))
        .env_remove("CLAUDE_CODE_HOST_SESSION_ID");
    let default = home.map(|h| h.join(".claude"));
    if default.as_deref() == Some(run.records_dir.as_path()) {
        cmd.env_remove("CLAUDE_CONFIG_DIR");
    } else {
        cmd.env("CLAUDE_CONFIG_DIR", &run.records_dir);
    }
    cmd
}

/// Whether a process command line is a `--resume` of `session`.
pub fn is_resume_command(command_line: &str, session: &SessionId) -> bool {
    command_line.contains("--resume") && command_line.contains(session.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_command_drops_the_desktop_session_id() {
        let run = RunCandidate {
            session: SessionId::parse("s1").unwrap(),
            host: crate::host::default_id(),
            folder: "/work".into(),
            records_dir: "/config".into(),
            path_env: None,
            newest_made_ms: 0,
            last_start_ms: None,
        };
        let cmd = resume_command(Path::new("/bin/claude"), &run, None);
        // A key with no value is one the child won't inherit.
        assert!(
            cmd.as_std()
                .get_envs()
                .any(|e| e == ("CLAUDE_CODE_HOST_SESSION_ID".as_ref(), None))
        );
    }
}
