//! `agent-office asset`: store an image and print its id, for page data to
//! name.

use std::fs::File;
use std::io::{self, Read};

use ao_core::Error;
use ao_core::assets::MAX_ASSET_BYTES;
use clap::{Args, Subcommand};
use serde_json::json;

use super::client::Client;
use super::{CliError, emit};

#[derive(Args)]
pub struct AssetArgs {
    #[command(subcommand)]
    command: AssetCommand,
}

#[derive(Subcommand)]
enum AssetCommand {
    /// Store a PNG, JPEG or WebP image (at most 2 MiB, and 4,096 pixels a
    /// side) and print its id.
    Add {
        /// The image: a file, or '-' for stdin.
        #[arg(value_name = "FILE|-")]
        file: String,
    },
}

pub async fn run(args: AssetArgs, client: &Client) -> Result<(), CliError> {
    let AssetCommand::Add { file } = args.command;
    let image = read_image(&file)?;
    emit(&client.post_bytes("/assets", image).await?)
}

/// Reads an image from a file, or from stdin for `-`. One over the limit is
/// refused as the service would refuse it, after reading one byte past the
/// limit and no more, so an endless stream ends here too.
fn read_image(source: &str) -> Result<Vec<u8>, CliError> {
    let (name, read) = if source == "-" {
        ("stdin", read_limited(io::stdin().lock()))
    } else {
        (source, File::open(source).and_then(read_limited))
    };
    let image = read.map_err(|e| CliError::Usage(format!("FILE: can't read {name}: {e}")))?;
    if image.len() > MAX_ASSET_BYTES {
        let e = Error::TooLarge { what: "asset" };
        return Err(CliError::Refused(
            json!({"code": e.code(), "detail": e.to_string()}),
        ));
    }
    Ok(image)
}

fn read_limited(source: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    source
        .take(MAX_ASSET_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
