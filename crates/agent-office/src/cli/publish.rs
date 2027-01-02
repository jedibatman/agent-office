//! `agent-office publish`: publish a page, or a new version of one, and
//! print its link.

use std::path::Path;

use ao_core::model::PageType;
use clap::Args;
use clap::builder::{PossibleValuesParser, TypedValueParser};
use serde_json::json;

use super::client::{Client, segment};
use super::{Caller, CliError, SessionArg, emit, folder, read_json, service_port, warn};
use crate::host;

#[derive(Args)]
pub struct PublishArgs {
    /// The page id: 1 to 64 of a-z, 0-9 and '-'.
    #[arg(long)]
    id: String,
    /// The page type.
    #[arg(long = "type", value_parser = page_type_parser())]
    page_type: PageType,
    #[arg(long)]
    title: String,
    /// The version data as JSON: a file, or '-' for stdin.
    #[arg(long, value_name = "FILE|-")]
    data: String,
    /// The initial state as JSON, used only when the page is created.
    #[arg(long, value_name = "FILE|-")]
    state: Option<String>,
    /// Refuse with `exists` if the page already exists.
    #[arg(long)]
    create_only: bool,
    /// Ask for this version to be reopened unattended once it's answered; a
    /// publish without it withdraws the request.
    #[arg(long)]
    request_unattended: bool,
    #[command(flatten)]
    session: SessionArg,
}

/// Accepts the page types and lists them when given anything else.
pub fn page_type_parser() -> impl TypedValueParser<Value = PageType> {
    PossibleValuesParser::new(PageType::ALL.iter().map(|t| t.as_str()))
        .map(|s| s.parse::<PageType>().expect("a listed page type parses"))
}

pub async fn run(args: PublishArgs, client: &Client, home: &Path) -> Result<(), CliError> {
    let caller = args.session.resolve(client).await?;
    if args.request_unattended && !caller.host.can_resume() {
        return Err(CliError::Usage(format!(
            "--request-unattended: agent-office can't reopen a {} session unattended",
            caller.host.id()
        )));
    }
    let folder = folder()?;
    let records_dir = caller.host.records_dir()?;
    if args.data == "-" && args.state.as_deref() == Some("-") {
        return Err(CliError::Usage(
            "only one of --data and --state can read stdin".into(),
        ));
    }
    let data = read_json(&args.data, "--data")?;
    let state = args
        .state
        .as_deref()
        .map(|s| read_json(s, "--state"))
        .transpose()?;
    let mut body = json!({
        "id": args.id,
        "page_type": args.page_type,
        "title": args.title,
        "data": data,
        "create_only": args.create_only,
        "unattended_requested": args.request_unattended,
        "session": caller.session,
        "folder": folder,
        "records_dir": records_dir,
    });
    // Named only when the service would take a request without one for
    // another host's.
    if caller.host.id() != host::default_id().as_str() {
        body["host"] = json!(caller.host.id());
    }
    if let Some(state) = state {
        body["state"] = state;
    }
    let reply = client.post("/pages", &body).await?;
    // Read only now that the service has answered. The page exists by
    // then, so an unreadable `service.json` gives no link rather than a
    // failure that would invite a second publish. Never a pairing code.
    let url = service_port(home)
        .ok()
        .map(|port| format!("http://127.0.0.1:{port}/pages/{}", args.id));
    emit(&json!({
        "id": reply["id"],
        "version": reply["version"],
        "took_over_from": reply["took_over_from"],
        "changed_type_from": reply["changed_type_from"],
        "url": url,
    }))?;
    note_silent_hooks(&caller, client).await;
    Ok(())
}

/// Tells the agent when the session's hooks aren't running, in a host where
/// answers need them: they were never heard, or they were and this turn
/// reads idle, though the agent is publishing in it. The page is published
/// either way, so a read that fails says nothing.
async fn note_silent_hooks(caller: &Caller, client: &Client) {
    if caller.host.hooks_not_heard(false).is_none() {
        return;
    }
    let path = format!("/sessions/{}", segment(&caller.session));
    let Ok(status) = client.get(&path).await else {
        return;
    };
    let heard = !status["last_hook_ms"].is_null();
    if heard && status["turn"] != "idle" {
        return;
    }
    if let Some(detail) = caller.host.hooks_not_heard(heard) {
        warn(&json!({"code": "hooks_not_heard", "detail": detail}).to_string());
    }
}
