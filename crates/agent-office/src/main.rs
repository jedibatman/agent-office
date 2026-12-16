//! The `agent-office` command.

use std::process::ExitCode;

use agent_office::cli::service::ServiceCommand;
use agent_office::cli::{self, AgentCommand};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "agent-office",
    version = agent_office::version::VERSION,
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
    /// Start the menu bar app, leaving a running one alone.
    Menu,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Agent(command) => cli::run(command),
        Command::Service(command) => cli::service::run(command),
        Command::Menu => cli::service::menu(),
    }
}
