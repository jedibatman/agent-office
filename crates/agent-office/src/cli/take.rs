//! `agent-office take`: claim the session's held answers, print them, then
//! ack them.
//!
//! The order is claim, print, flush, ack. If the answers can't be written
//! (stdout closed, say), they are released and stay Held, so an answer is
//! never lost: at worst a reader that saw part of the output sees it again.
//! While the write is blocked the claims are renewed every 10 s, well
//! inside the 30 s lease.

use std::io::Write;
use std::time::Duration;

use ao_core::Claimed;
use ao_core::model::{AnswerId, AnswerKind, PageId};
use clap::Args;
use serde::Serialize;
use serde_json::{Value, json};

use super::client::Client;
use super::{CliError, SessionArg};

/// How often claims are renewed while the output is still being written.
pub const RENEW_EVERY: Duration = Duration::from_secs(10);

#[derive(Args)]
pub struct TakeArgs {
    /// The most answers to take at once.
    #[arg(long, default_value_t = 8, value_name = "N",
          value_parser = clap::value_parser!(u32).range(1..))]
    max: u32,
    #[command(flatten)]
    session: SessionArg,
}

/// One printed answer. The claim token is never printed.
#[derive(Serialize)]
struct Line<'a> {
    id: &'a AnswerId,
    page: &'a PageId,
    version: u32,
    kind: AnswerKind,
    data: &'a Value,
    anchor: &'a Option<Value>,
    made_ms: i64,
    by_person: bool,
}

impl<'a> From<&'a Claimed> for Line<'a> {
    fn from(c: &'a Claimed) -> Self {
        Line {
            id: &c.id,
            page: &c.page,
            version: c.version,
            kind: c.kind,
            data: &c.data,
            anchor: &c.anchor,
            made_ms: c.made_ms,
            by_person: c.made_by_person,
        }
    }
}

pub async fn run(args: TakeArgs, client: &Client) -> Result<(), CliError> {
    let session = args.session.resolve()?;
    let reply = client
        .post(
            "/answers/claim",
            &json!({"session": session, "max": args.max}),
        )
        .await?;
    let claimed: Vec<Claimed> = serde_json::from_value(reply["answers"].clone())
        .map_err(|_| CliError::Service(json!({"code": "unexpected_reply"})))?;
    if claimed.is_empty() {
        return Ok(());
    }
    let items = json!({
        "items": claimed.iter().map(|c| json!({"id": c.id, "token": c.token})).collect::<Vec<_>>(),
    });

    let mut out = Vec::new();
    for c in &claimed {
        serde_json::to_writer(&mut out, &Line::from(c))
            .map_err(|e| CliError::Output(e.to_string()))?;
        out.push(b'\n');
    }
    if let Err(e) = write_while_renewing(client, &items, out).await {
        // Best effort: if the release fails too, the leases run out and the
        // answers are Held again.
        let _ = client.post("/answers/release", &items).await;
        return Err(e);
    }

    let acked = client.post("/answers/ack", &items).await?;
    // A lease lost before the ack: the answer was printed but is Held (or
    // someone else's) again, so it may be delivered twice, never lost.
    if let Some(lost) = acked["lost"].as_array().filter(|l| !l.is_empty()) {
        eprintln!("{}", json!({"code": "lease_lost", "lost": lost}));
    }
    Ok(())
}

/// Writes and flushes `out` on a blocking thread, renewing the claims every
/// 10 s until the write finishes.
async fn write_while_renewing(
    client: &Client,
    items: &Value,
    out: Vec<u8>,
) -> Result<(), CliError> {
    let mut write = tokio::task::spawn_blocking(move || {
        let mut stdout = std::io::stdout().lock();
        stdout.write_all(&out).and_then(|()| stdout.flush())
    });
    let mut renew =
        tokio::time::interval_at(tokio::time::Instant::now() + RENEW_EVERY, RENEW_EVERY);
    loop {
        tokio::select! {
            done = &mut write => {
                return match done {
                    Ok(Ok(())) => Ok(()),
                    Ok(Err(e)) => Err(CliError::Output(e.to_string())),
                    Err(e) => Err(CliError::Output(e.to_string())),
                };
            }
            _ = renew.tick() => {
                // A failed renew is left to the ack, which reports any lost lease.
                let _ = client.post("/answers/renew", items).await;
            }
        }
    }
}
