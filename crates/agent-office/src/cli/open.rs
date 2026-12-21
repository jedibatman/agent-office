//! `agent-office open [<page-id>] [--waiting]`: open the browser UI, paired.
//!
//! Asks the service for a one-use pairing code over the socket and opens
//! `http://127.0.0.1:<port>/[pages/<id> | waiting]#pair=<code>` in the
//! default browser through the [`launcher`], which keeps the URL, and so the
//! code, out of every process listing. Neither is ever written to stdout or
//! stderr, except by `--print`, which exists in debug builds only.

use std::path::Path;

use clap::Args;
use serde_json::json;

use super::client::Client;
use super::{CliError, emit, service_port};
use crate::launcher;

#[derive(Args)]
pub struct OpenArgs {
    /// The page to open; the page list if left out.
    page_id: Option<String>,
    /// Open the Waiting on You view instead of the page list.
    #[arg(long, conflicts_with = "page_id")]
    waiting: bool,
    /// Print the URL instead of opening it (debug builds only).
    #[cfg(debug_assertions)]
    #[arg(long)]
    print: bool,
}

pub async fn run(args: OpenArgs, client: &Client, home: &Path) -> Result<(), CliError> {
    if let Some(id) = &args.page_id
        && !is_page_id(id)
    {
        // Not echoed: it may hold anything, a line break included.
        return Err(CliError::Usage(
            "invalid page id: use 1 to 64 of a-z, 0-9 and '-'".into(),
        ));
    }
    // Without the port the service can't be reached in a browser: exit 4.
    let port = service_port(home)?;
    let reply = client.post("/pair-codes", &json!({})).await?;
    let code = reply["code"]
        .as_str()
        .ok_or_else(|| CliError::Service(json!({"code": "unexpected_reply"})))?;
    let url = match &args.page_id {
        Some(id) => format!("http://127.0.0.1:{port}/pages/{id}#pair={code}"),
        None if args.waiting => format!("http://127.0.0.1:{port}/waiting#pair={code}"),
        None => format!("http://127.0.0.1:{port}/#pair={code}"),
    };
    #[cfg(debug_assertions)]
    if args.print {
        return emit(&json!({ "url": url }));
    }
    launcher::launch(&url).map_err(|e| CliError::Launch(e.to_string()))?;
    emit(&json!({"opened": true}))
}

/// `[a-z0-9-]{1,64}`.
fn is_page_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ids() {
        assert!(is_page_id("plan-1"));
        assert!(is_page_id(&"a".repeat(64)));
        for bad in ["", "Plan", "a_b", "a b", "a/b", "é"] {
            assert!(!is_page_id(bad), "{bad}");
        }
        assert!(!is_page_id(&"a".repeat(65)));
    }
}
