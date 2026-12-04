//! Whether a Claude Code session still has a process, and how long ago its
//! transcript changed. The runner reopens a session only when both say it
//! is closed and quiet: resuming one the app still has open forks its
//! transcript (decision 0001).
//!
//! The session files Claude Code keeps under `<config_dir>/sessions/` are
//! undocumented, so a folder or file this module can't read, a file too
//! large to be one, a file that names the session but can't be checked, and
//! a file of an unknown shape named by a live pid or by the session all
//! count as live. A file naming another session is passed over.
//!
//! One case fails open: a missing `sessions` folder reads "not live", so
//! the runner's transcript quiet check is then the only guard. Whether
//! Claude Code removes the folder when no session is open is still to be
//! checked on real hardware.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use ao_core::model::SessionId;
use serde_json::Value;

/// Where `ps` lives on macOS; the service's own `PATH` may be minimal.
const PS: &str = "/bin/ps";

/// The largest session file read; a larger one counts as live.
const MAX_SESSION_FILE: u64 = 64 * 1024;

/// How long to wait before reading a file that wasn't JSON once more, in
/// case it was caught mid-write.
const REREAD_AFTER: Duration = Duration::from_millis(50);

/// Whether `session` has a live process, from the session files under
/// `<config_dir>/sessions/`.
///
/// A file names the session's process when its `sessionId` matches. That
/// process is live when its `pid` answers `kill(pid, 0)` and its recorded
/// `procStart` matches the start time `ps` reports for the pid, or differs
/// from it by whole 15-minute steps within 26 hours (a time zone change).
/// Only two start times that both parse and differ by any other amount
/// mean the pid now belongs to another process.
///
/// A missing `sessions` folder means not live (this fails open; the
/// transcript check is then the only guard); any other error reading the
/// folder or one of its files, or a file over 64 KiB, means live. A file
/// that isn't a JSON object is read once more after 50 ms; if it still
/// isn't, or it is an object without a string `sessionId` (an unknown
/// shape), it counts as live when its name is a pid that exists or the
/// session's id, and is skipped otherwise. JSON naming another session is
/// skipped.
///
/// Blocking: it reads files, may sleep 50 ms and runs `ps`.
pub fn session_is_live(config_dir: &Path, session: &SessionId) -> bool {
    session_liveness(config_dir, session) != Liveness::NotLive
}

/// The verdict of [`session_is_live`], and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    NotLive,
    /// A file names the session and its process can't be shown gone, or
    /// the folder or a file couldn't be read.
    Live,
    /// Only a file of an unknown shape holds it: one named by the session
    /// or by a live pid. It holds until the file is removed or the pid
    /// ends.
    LiveUnknownFile,
}

/// [`session_is_live`] with its reason. A file of an unknown shape doesn't
/// end the search: any other file that settles it as live wins, so the
/// reason doesn't depend on the order the folder lists its files.
pub fn session_liveness(config_dir: &Path, session: &SessionId) -> Liveness {
    let entries = match fs::read_dir(config_dir.join("sessions")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Liveness::NotLive,
        Err(_) => return Liveness::Live,
    };
    let mut verdict = Liveness::NotLive;
    for entry in entries {
        let Ok(entry) = entry else {
            return Liveness::Live;
        };
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        match file_says_live(&path, session) {
            Liveness::Live => return Liveness::Live,
            Liveness::LiveUnknownFile => verdict = Liveness::LiveUnknownFile,
            Liveness::NotLive => {}
        }
    }
    verdict
}

