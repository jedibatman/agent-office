//! The confirmation dialog's argv, the parsing of its result, and the
//! dialog call against fake programs. Nothing here runs `osascript`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use agent_office::service::dialog::{
    DialogResult, MESSAGE, SCRIPT, TITLE, confirm_unattended, dialog_args, parse_dialog_output,
};

#[test]
fn dialog_script_is_constant_and_text_is_argv() {
    assert_eq!(
        SCRIPT,
        [
            "on run argv",
            "display dialog (item 1 of argv) with title (item 2 of argv) buttons \
             {\"Cancel\", \"Turn On\"} default button \"Cancel\" cancel button \"Cancel\" \
             giving up after 60",
            "end run",
        ]
    );
    assert_eq!(TITLE, "Agent Office");
    assert_eq!(
        MESSAGE,
        "Let agents reopen closed sessions to act on your answers, without you watching? \
         Runs never prompt and stop after 15 minutes."
    );

    let message = "hi\" & do shell script \"touch x";
    let title = "t\" & do shell script \"touch y";
    let args = dialog_args(message, title);
    assert_eq!(
        args,
        [
            "-e", SCRIPT[0], "-e", SCRIPT[1], "-e", SCRIPT[2], "--", message, title,
        ]
    );
    let dashes = args.iter().position(|a| a == "--").unwrap();
    for arg in &args[..dashes] {
        assert!(!arg.contains("do shell script"), "{arg}");
    }
}

#[test]
fn only_exact_turn_on_result_confirms() {
    use DialogResult::{Declined, TurnOn};
    let cases = [
        (true, "button returned:Turn On, gave up:false", TurnOn),
        (true, "button returned:Turn On, gave up:false\n", TurnOn),
        (true, "button returned:, gave up:true", Declined),
        (true, "button returned:Turn On, gave up:true", Declined),
        (true, "", Declined),
        (false, "button returned:Turn On, gave up:false", Declined),
        (true, "button returned:Turn On, gave up:false\n\n", Declined),
        (true, " button returned:Turn On, gave up:false", Declined),
        (true, "button returned:Cancel, gave up:false", Declined),
    ];
    for (exit_ok, stdout, want) in cases {
        assert_eq!(
            parse_dialog_output(exit_ok, stdout),
            want,
            "{exit_ok} {stdout:?}"
        );
    }
}

/// Serializes the tests that run a dialog: only one can be open per process.
static DIALOG_TESTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A fake dialog program that runs `body` as a shell script.
fn fake_dialog(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

const TURN_ON: &str = "echo 'button returned:Turn On, gave up:false'";

#[tokio::test]
async fn confirm_unattended_reads_the_dialog_result() {
    let _serial = DIALOG_TESTS.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let args = dir.path().join("args");
    let turn_on = fake_dialog(
        dir.path(),
        "turn-on",
        &format!("printf '%s\\n' \"$@\" > '{}'\n{TURN_ON}", args.display()),
    );
    assert_eq!(confirm_unattended(&turn_on).await, DialogResult::TurnOn);
    let recorded = fs::read_to_string(&args).unwrap();
    assert_eq!(
        recorded.lines().collect::<Vec<_>>(),
        dialog_args(MESSAGE, TITLE)
    );

    let cancel = fake_dialog(dir.path(), "cancel", &format!("{TURN_ON}\nexit 1"));
    assert_eq!(confirm_unattended(&cancel).await, DialogResult::Declined);

    let missing = dir.path().join("missing");
    assert_eq!(confirm_unattended(&missing).await, DialogResult::Declined);

    let slow = fake_dialog(dir.path(), "slow", &format!("sleep 2\n{TURN_ON}"));
    let first = tokio::spawn({
        let slow = slow.clone();
        async move { confirm_unattended(&slow).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let started = Instant::now();
    assert_eq!(confirm_unattended(&turn_on).await, DialogResult::Declined);
    assert!(started.elapsed() < Duration::from_millis(500));
    assert_eq!(first.await.unwrap(), DialogResult::TurnOn);
}

#[tokio::test]
async fn dropped_dialog_request_keeps_the_lock() {
    let _serial = DIALOG_TESTS.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let slow = fake_dialog(dir.path(), "slow", &format!("sleep 2\n{TURN_ON}"));
    let turn_on = fake_dialog(dir.path(), "turn-on", TURN_ON);

    // The request goes away while its dialog is still on screen.
    let dropped = tokio::time::timeout(Duration::from_millis(200), confirm_unattended(&slow)).await;
    assert!(dropped.is_err());

    // The dialog is still showing, so a second request is declined at once.
    let started = Instant::now();
    assert_eq!(confirm_unattended(&turn_on).await, DialogResult::Declined);
    assert!(started.elapsed() < Duration::from_millis(500));

    // Once the first dialog exits, the lock is free again.
    tokio::time::sleep(Duration::from_millis(2_500)).await;
    assert_eq!(confirm_unattended(&turn_on).await, DialogResult::TurnOn);
}
