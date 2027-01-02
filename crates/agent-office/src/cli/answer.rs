//! `agent-office answer` (submit to a page) and `agent-office answers`
//! (the session's held answers).

use ao_core::model::AnswerKind;
use clap::Args;
use clap::builder::{PossibleValuesParser, TypedValueParser};
use serde_json::json;

use super::client::Client;
use super::{CliError, SessionArg, emit, read_json};

#[derive(Args)]
pub struct AnswerArgs {
    /// The page id.
    page: String,
    /// The page version answered.
    #[arg(long, value_name = "N")]
    version: u32,
    #[arg(long, default_value = "answer", value_parser = kind_parser())]
    kind: AnswerKind,
    /// The payload as JSON: a file, or '-' for stdin.
    #[arg(long, value_name = "FILE|-")]
    data: String,
    /// A comment's anchor as JSON: a file, or '-' for stdin. `{item, quote}`
    /// for a whole item, `{item, part, start, end, quote}` for words in it,
    /// or `{start, end, quote}` for words in a report's body.
    #[arg(long, value_name = "FILE|-")]
    anchor: Option<String>,
    /// Makes the submit repeatable; defaults to a new ULID.
    #[arg(long)]
    client_id: Option<String>,
}

fn kind_parser() -> impl TypedValueParser<Value = AnswerKind> {
    PossibleValuesParser::new(AnswerKind::ALL.iter().map(|k| k.as_str()))
        .map(|s| s.parse::<AnswerKind>().expect("a listed kind parses"))
}

pub async fn run(args: AnswerArgs, client: &Client) -> Result<(), CliError> {
    if args.data == "-" && args.anchor.as_deref() == Some("-") {
        return Err(CliError::Usage(
            "only one of --data and --anchor can read stdin".into(),
        ));
    }
    let data = read_json(&args.data, "--data")?;
    let anchor = args
        .anchor
        .as_deref()
        .map(|a| read_json(a, "--anchor"))
        .transpose()?;
    let client_id = args
        .client_id
        .unwrap_or_else(|| ulid::Ulid::generate().to_string());
    // The socket route never records a person-made answer.
    let mut body = json!({
        "page": args.page,
        "version": args.version,
        "kind": args.kind,
        "client_id": client_id,
        "data": data,
    });
    if let Some(anchor) = anchor {
        body["anchor"] = anchor;
    }
    let reply = client.post("/answers", &body).await?;
    emit(&json!({"id": reply["id"]}))
}

#[derive(Args)]
pub struct AnswersArgs {
    #[command(flatten)]
    session: SessionArg,
}

pub async fn run_answers(args: AnswersArgs, client: &Client) -> Result<(), CliError> {
    let session = args.session.resolve(client).await?.session;
    let summary = held(client, &session).await?;
    emit(&json!({
        "count": summary["count"],
        "pages": summary["pages"],
        "rewriting": summary["rewriting"],
    }))
}

/// `GET /answers/held` for `session`: `{count, pages, rewriting}`.
pub async fn held(client: &Client, session: &str) -> Result<serde_json::Value, CliError> {
    let query = serde_urlencoded::to_string([("session", session)])
        .map_err(|e| CliError::Usage(e.to_string()))?;
    client.get(&format!("/answers/held?{query}")).await
}
