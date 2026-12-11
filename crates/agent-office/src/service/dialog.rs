//! The native dialog that confirms turning on unattended reopen or
//! automatic installs; one dialog at a time across both.
//!
//! `osascript` runs a constant script; the message and title reach it only
//! as argv items after `--`, so no text ever becomes script. Only the exact
//! Turn On result confirms; Cancel (a non-zero exit), the dialog giving up,
//! any other output, an error or the outer timeout all decline.
//!
//! Under test hooks the program is `AGENT_OFFICE_OSASCRIPT`, and with that
//! unset there is no program: every confirm declines without running one.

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

/// The message of the dialog that turns on unattended reopen.
pub const MESSAGE: &str = "Let agents reopen closed sessions to act on your answers, \
     without you watching? Runs never prompt and stop after 15 minutes.";

/// The message of the dialog that turns on automatic installs.
pub const UPDATE_MESSAGE: &str = "Let Agent Office install signed updates on its own when \
     you're not busy? It restarts itself to finish each one.";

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

/// What [`confirm`] came to: the dialog's answer, or `Busy` when another
/// dialog was already open, so none was shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    TurnOn,
    Declined,
    Busy,
}

/// The dialog program for this service: [`dialog_program`] with the
/// process environment and test hooks as the service has them.
pub fn dialog_program_from_env() -> Option<PathBuf> {
    dialog_program(|k| std::env::var(k).ok(), super::hooks_requested())
}

/// [`PROGRAM`] with test hooks off (nothing is read then). With them on,
/// `AGENT_OFFICE_OSASCRIPT`, or no program at all when it is unset or
/// empty, so a test service never shows a real dialog.
pub fn dialog_program(get: impl Fn(&str) -> Option<String>, test_hooks: bool) -> Option<PathBuf> {
    if !test_hooks {
        return Some(PathBuf::from(PROGRAM));
    }
    get("AGENT_OFFICE_OSASCRIPT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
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

/// Shows the dialog with `message` through `program` (normally
/// [`PROGRAM`]) and waits for the result, at most 70 s. While a dialog is
/// already open, answers `Busy` at once without showing another. With no
/// program (test hooks on and no stand-in) it declines and runs nothing.
///
/// The dialog runs in its own task: if this call is dropped (the caller
/// went away), the dialog still runs to its exit or the 70 s kill, is
/// reaped, and keeps the lock while it is on screen.
pub async fn confirm(program: Option<&Path>, message: &str) -> Confirm {
    let Some(program) = program else {
        tracing::warn!("no dialog stand-in under test hooks: declined");
        return Confirm::Declined;
    };
    let Ok(open) = Arc::clone(&OPEN).try_lock_owned() else {
        return Confirm::Busy;
    };
    let program = program.to_owned();
    let message = message.to_owned();
    let dialog = tokio::spawn(async move {
        let result = run_dialog(program, message).await;
        drop(open);
        result
    });
    match dialog.await {
        Ok(DialogResult::TurnOn) => Confirm::TurnOn,
        _ => Confirm::Declined,
    }
}

/// [`confirm`] with the unattended message; a dialog already open reads
/// as declined.
pub async fn confirm_unattended(program: Option<&Path>) -> DialogResult {
    match confirm(program, MESSAGE).await {
        Confirm::TurnOn => DialogResult::TurnOn,
        Confirm::Declined | Confirm::Busy => DialogResult::Declined,
    }
}

/// Runs the dialog program and reads its result; kills it at the timeout.
async fn run_dialog(program: PathBuf, message: String) -> DialogResult {
    let mut child = match Command::new(&program)
        .args(dialog_args(&message, TITLE))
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
        assert_eq!(
            dialog_program(get, false).as_deref(),
            Some(Path::new(PROGRAM))
        );
        assert_eq!(
            dialog_program(get, true).as_deref(),
            Some(Path::new("/fake/osascript"))
        );
        // Under test hooks, no stand-in means no program: it fails closed.
        assert_eq!(dialog_program(|_| Some(String::new()), true), None);
        assert_eq!(dialog_program(|_| None, true), None);
    }

    #[tokio::test]
    async fn test_hooks_without_osascript_decline() {
        let program = dialog_program(|_| None, true);
        assert_eq!(program, None);
        assert_eq!(
            confirm(program.as_deref(), UPDATE_MESSAGE).await,
            Confirm::Declined
        );
        assert_eq!(
            confirm_unattended(program.as_deref()).await,
            DialogResult::Declined
        );
        // Nothing ran, so the one-dialog lock is free.
        assert!(Arc::clone(&OPEN).try_lock_owned().is_ok());
    }
}
