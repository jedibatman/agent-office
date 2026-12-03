//! `agent-office open [<page-id>]`: open the browser UI, paired.
//!
//! Asks the service for a one-use pairing code over the socket and opens
//! `http://127.0.0.1:<port>/[pages/<id>]#pair=<code>` in the default
//! browser. The URL goes to `osascript` on its stdin, never as an argument,
//! so the code shows up in no process listing. Neither the URL nor the
//! code is ever written to stdout or stderr, except by `--print`, which
//! exists in debug builds only.

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use clap::Args;
use serde_json::json;

use super::client::Client;
use super::{CliError, emit};
use crate::paths::{self, ServiceInfo};

/// The launcher: AppleScript's `open location` opens a URL in the default
/// browser.
const OSASCRIPT: &str = "/usr/bin/osascript";

/// How long the launcher may run. Generous, since `osascript` can wait on a
/// browser's cold start.
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(30);

/// How often a running launcher is checked on.
const LAUNCH_POLL: Duration = Duration::from_millis(20);

#[derive(Args)]
pub struct OpenArgs {
    /// The page to open; the page list if left out.
    page_id: Option<String>,
    /// Print the URL instead of opening it (debug builds only).
    #[cfg(debug_assertions)]
    #[arg(long)]
    print: bool,
}

pub async fn run(args: OpenArgs, client: &Client, home: &Path) -> Result<(), CliError> {
    if let Some(id) = &args.page_id
        && !is_page_id(id)
    {
        // Not echoed: it may hold anything, a line break included.
        return Err(CliError::Usage(
            "invalid page id: use 1 to 64 of a-z, 0-9 and '-'".into(),
        ));
    }
    let port = service_port(home)?;
    let reply = client.post("/pair-codes", &json!({})).await?;
    let code = reply["code"]
        .as_str()
        .ok_or_else(|| CliError::Service(json!({"code": "unexpected_reply"})))?;
    let url = match &args.page_id {
        Some(id) => format!("http://127.0.0.1:{port}/pages/{id}#pair={code}"),
        None => format!("http://127.0.0.1:{port}/#pair={code}"),
    };
    #[cfg(debug_assertions)]
    if args.print {
        return emit(&json!({ "url": url }));
    }
    launch(&url)?;
    emit(&json!({"opened": true}))
}

/// `[a-z0-9-]{1,64}`.
fn is_page_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `^[A-Za-z0-9:/.#=_-]+$`: nothing that could end or escape the
/// AppleScript string the URL is placed in.
fn is_safe_url(url: &str) -> bool {
    !url.is_empty()
        && url
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":/.#=_-".contains(&b))
}

/// The bound port, from `service.json`. Without it the service can't be
/// reached in a browser, so a missing or unreadable file is exit 4.
fn service_port(home: &Path) -> Result<u16, CliError> {
    let bytes = std::fs::read(paths::service_json_path(home))
        .map_err(|e| CliError::Unreachable(format!("service.json can't be read: {e}")))?;
    let info: ServiceInfo = serde_json::from_slice(&bytes)
        .map_err(|_| CliError::Unreachable("service.json is malformed".into()))?;
    Ok(info.port)
}

/// `/usr/bin/osascript`, or in debug builds `AGENT_OFFICE_TEST_OPENER` when
/// set, so tests never open a real browser.
fn launcher() -> OsString {
    #[cfg(debug_assertions)]
    if let Some(opener) = std::env::var_os("AGENT_OFFICE_TEST_OPENER").filter(|o| !o.is_empty()) {
        return opener;
    }
    OsString::from(OSASCRIPT)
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

/// Runs `<launcher> -` with `open location "<url>"` on its stdin and waits
/// for it, killing it at the deadline. Its stdout and stderr are discarded,
/// since an error message could quote the script, and so the code.
fn launch(url: &str) -> Result<(), CliError> {
    if !is_safe_url(url) {
        return Err(launch_failed("the URL has characters that aren't allowed"));
    }
    let mut child = Command::new(launcher())
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| launch_failed(&format!("the launcher can't be started: {e}")))?;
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
                return Err(launch_failed("the launcher timed out"));
            }
            Err(e) => {
                return Err(launch_failed(&format!(
                    "the launcher can't be waited for: {e}"
                )));
            }
        }
    };
    if status.success() {
        Ok(())
    } else {
        Err(launch_failed(&format!("the launcher failed ({status})")))
    }
}

fn launch_failed(detail: &str) -> CliError {
    CliError::Launch(detail.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ids() {
        assert!(is_page_id("plan-1"));
        assert!(is_page_id(&"a".repeat(64)));
        for bad in ["", "Plan", "a_b", "a b", "a/b", "é"] {
            assert!(!is_page_id(bad), "{bad}");
        }
        assert!(!is_page_id(&"a".repeat(65)));
    }

    #[test]
    fn safe_urls() {
        assert!(is_safe_url(
            "http://127.0.0.1:4790/pages/plan-1#pair=Ab-_09"
        ));
        for bad in ["", "a\"b", "a\\b", "a b", "a\nb", "a?b", "a&b"] {
            assert!(!is_safe_url(bad), "{bad:?}");
        }
    }
}
