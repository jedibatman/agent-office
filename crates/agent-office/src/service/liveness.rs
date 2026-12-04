//! Whether a Claude Code session still has a process, and how long ago its
//! transcript changed. The runner reopens a session only when both say it
//! is closed and quiet: resuming one the app still has open forks its
//! transcript (decision 0001).
//!
//! The session files Claude Code keeps under `<config_dir>/sessions/` are
//! undocumented, so every case this module can't read counts as live.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::SystemTime;

use ao_core::model::SessionId;
use serde_json::Value;

/// Where `ps` lives on macOS; the service's own `PATH` may be minimal.
const PS: &str = "/bin/ps";

/// Whether `session` has a live process, from the session files under
/// `<config_dir>/sessions/`.
///
/// A file names the session's process when its `sessionId` matches. That
/// process is live when its `pid` answers `kill(pid, 0)` and its recorded
/// `procStart` matches the start time `ps` reports for the pid. Only two
/// start times that both parse and differ mean the pid now belongs to
/// another process. A missing `sessions` folder means not live; any other
/// error reading the folder or one of its files means live. Files that
/// aren't JSON naming a session are skipped.
pub fn session_is_live(config_dir: &Path, session: &SessionId) -> bool {
    let entries = match fs::read_dir(config_dir.join("sessions")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return false,
        Err(_) => return true,
    };
    for entry in entries {
        let Ok(entry) = entry else { return true };
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        if file_says_live(&path, session) {
            return true;
        }
    }
    false
}

/// One session file's verdict: true when it names `session` and its
/// process can't be shown to be gone or to be another process.
fn file_says_live(path: &Path, session: &SessionId) -> bool {
    match fs::metadata(path) {
        Ok(meta) if !meta.is_file() => return false,
        Ok(_) => {}
        Err(_) => return true,
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => return true,
    };
    let Ok(Value::Object(file)) = serde_json::from_slice::<Value>(&bytes) else {
        return false;
    };
    if file.get("sessionId").and_then(Value::as_str) != Some(session.as_str()) {
        return false;
    }
    // The file names this session; from here on, anything unclear is live.
    let pid = match file.get("pid").and_then(Value::as_i64) {
        Some(pid) if pid > 0 && pid <= i64::from(libc::pid_t::MAX) => pid as libc::pid_t,
        _ => return true,
    };
    if !pid_exists(pid) {
        return false;
    }
    let Some(recorded) = file.get("procStart").and_then(Value::as_str) else {
        return true;
    };
    let (Some(recorded), Some(actual)) = (
        parse_start_time(recorded),
        process_start_time(pid)
            .as_deref()
            .and_then(parse_start_time),
    ) else {
        return true;
    };
    recorded == actual
}

/// Whether a process with `pid` exists, even one this user may not signal.
fn pid_exists(pid: libc::pid_t) -> bool {
    // SAFETY: signal 0 sends nothing; it only checks the pid.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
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
/// 2026`), as (year, month, day, hour, minute, second). The weekday must
/// be a valid name but isn't compared, since the date fixes it.
fn parse_start_time(text: &str) -> Option<(u32, u32, u32, u32, u32, u32)> {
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
    Some((year, month, day, hour, minute, second))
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
/// when a project folder can't be read (the runner then waits).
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
