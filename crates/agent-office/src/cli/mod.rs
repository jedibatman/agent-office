//! The agent commands: `publish`, `state`, `delete`, `answer`, `take`,
//! `wait`, `answers`, `open` and `hook`; the `service` commands live in
//! [`service`].
//!
//! Every command writes JSON lines with snake_case fields on stdout and
//! exits 0 on success, 1 on a service error (5xx), 2 on a usage error,
//! 3 when the service refuses (its `{code, detail}` on stderr) and 4 when
//! the service can't be reached. `hook` is the exception: it always exits
//! 0 (see [`hook`]).

pub mod answer;
pub mod client;
pub mod delete;
pub mod hook;
pub mod open;
pub mod publish;
pub mod service;
pub mod state;
pub mod take;
pub mod wait;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ao_core::model::SessionId;
use clap::{Args, Subcommand};
use serde_json::{Value, json};

use crate::paths::{self, ServiceInfo};
use client::Client;

/// The commands agents and hooks run.
#[derive(Subcommand)]
pub enum AgentCommand {
    /// Publish a page, or a new version of one.
    Publish(publish::PublishArgs),
    /// Apply a JSON merge patch to a page's live state.
    State(state::StateArgs),
    /// Delete one of the session's pages; refused while it has answers
    /// not yet taken.
    Delete(delete::DeleteArgs),
    /// Submit an answer, message or comment to a page (never person-made).
    Answer(answer::AnswerArgs),
    /// Take the session's held answers: print them, then mark them taken.
    Take(take::TakeArgs),
    /// Wait until the session has held answers, without taking them.
    Wait(wait::WaitArgs),
    /// Show how many answers the session has held, and on which pages.
    Answers(answer::AnswersArgs),
    /// Run a Claude Code hook: record it and deliver held answers. Always
    /// exits 0.
    Hook(hook::HookArgs),
    /// Open the browser UI, paired, at the page list or one page.
    Open(open::OpenArgs),
}

/// Why a command failed, and so its exit code.
#[derive(Debug)]
pub enum CliError {
    /// Exit 2: bad arguments or missing context.
    Usage(String),
    /// Exit 3: the service refused the request (a 4xx reply).
    Refused(Value),
    /// Exit 1: the service failed (a 5xx reply).
    Service(Value),
    /// Exit 4: the service can't be reached.
    Unreachable(String),
    /// Exit 1: the output couldn't be written.
    Output(String),
    /// Exit 1: the browser couldn't be opened.
    Launch(String),
}

impl CliError {
    pub fn exit_code(&self) -> u8 {
        match self {
            CliError::Service(_) | CliError::Output(_) | CliError::Launch(_) => 1,
            CliError::Usage(_) => 2,
            CliError::Refused(_) => 3,
            CliError::Unreachable(_) => 4,
        }
    }

    /// What goes on stderr: plain text for a usage error, else JSON.
    pub(crate) fn report(&self) -> String {
        match self {
            CliError::Usage(message) => format!("error: {message}"),
            CliError::Refused(value) | CliError::Service(value) => value.to_string(),
            CliError::Unreachable(detail) => {
                json!({"code": "unreachable", "detail": detail}).to_string()
            }
            CliError::Output(detail) => json!({"code": "output", "detail": detail}).to_string(),
            CliError::Launch(detail) => {
                json!({"code": "launch_failed", "detail": detail}).to_string()
            }
        }
    }
}

/// The session option shared by the commands that need one.
#[derive(Args)]
pub struct SessionArg {
    /// The session id; defaults to `CLAUDE_CODE_SESSION_ID`.
    #[arg(long)]
    session: Option<String>,
}

impl SessionArg {
    /// `--session`, else `CLAUDE_CODE_SESSION_ID`, else a usage error. An
    /// id the service would refuse (see `SessionId::parse`) is a usage
    /// error too; it is not echoed, since it may hold a line break.
    pub fn resolve(&self) -> Result<String, CliError> {
        let session = self
            .session
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                std::env::var("CLAUDE_CODE_SESSION_ID")
                    .ok()
                    .filter(|s| !s.is_empty())
            })
            .ok_or_else(|| CliError::Usage("no session id".into()))?;
        SessionId::parse(&session).map_err(|_| {
            CliError::Usage(
                "invalid session id: use 1 to 128 of A-Z, a-z, 0-9, '_' and '-', \
                 not starting with '-'"
                    .into(),
            )
        })?;
        Ok(session)
    }
}

