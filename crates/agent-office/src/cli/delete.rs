//! `agent-office delete`: delete one of the session's pages.
//!
//! The service refuses while the page has Held or Claimed answers, so a
//! delete from here never discards an answer: take them first.

use ao_core::model::PageId;
use clap::Args;
use hyper::Method;
use serde_json::json;

use super::client::Client;
use super::{CliError, SessionArg, emit};

#[derive(Args)]
pub struct DeleteArgs {
    /// The page id: 1 to 64 of a-z, 0-9 and '-'.
    id: String,
    /// Needed to delete a work page.
    #[arg(long)]
    force: bool,
    #[command(flatten)]
    session: SessionArg,
}

pub async fn run(args: DeleteArgs, client: &Client) -> Result<(), CliError> {
    // Not echoed: it may hold anything, a line break included.
    let id = PageId::parse(&args.id)
        .map_err(|_| CliError::Usage("invalid page id: use 1 to 64 of a-z, 0-9 and '-'".into()))?;
    let session = args.session.resolve(client).await?.session;
    let body = json!({"session": session, "force": args.force});
    let path = format!("/pages/{}", id.as_str());
    let reply = client.call(Method::DELETE, &path, Some(&body)).await?;
    emit(&json!({"id": reply["id"], "last_version": reply["last_version"]}))
}