/// One session file's verdict: live when it names `session` and its
/// process can't be shown to be gone or to be another process.
fn file_says_live(path: &Path, session: &SessionId) -> Liveness {
    let file = match read_session_file(path) {
        SessionFile::Object(file) => file,
        SessionFile::NotAFile => return Liveness::NotLive,
        SessionFile::Unreadable => return Liveness::Live,
        SessionFile::NotJson => {
            std::thread::sleep(REREAD_AFTER);
            match read_session_file(path) {
                SessionFile::Object(file) => file,
                SessionFile::NotAFile => return Liveness::NotLive,
                SessionFile::Unreadable => return Liveness::Live,
                SessionFile::NotJson => return unknown_shape(path, session),
            }
        }
    };
    match file.get("sessionId").and_then(Value::as_str) {
        Some(id) if id == session.as_str() => {}
        Some(_) => return Liveness::NotLive,
        // The key may have been renamed: judge the file by its name.
        None => return unknown_shape(path, session),
    }
    // The file names this session; from here on, anything unclear is live.
    let pid = match file.get("pid").and_then(Value::as_i64) {
        Some(pid) if pid > 0 && pid <= i64::from(libc::pid_t::MAX) => pid as libc::pid_t,
        _ => return Liveness::Live,
    };
    if !pid_exists(pid) {
        return Liveness::NotLive;
    }
    let Some(recorded) = file.get("procStart").and_then(Value::as_str) else {
        return Liveness::Live;
    };
    let (Some(recorded), Some(actual)) = (
        parse_start_time(recorded),
        process_start_time(pid)
            .as_deref()
            .and_then(parse_start_time),
    ) else {
        return Liveness::Live;
    };
    if same_process_start(recorded, actual) {
        Liveness::Live
    } else {
        Liveness::NotLive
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
        return Liveness::NotLive;
    };
    let live = stem == session.as_str()
        || stem
            .parse::<libc::pid_t>()
            .is_ok_and(|pid| pid > 0 && pid_exists(pid));
    if live {
        Liveness::LiveUnknownFile
    } else {
        Liveness::NotLive
    }
}

/// Whether a process with `pid` exists, even one this user may not signal.
fn pid_exists(pid: libc::pid_t) -> bool {
    // SAFETY: signal 0 sends nothing; it only checks the pid.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// The pid's start time from `ps`, as seconds since 1970-01-01 00:00:00
/// in the service's local time (not UTC), or None when it can't be read or
/// parsed.
pub(crate) fn process_start_local_s(pid: libc::pid_t) -> Option<i64> {
    process_start_time(pid)
        .as_deref()
        .and_then(parse_start_time)
}

/// The start time `ps -o lstart=` reports for `pid` in the C locale and
/// the service's time zone, or None when `ps` fails.
fn process_start_time(pid: libc::pid_t) -> Option<String> {
    let out = Command::new(PS)
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// A start time in the form `%a %b %e %H:%M:%S %Y` (`Fri Dec  4 14:01:13
/// 2026`), as seconds since 1970-01-01 00:00:00 in the zone it was written
/// in. The weekday must be a valid name but isn't used, since the date
/// fixes it.
fn parse_start_time(text: &str) -> Option<i64> {
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = text.split_whitespace();
    let (weekday, month, day, time, year) = (
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
    );
    if parts.next().is_some() || !WEEKDAYS.contains(&weekday) {
        return None;
    }
    let month = MONTHS.iter().position(|m| *m == month)? as u32 + 1;
    let day = number(day, 1..=2, 1..=31)?;
    let year = number(year, 4..=4, 1..=9999)?;
    let mut hms = time.split(':');
    let hour = number(hms.next()?, 2..=2, 0..=23)?;
    let minute = number(hms.next()?, 2..=2, 0..=59)?;
    let second = number(hms.next()?, 2..=2, 0..=60)?;
    if hms.next().is_some() {
        return None;
    }
    let days = days_from_civil(i64::from(year), i64::from(month), i64::from(day));
    Some(days * 86_400 + i64::from(hour * 3600 + minute * 60 + second))
}

/// Days from 1970-01-01 to a date in the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// A run of ASCII digits whose length and value fall in the given ranges.
fn number(
    text: &str,
    digits: std::ops::RangeInclusive<usize>,
    value: std::ops::RangeInclusive<u32>,
) -> Option<u32> {
    if !digits.contains(&text.len()) || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|n| value.contains(n))
}

/// How long ago, in ms, the session's transcript last changed: the newest
/// `<config_dir>/projects/*/<session>.jsonl`. None when there is none, or
/// when a project folder can't be read (the runner then waits). Negative
/// when the file's modified time is after `now`; callers must treat that
/// as not quiet.
pub fn transcript_age_ms(config_dir: &Path, session: &SessionId, now: SystemTime) -> Option<i64> {
    // The id becomes a file name; refuse one that could name another path.
    SessionId::parse(session.as_str()).ok()?;
    let name = format!("{}.jsonl", session.as_str());
    let mut newest: Option<SystemTime> = None;
    for entry in fs::read_dir(config_dir.join("projects")).ok()? {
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
