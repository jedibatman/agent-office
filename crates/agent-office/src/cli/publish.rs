//! `agent-office publish`: publish a page, or a new version of one.

use ao_core::model::PageType;
use clap::Args;
use clap::builder::{PossibleValuesParser, TypedValueParser};
use serde_json::json;

use super::client::Client;
use super::{CliError, SessionArg, config_dir, emit, folder, read_json};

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

pub async fn run(args: PublishArgs, client: &Client) -> Result<(), CliError> {
    let session = args.session.resolve()?;
    let folder = folder()?;
    let config_dir = config_dir()?;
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
        "session": session,
        "folder": folder,
        "config_dir": config_dir,
    });
    if let Some(state) = state {
        body["state"] = state;
    }
    let reply = client.post("/pages", &body).await?;
    emit(&json!({
        "id": reply["id"],
        "version": reply["version"],
        "took_over_from": reply["took_over_from"],
    }))
}
