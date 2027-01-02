//! `agent-office take`: claim the session's held answers, print them, then
//! ack them. The same claim, write, ack sequence ([`claim_write_ack`])
//! delivers answers through the agent host's integration hook.
//!
//! The order is claim, print, flush, ack. If the answers can't be written
//! (stdout closed, say), they are released and stay Held, so an answer is
//! never lost: at worst a reader that saw part of the output sees it again.
//! In a host that shows only so much of a command's output, `take` prints
//! only whole answers that fit, unless its output is a file: an answer cut
//! short would count as taken. The rest stay Held.
//!
//! While the write is blocked the claims are renewed every 10 s, well
//! inside the 30 s lease.

use std::cell::Cell;
use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use std::time::Duration;

use ao_core::Claimed;
use ao_core::model::{AnswerId, AnswerKind, PageId};
use clap::Args;
use serde::Serialize;
use serde_json::{Value, json};

use super::client::Client;
use super::{CliError, SessionArg, warn};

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
    let caller = args.session.resolve(client).await?;
    let limit = caller.host.take_limit().filter(|_| !stdout_is_a_file());
    let too_long = Cell::new(None);
    let delivered = claim_write_ack(
        client,
        &caller.session,
        args.max as usize,
        |claimed| {
            let (rendered, stopped_at) = render_lines(claimed, limit);
            too_long.set(stopped_at);
            rendered
        },
        std::io::stdout(),
    )
    .await?;
    let (Some(limit), Some(bytes)) = (limit, too_long.get()) else {
        return Ok(());
    };
    // Left out answers were given back, or, if that failed, come back when
    // their leases end.
    let (state, again) = match delivered.release_failed {
        false => ("still held", ""),
        true => ("held again within 30 s", " then"),
    };
    if delivered.taken.is_empty() {
        let mut take = caller.host.hook_profile().take.to_owned();
        if args.session.session.is_some() {
            take = format!("{take} --session {}", caller.session);
        }
        return Err(CliError::Refused(json!({
            "code": "answer_too_long",
            "detail": format!(
                "nothing was taken, and every answer is {state}: the first is {bytes} bytes, and \
                 output past {limit} may be cut. Write it to a file{again} with \
                 `f=$(mktemp) && {take} > \"$f\" && echo \"$f\"`, and read that file in parts."
            ),
        })));
    }
    let detail = format!(
        "{} answer(s) left out and {state}, since output past {limit} bytes may be cut. Run the \
         same command again{again}.",
        delivered.left_out
    );
    warn(&json!({"code": "more_held", "detail": detail}).to_string());
    Ok(())
}

/// Whether stdout is a regular file, which holds everything written to it.
fn stdout_is_a_file() -> bool {
    let file = std::io::stdout()
        .as_fd()
        .try_clone_to_owned()
        .map(File::from);
    file.and_then(|f| f.metadata()).is_ok_and(|m| m.is_file())
}

/// `take`'s output: the claimed answers, one JSON line each, from the first
/// up to the one that would pass `limit` bytes, whose length is returned
/// too. An answer that isn't printed, or can't be, is left out, so it is
/// released, never acked.
fn render_lines(claimed: &[Claimed], limit: Option<usize>) -> (Rendered, Option<usize>) {
    let mut bytes = Vec::new();
    let mut included = Vec::new();
    let mut stopped_at = None;
    for c in claimed {
        let Some(mut line) = answer_line(c) else {
            continue;
        };
        line.push('\n');
        if limit.is_some_and(|limit| bytes.len() + line.len() > limit) {
            stopped_at = Some(line.len());
            break;
        }
        bytes.extend(line.into_bytes());
        included.push(c.id);
    }
    (Rendered { bytes, included }, stopped_at)
}

/// One answer as the JSON line `take` prints, without the line end; `None`
/// if it can't be serialized.
pub fn answer_line(c: &Claimed) -> Option<String> {
    serde_json::to_string(&Line::from(c)).ok()
}

/// What a renderer makes of the claimed answers: the bytes to write, and
/// the answers those bytes show. Claimed answers left out are released
/// before the write.
pub struct Rendered {
    pub bytes: Vec<u8>,
    pub included: Vec<AnswerId>,
}

