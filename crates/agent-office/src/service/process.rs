//! Process helpers shared by the service and the agent host binding: two
//! pid checks with different meanings, a process's start time and its
//! command line from `ps`, the parse of `ps`'s start-time format, a signal
//! to a whole process group, and whether a file can be run.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Where `ps` lives on macOS; the service's own `PATH` may be minimal.
const PS: &str = "/bin/ps";

/// Whether a process with `pid` exists, even one this user may not signal
/// (`kill(pid, 0)` succeeds or fails with `EPERM`).
pub fn pid_exists_or_eperm(pid: libc::pid_t) -> bool {
    // SAFETY: signal 0 sends nothing; it only checks the pid.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Whether `pid` is above 1 and this user may signal it (`kill(pid, 0)`
/// succeeds).
pub fn can_signal(pid: u32) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 only checks that the pid exists and may be
    // signalled.
    pid > 1 && unsafe { libc::kill(pid, 0) } == 0
}

/// Sends `signal` to the process group `pid` leads. Never to pid 0 or 1,
/// which would name this service's own group or every process.
pub fn signal_group(pid: u32, signal: libc::c_int) {
    let Ok(pid) = i32::try_from(pid) else { return };
    if pid <= 1 {
        return;
    }
    // SAFETY: kill has no memory preconditions; a negative pid names the
    // group the service started.
    unsafe {
        libc::kill(-pid, signal);
    }
}

/// The pid's start time from `ps`, as seconds since 1970-01-01 00:00:00
/// in the service's local time (not UTC), or None when it can't be read or
/// parsed.
pub fn process_start_local_s(pid: libc::pid_t) -> Option<i64> {
    process_start_time(pid)
        .as_deref()
        .and_then(parse_start_time)
}

/// The start time `ps -o lstart=` reports for `pid` in the C locale and
/// the service's time zone, or None when `ps` fails.
pub fn process_start_time(pid: libc::pid_t) -> Option<String> {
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

/// The command line `ps -o command=` reports for `pid` in the C locale
/// (bytes that aren't UTF-8 replaced), or None when `ps` can't be run or
/// fails.
pub fn process_command_line(pid: u32) -> Option<String> {
    let out = Command::new(PS)
        .args(["-o", "command=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A start time in the form `%a %b %e %H:%M:%S %Y` (`Fri Dec  4 14:01:13
/// 2026`), as seconds since 1970-01-01 00:00:00 in the zone it was written
/// in. The weekday must be a valid name but isn't used, since the date
/// fixes it.
pub fn parse_start_time(text: &str) -> Option<i64> {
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

/// Whether `path` is a file with an execute bit set.
pub fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
