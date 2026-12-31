//! The live-process and transcript checks the runner makes before a reopen.

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

use agent_office::host::Liveness;
use agent_office::host::claude_code::liveness::{
    session_is_live, session_liveness, transcript_age_ms,
};
use agent_office::host::codex;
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
    let mut date = Command::new("date");
    if cfg!(target_os = "macos") {
        date.args(["-j", &format!("-v{shift}"), "-f", FORMAT, time]);
    } else {
        // GNU `date` has no `-v`, and takes the unit as a word.
        let (amount, unit) = shift.split_at(shift.len() - 1);
        let unit = match unit {
            "S" => "seconds",
            "H" => "hours",
            "d" => "days",
            _ => panic!("no word for {shift}"),
        };
        date.args(["-d", &format!("{time} UTC {amount} {unit}")]);
    }
    let out = date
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
fn missing_sessions_folder_holds_the_run_back() {
    let config = tempfile::tempdir().unwrap();
    // No records: not closed, so no run starts.
    assert_eq!(
        session_liveness(config.path(), &session()),
        Liveness::NoRecords
    );
    // Nor when the records folder itself doesn't exist.
    assert_eq!(
        session_liveness(&config.path().join("missing"), &session()),
        Liveness::NoRecords
    );
    // An empty folder names no open session.
    fs::create_dir(config.path().join("sessions")).unwrap();
    assert_eq!(
        session_liveness(config.path(), &session()),
        Liveness::Closed
    );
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
fn missing_proc_start_counts_as_live() {
    let config = tempfile::tempdir().unwrap();
    write_session_file(
        config.path(),
        "1",
        json!({ "pid": std::process::id(), "sessionId": ID }),
    );
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn pid_this_user_cannot_signal_counts_as_live() {
    // launchd's pid 1 belongs to root: kill(1, 0) fails with EPERM.
    let config = tempfile::tempdir().unwrap();
    own_session_file(config.path(), 1, &start_time(1));
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn dead_pid_is_not_live() {
    let config = tempfile::tempdir().unwrap();
    let mut child = Command::new("true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    own_session_file(config.path(), pid, "Mon Jan  1 00:00:00 2001");
    assert!(!session_is_live(config.path(), &session()));
}

#[test]
fn half_written_file_named_by_live_pid_counts_as_live() {
    let config = tempfile::tempdir().unwrap();
    let dir = config.path().join("sessions");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("not-a-pid.json"), "{\"pid\": ").unwrap();
    assert!(!session_is_live(config.path(), &session()));
    fs::write(
        dir.join(format!("{}.json", std::process::id())),
        "{\"pid\": ",
    )
    .unwrap();
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn oversized_session_file_counts_as_live() {
    let config = tempfile::tempdir().unwrap();
    write_session_file(
        config.path(),
        "1",
        json!({ "sessionId": "some-other-session", "pad": "x".repeat(70 * 1024) }),
    );
    assert!(session_is_live(config.path(), &session()));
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

#[test]
fn unreadable_project_folder_gives_no_transcript_age() {
    let config = tempfile::tempdir().unwrap();
    let dir = config.path().join("projects").join("locked");
    fs::create_dir_all(&dir).unwrap();
    File::create(dir.join(format!("{ID}.jsonl"))).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = RestoreMode(dir);
    assert_eq!(
        transcript_age_ms(config.path(), &session(), SystemTime::now()),
        None
    );
}

#[test]
fn future_transcript_mtime_gives_negative_age() {
    let config = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let dir = config.path().join("projects").join("p");
    fs::create_dir_all(&dir).unwrap();
    File::create(dir.join(format!("{ID}.jsonl")))
        .unwrap()
        .set_modified(now + Duration::from_secs(10))
        .unwrap();
    let age = transcript_age_ms(config.path(), &session(), now).unwrap();
    assert!((-11_000..=-9_000).contains(&age), "age {age}");
}

#[test]
fn start_time_a_second_off_counts_as_live() {
    // `ps` and Claude Code may round the start time differently.
    for shift in ["+1S", "-1S", "+2S"] {
        let config = tempfile::tempdir().unwrap();
        let rounded = shifted(&own_start_time(), shift);
        own_session_file(config.path(), std::process::id(), &rounded);
        assert!(session_is_live(config.path(), &session()), "{shift}");
    }
}

#[test]
fn session_file_without_session_id_named_by_live_pid_counts_as_live() {
    let config = tempfile::tempdir().unwrap();
    let own = std::process::id().to_string();
    // A file of an unknown shape whose name isn't a pid is passed over.
    write_session_file(config.path(), "not-a-pid", json!({ "session": ID }));
    assert!(!session_is_live(config.path(), &session()));
    // A file that names another session is passed over, whatever its name.
    write_session_file(
        config.path(),
        &own,
        json!({ "pid": std::process::id(), "sessionId": "some-other-session" }),
    );
    assert!(!session_is_live(config.path(), &session()));
    // A renamed key: the file no longer says which session it is, and its
    // name is a live pid.
    write_session_file(
        config.path(),
        &own,
        json!({ "pid": std::process::id(), "session": ID }),
    );
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn session_file_without_session_id_named_by_the_session_counts_as_live() {
    let config = tempfile::tempdir().unwrap();
    write_session_file(config.path(), ID, json!({ "process": 1 }));
    assert!(session_is_live(config.path(), &session()));
}

#[test]
fn liveness_says_when_an_unknown_file_holds_the_session() {
    let config = tempfile::tempdir().unwrap();
    fs::create_dir(config.path().join("sessions")).unwrap();
    assert_eq!(
        session_liveness(config.path(), &session()),
        Liveness::Closed
    );
    // A file of an unknown shape named by the session.
    write_session_file(config.path(), ID, json!({ "process": 1 }));
    assert_eq!(
        session_liveness(config.path(), &session()),
        Liveness::OpenUnknownRecord
    );
    // A file that names the session and its live process outranks it,
    // whichever is read first.
    own_session_file(config.path(), std::process::id(), &own_start_time());
    assert_eq!(session_liveness(config.path(), &session()), Liveness::Open);
    fs::remove_file(config.path().join("sessions").join(format!("{ID}.json"))).unwrap();
    assert_eq!(session_liveness(config.path(), &session()), Liveness::Open);
}

/// Another process that holds an exclusive lock on `path`, until dropped.
struct Locker(Child);

impl Locker {
    fn lock(path: &Path) -> Self {
        const HOLD: &str = "open(my $f, '+<', $ARGV[0]) or die; flock($f, 2 | 4) or die; \
             $| = 1; print \"locked\\n\"; <STDIN>;";
        let mut child = Command::new("perl")
            .args(["-e", HOLD])
            .arg(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(line, "locked\n");
        Self(child)
    }
}

impl Drop for Locker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Every file under `dir`: its name, size and modified time.
fn listing(dir: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let meta = entry.metadata().unwrap();
            (entry.path(), meta.len(), meta.modified().unwrap())
        })
        .collect();
    files.sort();
    files
}

#[test]
fn codex_liveness_reads_the_writer_lock() {
    let records = tempfile::tempdir().unwrap();
    let liveness = || codex::liveness::session_liveness(records.path(), &session());
    // No folder: nothing says whether the session is open.
    assert_eq!(liveness(), Liveness::NoRecords);

    let locks = records.path().join("thread-writer-locks");
    fs::create_dir(&locks).unwrap();
    let lock = locks.join(format!("{ID}.lock"));
    // Another session's lock says nothing about this one.
    let other = locks.join("other.lock");
    fs::write(&other, "").unwrap();
    let _other = Locker::lock(&other);
    let before = listing(&locks);
    assert_eq!(liveness(), Liveness::Closed, "no file");
    assert_eq!(listing(&locks), before);

    fs::write(&lock, "").unwrap();
    let before = listing(&locks);
    assert_eq!(liveness(), Liveness::Closed, "not locked");
    {
        let _held = Locker::lock(&lock);
        assert_eq!(liveness(), Liveness::Open, "locked");
        assert_eq!(liveness(), Liveness::Open, "still locked");
    }
    assert_eq!(liveness(), Liveness::Closed, "let go");
    // The check left the lock free for the next process.
    drop(Locker::lock(&lock));
    assert_eq!(listing(&locks), before);

    // A folder that can't be read hides whether the file is there.
    let restore = RestoreMode(locks.clone());
    fs::set_permissions(&locks, fs::Permissions::from_mode(0o000)).unwrap();
    assert_eq!(liveness(), Liveness::Unknown);
    drop(restore);
    // Nor does a file in the folder's place say anything.
    fs::remove_dir_all(&locks).unwrap();
    fs::write(&locks, "").unwrap();
    assert_eq!(liveness(), Liveness::Unknown);
}
