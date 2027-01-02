//! `agent-office reply`: answer a person's message or comment, in its
//! thread.
//!
//! A reply is not an answer: nothing is held for anyone. Only the page id,
//! the session and the text's encoding are checked here; the service holds
//! every other rule.

use std::io::Read;

use ao_core::model::PageId;
use clap::Args;
use serde_json::json;

use super::client::Client;
use super::{CliError, SessionArg, emit};

#[derive(Args)]
pub struct ReplyArgs {
    /// The page id: 1 to 64 of a-z, 0-9 and '-'.
    page: String,
    /// The id of the message or comment replied to, as `take` printed it.
    #[arg(long, value_name = "ANSWER_ID")]
    to: String,
    /// The reply as UTF-8 text: a file, or '-' for stdin. Line breaks at
    /// the end are dropped.
    #[arg(long, value_name = "FILE|-")]
    text: String,
    /// Makes the reply repeatable; defaults to a new ULID.
    #[arg(long)]
    client_id: Option<String>,
    #[command(flatten)]
    session: SessionArg,
}

pub async fn run(args: ReplyArgs, client: &Client) -> Result<(), CliError> {
    // Not echoed: it may hold anything, a line break included.
    let page = PageId::parse(&args.page)
        .map_err(|_| CliError::Usage("invalid page id: use 1 to 64 of a-z, 0-9 and '-'".into()))?;
    let session = args.session.resolve(client).await?.session;
    let text = read_text(&args.text)?;
    let client_id = args
        .client_id
        .unwrap_or_else(|| ulid::Ulid::generate().to_string());
    let body = json!({
        "session": session,
        "to": args.to,
        "client_id": client_id,
        "text": text,
    });
    let reply = client
        .post(&format!("/pages/{}/replies", page.as_str()), &body)
        .await?;
    emit(&json!({"id": reply["id"], "thread": reply["thread"]}))
}

/// Reads the reply from a file, or from stdin for `-`, as UTF-8, and drops
/// every `\n` and `\r` at its end (a heredoc ends with one). Nothing else
/// changes: leading text, inner line breaks and spaces before the final
/// breaks stay.
fn read_text(source: &str) -> Result<String, CliError> {
    let bytes = if source == "-" {
        let mut bytes = Vec::new();
        std::io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|e| CliError::Usage(format!("--text: can't read stdin: {e}")))?;
        bytes
    } else {
        std::fs::read(source)
            .map_err(|e| CliError::Usage(format!("--text: can't read {source}: {e}")))?
    };
    let text =
        String::from_utf8(bytes).map_err(|_| CliError::Usage("--text: not UTF-8 text".into()))?;
    Ok(text.trim_end_matches(['\n', '\r']).to_owned())
}