/// The answers written by [`claim_write_ack`], and whether their ack
/// failed (they may then be delivered again, never lost).
pub struct Delivered {
    pub taken: Vec<AnswerId>,
    pub ack_failed: bool,
    /// How many claimed answers the renderer left out.
    pub left_out: usize,
    /// Whether giving those back failed: they are Held again only when their
    /// leases end.
    pub release_failed: bool,
}

/// Claims up to `max` of the session's held answers, renders them, writes
/// and flushes the result to `out`, and only then acks.
///
/// If nothing is held, `render` is not called and nothing is written.
/// Answers the renderer leaves out are released before the write. If the
/// write fails, the included answers are released too and the error is
/// returned. Once the write has succeeded the call succeeds whatever the
/// ack does: a failed ack is reported on stderr and in `ack_failed`.
pub async fn claim_write_ack<W: Write + Send + 'static>(
    client: &Client,
    session: &str,
    max: usize,
    render: impl FnOnce(&[Claimed]) -> Rendered,
    out: W,
) -> Result<Delivered, CliError> {
    let reply = client
        .post("/answers/claim", &json!({"session": session, "max": max}))
        .await?;
    let claimed: Vec<Claimed> = serde_json::from_value(reply["answers"].clone())
        .map_err(|_| CliError::Service(json!({"code": "unexpected_reply"})))?;
    if claimed.is_empty() {
        return Ok(Delivered {
            taken: Vec::new(),
            ack_failed: false,
            left_out: 0,
            release_failed: false,
        });
    }
    let rendered = render(&claimed);
    let (included, left_out): (Vec<&Claimed>, Vec<&Claimed>) = claimed
        .iter()
        .partition(|c| rendered.included.contains(&c.id));
    // Best effort: if the release fails, the leases run out and the answers
    // are Held again.
    let release_failed = !left_out.is_empty()
        && client
            .post("/answers/release", &items(&left_out))
            .await
            .is_err();
    let left_out = left_out.len();
    let items = items(&included);

    if let Err(e) = write_while_renewing(client, &items, out, rendered.bytes).await {
        // Best effort, as above.
        let _ = client.post("/answers/release", &items).await;
        return Err(e);
    }

    // The answers are written, so from here on this succeeds whatever
    // happens: a non-zero exit could make a hook drop lines it should keep.
    // An answer whose ack fails is Held again once its lease ends (or is
    // already someone else's), so it may be delivered twice, never lost.
    let taken: Vec<AnswerId> = included.iter().map(|c| c.id).collect();
    if taken.is_empty() {
        return Ok(Delivered {
            taken,
            ack_failed: false,
            left_out,
            release_failed,
        });
    }
    let ack_failed = match client.post("/answers/ack", &items).await {
        Ok(acked) => match acked["lost"].as_array() {
            Some(lost) if !lost.is_empty() => {
                warn(&json!({"code": "lease_lost", "lost": lost}).to_string());
                true
            }
            Some(_) => false,
            None => {
                warn(
                    &json!({"code": "ack_failed", "detail": "the ack reply has no `lost` list"})
                        .to_string(),
                );
                true
            }
        },
        Err(e) => {
            warn(&json!({"code": "ack_failed", "detail": ack_detail(&e)}).to_string());
            true
        }
    };
    Ok(Delivered {
        taken,
        ack_failed,
        left_out,
        release_failed,
    })
}

/// The `{items: [{id, token}]}` body of a renew, ack or release.
fn items(claimed: &[&Claimed]) -> Value {
    json!({
        "items": claimed.iter().map(|c| json!({"id": c.id, "token": c.token})).collect::<Vec<_>>(),
    })
}

/// What went wrong with an ack, for `ack_failed`'s detail.
fn ack_detail(e: &CliError) -> String {
    match e {
        CliError::Refused(v) | CliError::Service(v) => v.to_string(),
        CliError::Unreachable(detail)
        | CliError::Usage(detail)
        | CliError::Output(detail)
        | CliError::Launch(detail) => detail.clone(),
        CliError::Update(e) => e.detail(),
    }
}

/// Writes and flushes `bytes` to `out` on a blocking thread, renewing the
/// claims every 10 s until the write finishes.
async fn write_while_renewing<W: Write + Send + 'static>(
    client: &Client,
    items: &Value,
    mut out: W,
    bytes: Vec<u8>,
) -> Result<(), CliError> {
    let mut write =
        tokio::task::spawn_blocking(move || out.write_all(&bytes).and_then(|()| out.flush()));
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
