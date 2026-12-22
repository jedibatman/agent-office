//! Opens an address in the app that handles it: the browser UI for
//! `agent-office open`, and a session in its agent host's app for the
//! browser's open-session route.
//!
//! The URL goes to `osascript` on its stdin, never as an argument, so a
//! pairing code in it shows up in no process listing. Neither the URL nor
//! anything the launcher prints is passed on.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The launcher: AppleScript's `open location` opens a URL in the app that
/// handles it.
const OSASCRIPT: &str = "/usr/bin/osascript";

/// How long the launcher may run. Generous, since `osascript` can wait on a
/// browser's cold start.
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(30);

/// How often a running launcher is checked on.
const LAUNCH_POLL: Duration = Duration::from_millis(20);

/// Why nothing was opened. The text never holds the URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchError(String);

impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LaunchError {}

fn failed(detail: impl Into<String>) -> LaunchError {
    LaunchError(detail.into())
}

/// Opens `url` and waits until the launcher has accepted it, at most 30 s.
/// Blocking.
pub fn launch(url: &str) -> Result<(), LaunchError> {
    let opener = opener(
        |k| std::env::var_os(k),
        crate::service::hooks_requested(),
        cfg!(debug_assertions),
    );
    launch_with(opener.as_deref(), url)
}

/// The program to launch with. A release build (`debug_build` off) always
/// uses `/usr/bin/osascript` and reads nothing. A debug build uses
/// `AGENT_OFFICE_TEST_OPENER` when set, and with test hooks on has no
/// program without it, so a test service never opens a real app.
fn opener(
    get: impl Fn(&str) -> Option<OsString>,
    test_hooks: bool,
    debug_build: bool,
) -> Option<OsString> {
    let real = || Some(OsString::from(OSASCRIPT));
    if !debug_build {
        return real();
    }
    match get("AGENT_OFFICE_TEST_OPENER").filter(|o| !o.is_empty()) {
        Some(stand_in) => Some(stand_in),
        None if test_hooks => None,
        None => real(),
    }
}

/// `^[A-Za-z0-9:/.#=_-]+$`: nothing that could end or escape the
/// AppleScript string the URL is placed in.
fn is_safe_url(url: &str) -> bool {
    !url.is_empty()
        && url
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":/.#=_-".contains(&b))
}

/// [`LAUNCH_TIMEOUT`], or in debug builds `AGENT_OFFICE_TEST_LAUNCH_TIMEOUT_MS`
/// when set, so tests needn't wait 30 s.
fn launch_timeout() -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("AGENT_OFFICE_TEST_LAUNCH_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|ms| *ms > 0)
    {
        return Duration::from_millis(ms);
    }
    LAUNCH_TIMEOUT
}

/// Runs `<opener> -` with `open location "<url>"` on its stdin and waits
/// for it, killing it at the deadline. Its stdout and stderr are discarded,
/// since an error message could quote the script, and so the URL. With no
/// opener, starts nothing.
fn launch_with(opener: Option<&OsStr>, url: &str) -> Result<(), LaunchError> {
    if !is_safe_url(url) {
        return Err(failed("the URL has characters that aren't allowed"));
    }
    let opener = opener.ok_or_else(|| failed("test hooks are on and no test opener is set"))?;
    let mut child = Command::new(opener)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| failed(format!("the launcher can't be started: {e}")))?;
    // A write error (the launcher quit early) is reported by its exit.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("open location \"{url}\"\n").as_bytes());
    }
    let deadline = Instant::now() + launch_timeout();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(LAUNCH_POLL),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(failed("the launcher timed out"));
            }
            Err(e) => {
                return Err(failed(format!("the launcher can't be waited for: {e}")));
            }
        }
    };
    if status.success() {
        Ok(())
    } else {
        Err(failed(format!("the launcher failed ({status})")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_urls() {
        assert!(is_safe_url(
            "http://127.0.0.1:4790/pages/plan-1#pair=Ab-_09"
        ));
        for bad in ["", "a\"b", "a\\b", "a b", "a\nb", "a?b", "a&b"] {
            assert!(!is_safe_url(bad), "{bad:?}");
        }
    }

    /// The opener chosen when `AGENT_OFFICE_TEST_OPENER` is `value`.
    fn chosen(value: Option<&str>, test_hooks: bool, debug_build: bool) -> Option<OsString> {
        let get = |k: &str| {
            assert_eq!(k, "AGENT_OFFICE_TEST_OPENER");
            value.map(OsString::from)
        };
        opener(get, test_hooks, debug_build)
    }

    #[test]
    fn test_hooks_without_opener_start_nothing() {
        // The choice comes first: only with no program is it safe to launch.
        for unset in [None, Some("")] {
            assert_eq!(chosen(unset, true, true), None, "{unset:?}");
        }
        let refused = launch_with(None, "http://127.0.0.1:1/").unwrap_err();
        assert_eq!(
            refused.to_string(),
            "test hooks are on and no test opener is set"
        );
    }

    #[test]
    fn opener_is_the_stand_in_or_the_real_one() {
        let real = Some(OsString::from(OSASCRIPT));
        let stand_in = Some(OsString::from("/t/opener"));
        assert_eq!(chosen(Some("/t/opener"), true, true), stand_in);
        assert_eq!(chosen(Some("/t/opener"), false, true), stand_in);
        assert_eq!(chosen(None, false, true), real);
        // A release build reads nothing.
        assert_eq!(chosen(Some("/t/opener"), true, false), real);
    }
}
