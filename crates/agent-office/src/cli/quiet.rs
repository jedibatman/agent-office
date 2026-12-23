//! `agent-office quiet-sessions`: the sessions that need a wait and have
//! none running, each with the message that asks it to start one. It only
//! lists them; the session that runs it sends the messages.
//!
//! It reads the list twice and prints what both reads hold, because a
//! service restart drops every wait for a moment
//! (add-session-reconnect D6).

use std::collections::HashSet;
use std::time::Duration;

use ao_core::model::{QuietSession, SessionId};
use serde_json::json;

use super::client::Client;
use super::{CliError, emit};
use crate::host;

/// The pause between the two reads. A `wait` retries at most 1 s apart, so
/// one that lost its connection is back by the second.
pub const RECHECK: Duration = Duration::from_secs(5);

pub async fn run(client: &Client) -> Result<(), CliError> {
    let own = host::session_from_env();
    let first: HashSet<SessionId> = read(client)
        .await?
        .into_iter()
        .map(|s| s.id)
        .filter(|id| Some(id.as_str()) != own.as_deref())
        .collect();
    if first.is_empty() {
        return Ok(());
    }
    tokio::time::sleep(recheck()).await;
    for session in read(client).await? {
        if first.contains(&session.id) {
            print(&session)?;
        }
    }
    Ok(())
}

/// The pause: 5 s, or `AGENT_OFFICE_RECHECK_MS` in tests.
fn recheck() -> Duration {
    std::env::var("AGENT_OFFICE_RECHECK_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map_or(RECHECK, Duration::from_millis)
}

/// `GET /quiet-sessions`.
async fn read(client: &Client) -> Result<Vec<QuietSession>, CliError> {
    let mut reply = client.get("/quiet-sessions").await?;
    serde_json::from_value(reply["sessions"].take())
        .map_err(|_| CliError::Service(json!({"code": "unexpected_reply"})))
}

/// One line: the session, and either where to send its message or why it
/// can't be sent one.
fn print(session: &QuietSession) -> Result<(), CliError> {
    let address = session.host_ref.as_deref().and_then(host::message_address);
    let (send_to, reason) = match address {
        None => (None, Some("no_address")),
        // The address now leads to the later session's conversation.
        Some(_) if session.ref_moved_on => (None, Some("moved_on")),
        address => (address, None),
    };
    let message = send_to
        .is_some()
        .then(|| host::reconnect_message(session.id.as_str()));
    emit(&json!({
        "id": session.id,
        "label": session.label,
        "turn": session.turn,
        "last_hook_ms": session.last_hook_ms,
        "held": session.held,
        "pages": session.pages,
        "send_to": send_to,
        "message": message,
        "reason": reason,
    }))
}
