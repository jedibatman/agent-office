//! The live-process and transcript checks the runner makes before a reopen.

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use agent_office::service::liveness::{session_is_live, transcript_age_ms};
use ao_core::model::SessionId;
use serde_json::json;

const ID: &str = "liveness-test-session";

fn session() -> SessionId {
    SessionId::parse(ID).unwrap()
}

/// Writes `<config>/sessions/<name>.json` with the given body.
fn write_session_file(config: &Path, name: &str, body: serde_json::Value) {
    let dir = config.join("sessions");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{name}.json")), body.to_string()).unwrap();
}

/// A process's start time as `ps -o lstart=` prints it in the C locale.
fn start_time(pid: u32) -> String {
    let out = Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// This process's start time as `ps -o lstart=` prints it.
fn own_start_time() -> String {
    start_time(std::process::id())
}

/// A start time moved by `shift` (`date -v` form, such as `+1H`), in the
/// same format.
fn shifted(time: &str, shift: &str) -> String {
    const FORMAT: &str = "%a %b %e %H:%M:%S %Y";
    let out = Command::new("date")
        .args(["-j", &format!("-v{shift}"), "-f", FORMAT, time])
        .arg(format!("+{FORMAT}"))
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A session file naming this test's session with `pid` and `proc_start`.
fn own_session_file(config: &Path, pid: u32, proc_start: &str) {
    write_session_file(
        config,
        "1",
        json!({ "pid": pid, "sessionId": ID, "procStart": proc_start }),
    );
}

/// Puts a folder's mode back when dropped, so the temp dir can be removed
/// even if the test fails.
struct RestoreMode(PathBuf);

impl Drop for RestoreMode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
    }
}

#[test]
fn missing_sessions_folder_is_not_live() {
    let config = tempfile::tempdir().unwrap();
    assert!(!session_is_live(config.path(), &session()));
}

#[test]
fn reused_pid_with_other_start_time_is_not_live() {
    let config = tempfile::tempdir().unwrap();
    // 37 s apart: not a time zone shift, so the pid is another process.
    let other = shifted(&own_start_time(), "+37S");
    own_session_file(config.path(), std::process::id(), &other);
    assert!(!session_is_live(config.path(), &session()));
}

#[test]
fn start_time_off_by_whole_hours_counts_as_live() {
    let config = tempfile::tempdir().unwrap();
    let zone_shifted = shifted(&own_start_time(), "+1H");
    own_session_file(config.path(), std::process::id(), &zone_shifted);
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn start_time_a_week_off_is_not_live() {
    let config = tempfile::tempdir().unwrap();
    let old = shifted(&own_start_time(), "-7d");
    own_session_file(config.path(), std::process::id(), &old);
    assert!(!session_is_live(config.path(), &session()));
}

#[test]
fn unreadable_sessions_folder_counts_as_live() {
    let config = tempfile::tempdir().unwrap();
    let dir = config.path().join("sessions");
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = RestoreMode(dir);
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn unparseable_proc_start_counts_as_live() {
    let config = tempfile::tempdir().unwrap();
    write_session_file(
        config.path(),
        "1",
        json!({
            "pid": std::process::id(),
            "sessionId": ID,
            "procStart": "2001-01-01T00:00:00Z",
        }),
    );
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn session_file_with_own_pid_is_live() {
    let config = tempfile::tempdir().unwrap();
    // Another session's file with the same pid must not make a difference.
    write_session_file(
        config.path(),
        "other",
        json!({
            "pid": std::process::id(),
            "sessionId": "some-other-session",
            "procStart": "Mon Jan  1 00:00:00 2001",
        }),
    );
    assert!(!session_is_live(config.path(), &session()));
    write_session_file(
        config.path(),
        "own",
        json!({
            "pid": std::process::id(),
            "sessionId": ID,
            "procStart": own_start_time(),
        }),
    );
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn transcript_age_reads_newest_match() {
    let config = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    assert_eq!(transcript_age_ms(config.path(), &session(), now), None);
    for (project, age) in [("older", 60), ("newer", 5)] {
        let dir = config.path().join("projects").join(project);
        fs::create_dir_all(&dir).unwrap();
        let file = File::create(dir.join(format!("{ID}.jsonl"))).unwrap();
        file.set_modified(now - Duration::from_secs(age)).unwrap();
    }
    // A newer file for another session doesn't count.
    let other = config.path().join("projects").join("newer");
    File::create(other.join("some-other-session.jsonl"))
        .unwrap()
        .set_modified(now)
        .unwrap();
    let age = transcript_age_ms(config.path(), &session(), now).unwrap();
    assert!((4_000..=6_000).contains(&age), "age {age}");
}
