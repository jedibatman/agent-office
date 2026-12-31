//! Whether a Claude Code session still has a process, and how long ago its
//! transcript changed. The runner reopens a session only when both say it
//! is closed and quiet: resuming one the app still has open forks its
//! transcript (decision 0001).
//!
//! The session files Claude Code keeps under `<records_dir>/sessions/` are
//! undocumented, so a folder or file this module can't read, a file too
//! large to be one, a file that names the session but can't be checked, and
//! a file of an unknown shape named by a live pid or by the session all
//! count as live. A file naming another session is passed over.
//!
//! A missing `sessions` folder holds the run back rather than reading as
//! closed: the folder has persisted on the owner's machine since 8/2026,
//! so a missing one more likely means a wrong or moved records folder.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::time::{Duration, SystemTime};

use ao_core::model::SessionId;
use serde_json::Value;

use crate::host::Liveness;
use crate::service::process::{parse_start_time, pid_exists_or_eperm, process_start_time};

/// The largest session file read; a larger one counts as live.
const MAX_SESSION_FILE: u64 = 64 * 1024;

/// How long to wait before reading a file that wasn't JSON once more, in
/// case it was caught mid-write.
const REREAD_AFTER: Duration = Duration::from_millis(50);

/// Whether `session` has a live process, from the session files under
/// `<records_dir>/sessions/`.
///
/// A file names the session's process when its `sessionId` matches. That
/// process is live when its `pid` answers `kill(pid, 0)` and its recorded
/// `procStart` matches the start time `ps` reports for the pid, or differs
/// from it by whole 15-minute steps within 26 hours (a time zone change).
/// Only two start times that both parse and differ by any other amount
/// mean the pid now belongs to another process.
///
/// A missing `sessions` folder means not closed (see
/// [`Liveness::NoRecords`]); any other error reading the folder or one of
/// its files, or a file over 64 KiB, means live. A file that isn't a JSON
/// object is read once more after 50 ms; if it still isn't, or it is an
/// object without a string `sessionId` (an unknown shape), it counts as
/// live when its name is a pid that exists or the session's id, and is
/// skipped otherwise. JSON naming another session is skipped.
///
/// Blocking: it reads files, may sleep 50 ms and runs `ps`.
pub fn session_is_live(records_dir: &Path, session: &SessionId) -> bool {
    session_liveness(records_dir, session) != Liveness::Closed
}

/// [`session_is_live`] with its reason: [`Liveness::NoRecords`] when the
/// `sessions` folder doesn't exist; [`Liveness::Open`] when a file names
/// the session and its process can't be shown gone, or the folder or a
/// file couldn't be read; [`Liveness::OpenUnknownRecord`] when only a
/// file of an unknown shape holds it (one named by the session or by a
/// live pid), until the file is removed or the pid ends. A file of an
/// unknown shape doesn't end the search: any other file that settles it as
/// live wins, so the reason doesn't depend on the order the folder lists
/// its files.
pub fn session_liveness(records_dir: &Path, session: &SessionId) -> Liveness {
    let entries = match fs::read_dir(records_dir.join("sessions")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Liveness::NoRecords,
        Err(_) => return Liveness::Open,
    };
    let mut verdict = Liveness::Closed;
    for entry in entries {
        let Ok(entry) = entry else {
            return Liveness::Open;
        };
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        match file_says_live(&path, session) {
            // One file never says NoRecords; either way it isn't closed.
            Liveness::Open | Liveness::NoRecords | Liveness::Unknown => return Liveness::Open,
            Liveness::OpenUnknownRecord => verdict = Liveness::OpenUnknownRecord,
            Liveness::Closed => {}
        }
    }
    verdict
}

/// One session file's verdict: live when it names `session` and its
/// process can't be shown to be gone or to be another process.
fn file_says_live(path: &Path, session: &SessionId) -> Liveness {
    let file = match read_session_file(path) {
        SessionFile::Object(file) => file,
        SessionFile::NotAFile => return Liveness::Closed,
        SessionFile::Unreadable => return Liveness::Open,
        SessionFile::NotJson => {
            std::thread::sleep(REREAD_AFTER);
            match read_session_file(path) {
                SessionFile::Object(file) => file,
                SessionFile::NotAFile => return Liveness::Closed,
                SessionFile::Unreadable => return Liveness::Open,
                SessionFile::NotJson => return unknown_shape(path, session),
            }
        }
    };
    match file.get("sessionId").and_then(Value::as_str) {
        Some(id) if id == session.as_str() => {}
        Some(_) => return Liveness::Closed,
        // The key may have been renamed: judge the file by its name.
        None => return unknown_shape(path, session),
    }
    // The file names this session; from here on, anything unclear is live.
    let pid = match file.get("pid").and_then(Value::as_i64) {
        Some(pid) if pid > 0 && pid <= i64::from(libc::pid_t::MAX) => pid as libc::pid_t,
        _ => return Liveness::Open,
    };
    if !pid_exists_or_eperm(pid) {
        return Liveness::Closed;
    }
    let Some(recorded) = file.get("procStart").and_then(Value::as_str) else {
        return Liveness::Open;
    };
    let (Some(recorded), Some(actual)) = (
        parse_start_time(recorded),
        process_start_time(pid)
            .as_deref()
            .and_then(parse_start_time),
    ) else {
        return Liveness::Open;
    };
    if same_process_start(recorded, actual) {
        Liveness::Open
    } else {
        Liveness::Closed
    }
}