/// Runs one agent command and returns its exit code.
pub fn run(command: AgentCommand) -> ExitCode {
    if let AgentCommand::Hook(args) = command {
        return hook::run(args);
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => return fail(&CliError::Output(e.to_string())),
    };
    match runtime.block_on(dispatch(command)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&e),
    }
}

fn fail(e: &CliError) -> ExitCode {
    warn(&e.report());
    ExitCode::from(e.exit_code())
}

/// Writes one line to stderr. A closed stderr is ignored, never a panic,
/// so the exit code still says what happened.
pub fn warn(line: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}

async fn dispatch(command: AgentCommand) -> Result<(), CliError> {
    let home = paths::home().map_err(|e| {
        CliError::Usage(match e {
            ao_core::Error::Io(cause) => cause.to_string(),
            e => e.to_string(),
        })
    })?;
    let client = Client::new(&home)?;
    match command {
        AgentCommand::Publish(args) => publish::run(args, &client, &home).await,
        AgentCommand::State(args) => state::run(args, &client).await,
        AgentCommand::Delete(args) => delete::run(args, &client).await,
        AgentCommand::Answer(args) => answer::run(args, &client).await,
        AgentCommand::Take(args) => take::run(args, &client).await,
        AgentCommand::Wait(args) => wait::run(args, &client).await,
        AgentCommand::Answers(args) => answer::run_answers(args, &client).await,
        AgentCommand::Hook(_) => unreachable!("`run` sends hooks to `hook::run`"),
        AgentCommand::Open(args) => open::run(args, &client, &home).await,
    }
}

/// The service's bound port, from `service.json`. A missing or malformed
/// file is [`CliError::Unreachable`]; `open` fails with it, `publish`
/// prints a null `url` instead.
pub(crate) fn service_port(home: &Path) -> Result<u16, CliError> {
    let bytes = std::fs::read(paths::service_json_path(home))
        .map_err(|e| CliError::Unreachable(format!("service.json can't be read: {e}")))?;
    let info: ServiceInfo = serde_json::from_slice(&bytes)
        .map_err(|_| CliError::Unreachable("service.json is malformed".into()))?;
    Ok(info.port)
}

/// Reads JSON from a file, or from stdin for `-`.
pub fn read_json(source: &str, option: &str) -> Result<Value, CliError> {
    let text = if source == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| CliError::Usage(format!("{option}: can't read stdin: {e}")))?;
        text
    } else {
        std::fs::read_to_string(source)
            .map_err(|e| CliError::Usage(format!("{option}: can't read {source}: {e}")))?
    };
    // Too deep is refused as the service would refuse it, before serde's
    // own recursion limit can turn it into a parse error.
    ao_core::shapes::check_text_depth(text.as_bytes(), ao_core::shapes::MAX_DEPTH)
        .map_err(|e| CliError::Refused(json!({"code": e.code(), "detail": e.to_string()})))?;
    serde_json::from_str(&text).map_err(|e| CliError::Usage(format!("{option}: not JSON: {e}")))
}

/// Whether Claude Code runs this session with nobody attending it:
/// `CLAUDE_CODE_SESSION_ATTENDED` is exactly `0`, as in `claude -p`
/// (including the runs agent-office reopens). There a background task
/// keeps the process from exiting and wakes the agent again when it ends,
/// so a background `wait` would keep the session running for good. Unset
/// or any other value: attended.
pub fn unattended() -> bool {
    std::env::var_os("CLAUDE_CODE_SESSION_ATTENDED").is_some_and(|v| v == "0")
}

/// The folder the agent works in: the current directory.
pub fn folder() -> Result<PathBuf, CliError> {
    std::env::current_dir()
        .map_err(|e| CliError::Usage(format!("can't read the current directory: {e}")))
}

/// `CLAUDE_CONFIG_DIR`, else `~/.claude`. A relative `CLAUDE_CONFIG_DIR`
/// is taken from the current directory, since the service records only
/// absolute paths.
pub fn config_dir() -> Result<PathBuf, CliError> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        let dir = PathBuf::from(dir);
        if dir.is_relative() {
            return Ok(folder()?.join(dir));
        }
        return Ok(dir);
    }
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".claude"))
        .ok_or_else(|| CliError::Usage("neither CLAUDE_CONFIG_DIR nor HOME is set".into()))
}

/// Writes one JSON line to stdout and flushes it.
pub fn emit(value: &Value) -> Result<(), CliError> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{value}")
        .and_then(|()| out.flush())
        .map_err(|e| CliError::Output(e.to_string()))
}
