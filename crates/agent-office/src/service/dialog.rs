//! The native dialog that confirms turning unattended reopen on.
//!
//! `osascript` runs a constant script; the message and title reach it only
//! as argv items after `--`, so no text ever becomes script. Only the exact
//! Turn On result confirms; Cancel (a non-zero exit), the dialog giving up,
//! any other output, an error or the outer timeout all decline.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::Mutex;

/// The program that shows the dialog.
pub const PROGRAM: &str = "/usr/bin/osascript";

/// The script, one `-e` line each. The dialog's text is `item 1 of argv`
/// and its title `item 2 of argv`.
pub const SCRIPT: [&str; 3] = [
    "on run argv",
    "display dialog (item 1 of argv) with title (item 2 of argv) buttons \
     {\"Cancel\", \"Turn On\"} default button \"Cancel\" cancel button \"Cancel\" \
     giving up after 60",
    "end run",
];

/// The dialog's title.
pub const TITLE: &str = "Agent Office";

/// The dialog's message.
pub const MESSAGE: &str = "Let agents reopen closed sessions to act on your answers, \
     without you watching? Runs never prompt and stop after 15 minutes.";

/// The only stdout that confirms (one trailing newline allowed).
const CONFIRMED: &str = "button returned:Turn On, gave up:false";

/// How long to wait for the dialog before declining; past its own 60 s.
const OUTER_TIMEOUT: Duration = Duration::from_secs(70);

/// The most stdout read; the confirming line is far shorter.
const STDOUT_LIMIT: u64 = 4096;

/// Held while a dialog is open, so only one shows at a time. The guard
/// moves into the task that runs the dialog, so it outlives a dropped
/// request and is released only once the dialog has exited.
static OPEN: LazyLock<Arc<Mutex<()>>> = LazyLock::new(|| Arc::new(Mutex::new(())));

/// What the dialog decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogResult {
    TurnOn,
    Declined,
}

/// The dialog program for this service: [`dialog_program`] with the
/// process environment and test hooks as the service has them.
pub fn dialog_program_from_env() -> PathBuf {
    dialog_program(|k| std::env::var(k).ok(), super::hooks_requested())
}

/// [`PROGRAM`], or `AGENT_OFFICE_OSASCRIPT` when test hooks are on and it
/// is set. With test hooks off, nothing is read.
pub fn dialog_program(get: impl Fn(&str) -> Option<String>, test_hooks: bool) -> PathBuf {
    if test_hooks && let Some(program) = get("AGENT_OFFICE_OSASCRIPT").filter(|v| !v.is_empty()) {
        return PathBuf::from(program);
    }
    PathBuf::from(PROGRAM)
}

/// The full argv after the program: the three script lines, `--`, then
/// `message` and `title`.
pub fn dialog_args(message: &str, title: &str) -> Vec<String> {
    let mut args = Vec::with_capacity(SCRIPT.len() * 2 + 3);
    for line in SCRIPT {
        args.push("-e".to_owned());
        args.push(line.to_owned());
    }
    args.push("--".to_owned());
    args.push(message.to_owned());
    args.push(title.to_owned());
    args
}

/// `TurnOn` only for a successful exit whose stdout is exactly the Turn On
/// result, with at most one trailing newline.
pub fn parse_dialog_output(exit_ok: bool, stdout: &str) -> DialogResult {
    let line = stdout.strip_suffix('\n').unwrap_or(stdout);
    if exit_ok && line == CONFIRMED {
        DialogResult::TurnOn
    } else {
        DialogResult::Declined
    }
}

/// Shows the dialog through `program` (normally [`PROGRAM`]) and waits for
/// the result, at most 70 s. While a dialog is already open, declines at
/// once without showing another.
///
/// The dialog runs in its own task: if this call is dropped (the browser
/// went away), the dialog still runs to its exit or the 70 s kill, is
/// reaped, and keeps the lock while it is on screen.
pub async fn confirm_unattended(program: &Path) -> DialogResult {
    let Ok(open) = Arc::clone(&OPEN).try_lock_owned() else {
        return DialogResult::Declined;
    };
    let program = program.to_owned();
    let dialog = tokio::spawn(async move {
        let result = run_dialog(program).await;
        drop(open);
        result
    });
    dialog.await.unwrap_or(DialogResult::Declined)
}

/// Runs the dialog program and reads its result; kills it at the timeout.
async fn run_dialog(program: PathBuf) -> DialogResult {
    let mut child = match Command::new(&program)
        .args(dialog_args(MESSAGE, TITLE))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return DialogResult::Declined,
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill().await;
        return DialogResult::Declined;
    };
    let finished = tokio::time::timeout(OUTER_TIMEOUT, async {
        let mut bytes = Vec::new();
        (&mut stdout)
            .take(STDOUT_LIMIT)
            .read_to_end(&mut bytes)
            .await?;
        let status = child.wait().await?;
        Ok::<_, std::io::Error>((status, bytes))
    })
    .await;
    match finished {
        Ok(Ok((status, bytes))) => match String::from_utf8(bytes) {
            Ok(text) => parse_dialog_output(status.success(), &text),
            Err(_) => DialogResult::Declined,
        },
        _ => {
            // Kills the dialog and waits for it, so it is reaped.
            let _ = child.kill().await;
            DialogResult::Declined
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osascript_override_needs_test_hooks() {
        let get = |k: &str| (k == "AGENT_OFFICE_OSASCRIPT").then(|| "/fake/osascript".to_owned());
        assert_eq!(dialog_program(get, false), Path::new(PROGRAM));
        assert_eq!(dialog_program(get, true), Path::new("/fake/osascript"));
        assert_eq!(
            dialog_program(|_| Some(String::new()), true),
            Path::new(PROGRAM)
        );
        assert_eq!(dialog_program(|_| None, true), Path::new(PROGRAM));
    }
}
