//! `agent-office wait`: block until the session has held answers, without
//! claiming any.
//!
//! It is driven by the `/events` stream, never by polling. It subscribes
//! first, then reads the held count once. After that it reads the count
//! again only when an event says one of this session's answers became Held,
//! or when the service sends `Resync` (this subscriber fell behind). If the
//! stream drops, it reconnects (re-reading the socket token, which changes
//! on every start) for up to 30 s, reads the count again and carries on.
//! Every subscription names the session, so the service counts this as a
//! connected wait for it while it listens.

use std::cell::Cell;
use std::time::Duration;

use clap::Args;
use serde_json::{Value, json};
use tokio::time::Instant;

use super::answer::held;
use super::client::{Client, Events};
use super::{CliError, SessionArg, emit};
use crate::host;

/// How long to keep trying to reconnect after the stream drops.
pub const RECONNECT_WINDOW: Duration = Duration::from_secs(30);
/// The longest pause between reconnect attempts.
const MAX_PAUSE: Duration = Duration::from_secs(1);

#[derive(Args)]
pub struct WaitArgs {
    // The help names how the host marks a session nobody attends.
    #[arg(long, value_name = "SECS", help = host::wait_timeout_help())]
    timeout: Option<u64>,
    #[command(flatten)]
    session: SessionArg,
}

pub async fn run(args: WaitArgs, client: &Client) -> Result<(), CliError> {
    let caller = args.session.resolve(client).await?;
    // Where a wait with no end would do harm or nothing at all, the host
    // refuses it; a bounded one is still allowed.
    if args.timeout.is_none()
        && let Some((code, detail)) = caller.host.wait_refusal()
    {
        return Err(CliError::Refused(json!({"code": code, "detail": detail})));
    }
    let session = caller.session;
    // The held count last read on a live connection; `None` before the
    // first read and while reconnecting, when no count is current.
    let current = Cell::new(None);
    let watch = watch(client, &session, reconnect_window(), &current);
    let line = match args.timeout {
        Some(secs) => match tokio::time::timeout(Duration::from_secs(secs), watch).await {
            Ok(result) => result?,
            Err(_) => match current.get() {
                Some(held) => json!({"held": held, "timed_out": true}),
                None => json!({"timed_out": true}),
            },
        },
        None => watch.await?,
    };
    emit(&line)
}

/// The reconnect window: 30 s, or `AGENT_OFFICE_RECONNECT_MS` in tests.
fn reconnect_window() -> Duration {
    std::env::var("AGENT_OFFICE_RECONNECT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map_or(RECONNECT_WINDOW, Duration::from_millis)
}

/// Returns `{"held": n}` once the session has held answers.
///
/// `lost_since` marks when the connection was last lost. It is cleared only
/// by a successful held read, so a service that keeps accepting `/events`
/// but never answers the read still ends the wait (exit 4) once the window
/// has passed.
async fn watch(
    client: &Client,
    session: &str,
    window: Duration,
    current: &Cell<Option<u64>>,
) -> Result<Value, CliError> {
    // A 401 that persists after the client's retry means the token file
    // doesn't match the running service: unreachable, as at any start.
    let mut events = client.events_for(session).await.map_err(|e| match e {
        CliError::Refused(v) if v["code"] == "unauthorized" => {
            CliError::Unreachable("the service refused the socket token (401) twice".into())
        }
        e => e,
    })?;
    let mut lost_since: Option<Instant> = None;
    loop {
        match held_or_lost(client, session, &mut events, &mut lost_since, current).await? {
            Some(count) => return Ok(json!({"held": count})),
            None => {
                current.set(None);
                let deadline = *lost_since.get_or_insert_with(Instant::now) + window;
                events = reconnect(client, session, deadline, window).await?;
            }
        }
    }
}

/// With the subscription live: reads the held count, and if it's zero,
/// listens until an event may have changed it, then reads it again.
/// `None` means the connection to the service was lost.
async fn held_or_lost(
    client: &Client,
    session: &str,
    events: &mut Events,
    lost_since: &mut Option<Instant>,
    current: &Cell<Option<u64>>,
) -> Result<Option<u64>, CliError> {
    loop {
        match held(client, session).await {
            Ok(summary) => match summary["count"].as_u64() {
                Some(count) if count > 0 => return Ok(Some(count)),
                Some(count) => {
                    *lost_since = None;
                    current.set(Some(count));
                }
                None => {
                    return Err(CliError::Service(json!({"code": "unexpected_reply"})));
                }
            },
            // A 401 here means the service restarted between reading the
            // token and connecting.
            Err(CliError::Unreachable(_)) => return Ok(None),
            Err(CliError::Refused(v)) if v["code"] == "unauthorized" => return Ok(None),
            Err(e) => return Err(e),
        }
        loop {
            let Some(data) = events.next().await else {
                return Ok(None);
            };
            if may_add_held(&data, session) {
                break;
            }
        }
    }
}

/// Whether an event may mean this session now has held answers: one of
/// its answers became Held, or the subscriber missed events (`Resync`).
fn may_add_held(data: &str, session: &str) -> bool {
    let Ok(envelope) = serde_json::from_str::<Value>(data) else {
        return true;
    };
    let event = &envelope["event"];
    match event["type"].as_str() {
        Some("answer_changed") => event["session"] == session && event["status"] == "held",
        Some("resync") => true,
        _ => false,
    }
}

/// Reopens `/events` after the connection was lost, until `deadline`. Each
/// attempt reads the token file afresh; a 401 is retried, since the token
/// may have been read just before the new service replaced it.
async fn reconnect(
    client: &Client,
    session: &str,
    deadline: Instant,
    window: Duration,
) -> Result<Events, CliError> {
    let mut pause = Duration::from_millis(100);
    loop {
        // Checked before each attempt, so an outage that started earlier
        // ends the wait even if `/events` itself opens again.
        let now = Instant::now();
        if now >= deadline {
            return Err(CliError::Unreachable(format!(
                "the service did not come back within {} s",
                window.as_secs_f64()
            )));
        }
        match client.events_for(session).await {
            Ok(events) => return Ok(events),
            Err(CliError::Unreachable(_)) => {}
            Err(CliError::Refused(v)) if v["code"] == "unauthorized" => {}
            Err(e) => return Err(e),
        }
        let now = Instant::now();
        if now >= deadline {
            continue;
        }
        tokio::time::sleep(pause.min(deadline - now)).await;
        pause = (pause * 2).min(MAX_PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listening_event_adds_no_held_answer() {
        let envelope = |event: Value| json!({"boot": "b", "seq": 1, "event": event}).to_string();
        let listening = envelope(json!({"type": "listening_changed", "session": "s1"}));
        assert!(!may_add_held(&listening, "s1"));
        // The same envelope with a held answer of the session does.
        let held = envelope(json!({"type": "answer_changed", "session": "s1", "status": "held"}));
        assert!(may_add_held(&held, "s1"));
    }
}
