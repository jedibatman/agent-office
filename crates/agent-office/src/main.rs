//! The `agent-office` command.

use std::process::ExitCode;

use agent_office::cli::{self, AgentCommand};
use agent_office::{paths, service};
use ao_core::Error;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "agent-office",
    version,
    about = "Agent Office: pages and answers for agents"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(flatten)]
    Agent(AgentCommand),
    /// Manage the service.
    #[command(subcommand)]
    Service(ServiceCommand),
}

#[derive(Subcommand)]
enum ServiceCommand {
    /// Run the service in the foreground.
    Run,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Agent(command) => cli::run(command),
        Command::Service(ServiceCommand::Run) => {
            init_logs();
            match paths::home().and_then(|home| service::run(&home)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    tracing::error!(code = e.code(), "service stopped");
                    eprintln!("{}", startup_error(&e));
                    ExitCode::from(1)
                }
            }
        }
    }
}

/// Logs go to stderr, which launchd sends to the logs folder.
fn init_logs() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::INFO)
        .init();
}

/// `{code, detail}` for a failed start. A start-up error never involves
/// page content, so the detail includes the underlying cause.
fn startup_error(e: &Error) -> String {
    let detail = match (e, std::error::Error::source(e)) {
        (Error::SocketPathTooLong { len, max }, _) => {
            format!("the socket path is {len} bytes; the limit is {max}")
        }
        (Error::AlreadyRunning, _) => "another service holds the lock on this home".to_owned(),
        (_, Some(cause)) => format!("{e}: {cause}"),
        (_, None) => e.to_string(),
    };
    serde_json::json!({"code": e.code(), "detail": detail}).to_string()
}