/// Whether two start times, in seconds, can be the same moment. Claude
/// Code writes `procStart` in its own time zone at session start, and `ps`
/// prints in the service's, so after a zone change (or with `TZ` set in a
/// terminal) the two differ by a whole offset. Any gap within 2 s of a
/// whole number of 15-minute steps within 26 hours, zero included, counts
/// as the same, since the two may round the start differently; a reused
/// pid lands on such a gap only about once in 180.
fn same_process_start(a: i64, b: i64) -> bool {
    const STEP_S: i64 = 15 * 60;
    const SLACK_S: i64 = 2;
    const MAX_SHIFT_S: i64 = 26 * 60 * 60;
    let gap = (a - b).abs();
    let off_step = gap % STEP_S;
    gap <= MAX_SHIFT_S + SLACK_S && (off_step <= SLACK_S || off_step >= STEP_S - SLACK_S)
}

/// What reading one session file found.
enum SessionFile {
    Object(serde_json::Map<String, Value>),
    /// A folder or other non-file entry: skipped.
    NotAFile,
    /// Not a JSON object, perhaps because it was caught mid-write.
    NotJson,
    /// An error, or over 64 KiB: counts as live.
    Unreadable,
}

fn read_session_file(path: &Path) -> SessionFile {
    match fs::metadata(path) {
        Ok(meta) if !meta.is_file() => return SessionFile::NotAFile,
        Ok(meta) if meta.len() > MAX_SESSION_FILE => return SessionFile::Unreadable,
        Ok(_) => {}
        Err(_) => return SessionFile::Unreadable,
    }
    let mut bytes = Vec::new();
    let read =
        File::open(path).and_then(|file| file.take(MAX_SESSION_FILE + 1).read_to_end(&mut bytes));
    if read.is_err() || bytes.len() as u64 > MAX_SESSION_FILE {
        return SessionFile::Unreadable;
    }
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(file)) => SessionFile::Object(file),
        _ => SessionFile::NotJson,
    }
}

/// A file that can't say which session it is: live when its name is the
/// pid of a process that exists (Claude Code names them `<pid>.json`; the
/// file may be mid-write or of a new shape) or the session's own id (the
/// naming may have changed).
fn unknown_shape(path: &Path, session: &SessionId) -> Liveness {
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return Liveness::Closed;
    };
    let live = stem == session.as_str()
        || stem
            .parse::<libc::pid_t>()
            .is_ok_and(|pid| pid > 0 && pid_exists_or_eperm(pid));
    if live {
        Liveness::OpenUnknownRecord
    } else {
        Liveness::Closed
    }
}

/// How long ago, in ms, the session's transcript last changed: the newest
/// `<records_dir>/projects/*/<session>.jsonl`. None when there is none, or
/// when a project folder can't be read (the runner then waits). Negative
/// when the file's modified time is after `now`; callers must treat that
/// as not quiet.
pub fn transcript_age_ms(records_dir: &Path, session: &SessionId, now: SystemTime) -> Option<i64> {
    // The id becomes a file name; refuse one that could name another path.
    SessionId::parse(session.as_str()).ok()?;
    let name = format!("{}.jsonl", session.as_str());
    let mut newest: Option<SystemTime> = None;
    for entry in fs::read_dir(records_dir.join("projects")).ok()? {
        let entry = entry.ok()?;
        let meta = match fs::metadata(entry.path().join(&name)) {
            Ok(meta) => meta,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                continue;
            }
            Err(_) => return None,
        };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().ok()?;
        newest = Some(newest.map_or(modified, |n| n.max(modified)));
    }
    let modified = newest?;
    Some(match now.duration_since(modified) {
        Ok(age) => i64::try_from(age.as_millis()).unwrap_or(i64::MAX),
        Err(ahead) => -i64::try_from(ahead.duration().as_millis()).unwrap_or(i64::MAX),
    })
}
