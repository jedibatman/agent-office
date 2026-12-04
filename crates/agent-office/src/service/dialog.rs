//! The native dialog that confirms turning unattended reopen on.
//!
//! `osascript` runs a constant script; the message and title reach it only
//! as argv items after `--`, so no text ever becomes script. Only the exact
//! Turn On result confirms; Cancel (a non-zero exit), the dialog giving up,
//! any other output, an error or the outer timeout all decline.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::Instant;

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

/// How often to check whether the dialog has exited.
const POLL: Duration = Duration::from_millis(100);

/// The most stdout read; the confirming line is far shorter.
const STDOUT_LIMIT: u64 = 4096;

/// Held while a dialog is open, so only one shows at a time.
static OPEN: Mutex<()> = Mutex::const_new(());

/// What the dialog decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogResult {
    TurnOn,
    Declined,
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
pub async fn confirm_unattended(program: &Path) -> DialogResult {
    let Ok(_open) = OPEN.try_lock() else {
        return DialogResult::Declined;
    };
    let deadline = Instant::now() + OUTER_TIMEOUT;
    let mut child = match Command::new(program)
        .args(dialog_args(MESSAGE, TITLE))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return DialogResult::Declined,
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return DialogResult::Declined;
    };
    let reader = tokio::task::spawn_blocking(move || {
        let mut buf = Vec::new();
        stdout.take(STDOUT_LIMIT).read_to_end(&mut buf).map(|_| buf)
    });
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => tokio::time::sleep(POLL).await,
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return DialogResult::Declined;
            }
        }
    };
    match tokio::time::timeout_at(deadline, reader).await {
        Ok(Ok(Ok(bytes))) => match String::from_utf8(bytes) {
            Ok(text) => parse_dialog_output(status.success(), &text),
            Err(_) => DialogResult::Declined,
        },
        _ => DialogResult::Declined,
    }
}
