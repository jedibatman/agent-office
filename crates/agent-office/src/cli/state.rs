//! `agent-office state`: apply a JSON merge patch to a page's live state.

use clap::Args;
use hyper::Method;
use serde_json::json;

use super::client::{Client, segment};
use super::{CliError, emit, read_json};

#[derive(Args)]
pub struct StateArgs {
    /// The page id.
    id: String,
    /// The merge patch as JSON: a file, or '-' for stdin.
    #[arg(long, value_name = "FILE|-")]
    patch: String,
    /// Refuse with `revision_mismatch` unless this is the current revision.
    #[arg(long, value_name = "N")]
    if_revision: Option<u64>,
}

pub async fn run(args: StateArgs, client: &Client) -> Result<(), CliError> {
    let patch = read_json(&args.patch, "--patch")?;
    let mut path = format!("/pages/{}/state", segment(&args.id));
    if let Some(revision) = args.if_revision {
        path.push_str(&format!("?if_revision={revision}"));
    }
    let reply = client.call(Method::PATCH, &path, Some(&patch)).await?;
    emit(&json!({"revision": reply["revision"]}))
}
