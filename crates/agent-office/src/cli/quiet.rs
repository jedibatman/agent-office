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
use serde_json::{Value, json};

use super::client::Client;
use super::{CliError, emit};
use crate::host::{self, HostTools};

/// The pause between the two reads. A `wait` retries at most 1 s apart, so
/// one that lost its connection is back by the second.
pub const RECHECK: Duration = Duration::from_secs(5);

pub async fn run(client: &Client) -> Result<(), CliError> {
    let own: Vec<String> = host::tools()
        .iter()
        .filter_map(|host| host.session_from_env())
        .collect();
    let first: HashSet<SessionId> = read(client)
        .await?
        .into_iter()
        .map(|s| s.id)
        .filter(|id| !own.iter().any(|own| own == id.as_str()))
        .collect();
    if first.is_empty() {
        return Ok(());
    }
    tokio::time::sleep(recheck()).await;
    for session in read(client).await? {
        if first.contains(&session.id) {
            emit(&line(host::tools(), &session))?;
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
/// can't be sent one. Its own host among `tools` gives the address and the
/// message.
fn line(tools: &[&dyn HostTools], session: &QuietSession) -> Value {
    // A service from before sessions had a host names none.
    let id = session.host.clone().unwrap_or_else(host::default_id);
    let host = host::find_tools(tools, &id);
    let address = host
        .zip(session.host_ref.as_deref())
        .and_then(|(host, host_ref)| host.message_address(host_ref));
    let (send_to, reason) = match address {
        None => (None, Some("no_address")),
        // The address now leads to the later session's conversation.
        Some(_) if session.ref_moved_on => (None, Some("moved_on")),
        address => (address, None),
    };
    let message = host
        .filter(|_| send_to.is_some())
        .map(|host| host.reconnect_message(session.id.as_str()));
    json!({
        "id": session.id,
        "label": session.label,
        "turn": session.turn,
        "last_hook_ms": session.last_hook_ms,
        "held": session.held,
        "pages": session.pages,
        "send_to": send_to,
        "message": message,
        "reason": reason,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ao_core::model::HostId;
    use ao_core::sessions::Turn;

    use super::*;
    use crate::host::fake::{DEFAULT, FakeTools};

    fn session(host: Option<&str>) -> QuietSession {
        QuietSession {
            id: SessionId("s1".into()),
            label: "project".into(),
            turn: Turn::Idle,
            last_hook_ms: Some(1),
            held: 0,
            host: host.map(|id| HostId::parse(id).unwrap()),
            host_ref: Some("local_1".into()),
            pages: Vec::new(),
            ref_moved_on: false,
        }
    }

    #[test]
    fn quiet_session_line_uses_its_own_host() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let default = FakeTools::new(DEFAULT, &calls);
        let second = FakeTools::new("second", &calls);
        let mut silent = FakeTools::new("silent", &calls);
        silent.has_addresses = false;
        let tools: [&dyn HostTools; 3] = [&default, &second, &silent];

        let sent = |host: Option<&str>| {
            let line = line(&tools, &session(host));
            (
                line["send_to"].as_str().map(str::to_owned),
                line["message"].as_str().map(str::to_owned),
                line["reason"].as_str().map(str::to_owned),
            )
        };
        let by = |id: &str| {
            let (address, message) = (format!("{id}:local_1"), format!("{id} s1"));
            (Some(address), Some(message), None)
        };
        let none = (None, None, Some("no_address".to_owned()));
        assert_eq!(sent(Some("second")), by("second"));
        assert_eq!(sent(Some("silent")), none);
        // A host this build doesn't have is never taken for another.
        assert_eq!(sent(Some("gone")), none);
        // A service from before sessions had a host sends none.
        assert_eq!(sent(None), by(DEFAULT));
    }
}
