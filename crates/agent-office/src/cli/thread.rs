//! `agent-office thread`: print a thread, so an agent can see what it
//! already said before replying again.
//!
//! One JSON line per entry, in thread order: the person's first message or
//! comment, then the agent's replies and the person's reply-backs. It
//! changes nothing; a reply-back read here is still delivered as usual.

use ao_core::model::PageId;
use clap::Args;
use clap::builder::NonEmptyStringValueParser;

use super::client::{Client, segment};
use super::{CliError, SessionArg, emit};

#[derive(Args)]
pub struct ThreadArgs {
    /// The page id: 1 to 64 of a-z, 0-9 and '-'.
    page: String,
    /// The id of any message in the thread, or of the comment that starts
    /// it.
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    answer: String,
    #[command(flatten)]
    session: SessionArg,
}

pub async fn run(args: ThreadArgs, client: &Client) -> Result<(), CliError> {
    // Not echoed: it may hold anything, a line break included.
    let page = PageId::parse(&args.page)
        .map_err(|_| CliError::Usage("invalid page id: use 1 to 64 of a-z, 0-9 and '-'".into()))?;
    let session = args.session.resolve(client).await?.session;
    let query = serde_urlencoded::to_string([("session", session.as_str())])
        .map_err(|e| CliError::Usage(e.to_string()))?;
    let path = format!(
        "/pages/{}/threads/{}?{query}",
        page.as_str(),
        segment(&args.answer)
    );
    let thread = client.get(&path).await?;
    for entry in thread["entries"].as_array().into_iter().flatten() {
        emit(entry)?;
    }
    Ok(())
}
