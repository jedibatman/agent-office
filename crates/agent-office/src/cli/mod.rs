//! The agent commands: `publish`, `state`, `delete`, `asset`, `answer`,
//! `reply`, `thread`, `take`, `wait`, `answers`, `quiet-sessions`, `open`,
//! `update` and `hook`; the `service` commands live in [`service`].
//!
//! Every command writes JSON lines with snake_case fields on stdout and
//! exits 0 on success, 1 on a service error (5xx), 2 on a usage error,
//! 3 when the service refuses (its `{code, detail}` on stderr) and 4 when
//! the service can't be reached. `hook` is the exception: it always exits
//! 0 (see [`host::run_integration_hook`]).

pub mod answer;
pub mod asset;
pub mod client;
pub mod delete;
pub mod open;
pub mod publish;
pub mod quiet;
pub mod reply;
pub mod service;
pub mod state;
pub mod take;
pub mod thread;
pub mod update;
pub mod wait;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ao_core::model::SessionId;
use clap::{Args, Subcommand};
use serde_json::{Value, json};

use crate::host::{self, HostTools};
use crate::paths::{self, ServiceInfo};
use crate::update::error::UpdateError;
use client::{Client, segment};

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
    /// Store an image and print its id, for page data to name.
    Asset(asset::AssetArgs),
    /// Submit an answer, message or comment to a page (never person-made).
    Answer(answer::AnswerArgs),
    /// Reply to a person's message or comment, in its thread.
    Reply(reply::ReplyArgs),
    /// Print a thread: its first message or comment, then the replies and
    /// reply-backs.
    Thread(thread::ThreadArgs),
    /// Take the session's held answers: print them, then mark them taken.
    Take(take::TakeArgs),
    /// Wait until the session has held answers, without taking them.
    Wait(wait::WaitArgs),
    /// Show how many answers the session has held, and on which pages.
    Answers(answer::AnswersArgs),
    /// List the sessions with open pages or undelivered answers and no wait
    /// running.
    QuietSessions,
    /// Run the agent host's integration hook: record it and deliver held
    /// answers. Always exits 0.
    #[command(about = host::HOOK_ABOUT, long_about = None)]
    Hook(host::HookArgs),
    /// Open the browser UI, paired, at the page list or one page.
    Open(open::OpenArgs),
    /// Install the newest release on the update channel, or only check for
    /// one.
    Update(update::UpdateArgs),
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
    /// An update refused or failed, with its own exit code (3, 1, or 4
    /// for `restart_timeout`).
    Update(UpdateError),
}

impl CliError {
    pub fn exit_code(&self) -> u8 {
        match self {
            CliError::Service(_) | CliError::Output(_) | CliError::Launch(_) => 1,
            CliError::Usage(_) => 2,
            CliError::Refused(_) => 3,
            CliError::Unreachable(_) => 4,
            CliError::Update(e) => e.exit_code(),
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
            CliError::Update(e) => e.body().to_string(),
        }
    }
}

/// The session option shared by the commands that need one.
#[derive(Args)]
pub struct SessionArg {
    // The help names where each host puts the session id.
    #[arg(long, help = host::session_help())]
    session: Option<String>,
    // The help lists the hosts.
    #[arg(long, help = host::host_help())]
    host: Option<String>,
}

/// The session a command runs in, and its agent host.
pub struct Caller {
    pub host: &'static dyn HostTools,
    pub session: String,
}

impl SessionArg {
    /// The session [`pick_host`] picks from the options and the ids the
    /// agent hosts give this process. Only when several give one and no
    /// option settles it does this ask the service, which knows from the
    /// hooks which session is inside the other. If it can't tell, that is a
    /// usage error, and so is an id the service would refuse (see
    /// `SessionId::parse`).
    pub async fn resolve(&self, client: &Client) -> Result<Caller, CliError> {
        let found: Vec<_> = host::tools()
            .iter()
            .map(|host| (host.id(), host.session_from_env()))
            .collect();
        let session = self.session.as_deref().filter(|s| !s.is_empty());
        let (id, session) = match pick_host(self.host.as_deref(), session, &found) {
            Pick::Host(id, session) => {
                check_session_id(&session)?;
                (id, session)
            }
            Pick::AskService(found) => inner_of(client, found).await?,
            Pick::Refuse(e) => return Err(CliError::Usage(e.message())),
        };
        let host = host::tools().iter().find(|host| host.id() == id);
        let host = *host.expect("a picked host is one of these");
        Ok(Caller { host, session })
    }
}

/// Refuses an id the service would refuse. It is not echoed, since it may
/// hold a line break.
fn check_session_id(session: &str) -> Result<(), CliError> {
    SessionId::parse(session).map(|_| ()).map_err(|_| {
        CliError::Usage(
            "invalid session id: use 1 to 128 of A-Z, a-z, 0-9, '_' and '-', \
             not starting with '-'"
                .into(),
        )
    })
}

/// Which agent host's session a command runs in, as far as this process can
/// tell by itself.
#[derive(Debug, PartialEq, Eq)]
pub enum Pick {
    /// The host's id and the session's.
    Host(&'static str, String),
    /// These hosts each give an id, and only the service may know which
    /// session is inside.
    AskService(Vec<(&'static str, String)>),
    Refuse(PickError),
}

#[derive(Debug, PartialEq, Eq)]
pub enum PickError {
    /// Neither an option nor a host names a session.
    NoSession,
    /// `--host` is none of these.
    UnknownHost(Vec<&'static str>),
}

impl PickError {
    fn message(&self) -> String {
        match self {
            PickError::NoSession => "no session id".into(),
            PickError::UnknownHost(known) => {
                format!("--host must be one of {}", known.join(" and "))
            }
        }
    }
}

/// Picks the host and the session from `--host` (`flag`), `--session` and
/// `found`: every host, with the session id it gives this process, if any.
///
/// The host is the one the flag names; else the one whose id is `session`;
/// else the only one that gives an id; else, for a `session` given by hand,
/// the host a request without one means; else the service has to say.
pub fn pick_host(
    flag: Option<&str>,
    session: Option<&str>,
    found: &[(&'static str, Option<String>)],
) -> Pick {
    let with = |id: &'static str, own: &Option<String>| match session
        .map(str::to_owned)
        .or_else(|| own.clone())
    {
        Some(session) => Pick::Host(id, session),
        None => Pick::Refuse(PickError::NoSession),
    };
    if let Some(flag) = flag {
        return match found.iter().find(|(id, _)| *id == flag) {
            Some((id, own)) => with(id, own),
            None => Pick::Refuse(PickError::UnknownHost(
                found.iter().map(|(id, _)| *id).collect(),
            )),
        };
    }
    let matching = found
        .iter()
        .find(|(_, own)| session.is_some() && own.as_deref() == session);
    if let Some((id, own)) = matching {
        return with(id, own);
    }
    let mut present: Vec<_> = found
        .iter()
        .filter_map(|(id, own)| Some((*id, own.clone()?)))
        .collect();
    match (present.len(), session) {
        (1, _) => {
            let (id, own) = present.remove(0);
            with(id, &Some(own))
        }
        (_, Some(session)) => {
            let default = host::default_id();
            let default = found.iter().find(|(id, _)| *id == default.as_str());
            let (id, _) = default.expect("the default host is one of these");
            Pick::Host(id, session.to_owned())
        }
        (0, None) => Pick::Refuse(PickError::NoSession),
        (_, None) => Pick::AskService(present),
    }
}

/// Asks the service which of the sessions `found` is inside the other, and
/// returns that host and session. Refused with a usage error that names the
/// hosts and `--host` when it can't tell.
async fn inner_of(
    client: &Client,
    found: Vec<(&'static str, String)>,
) -> Result<(&'static str, String), CliError> {
    for (_, session) in &found {
        check_session_id(session)?;
    }
    let inner = match &found[..] {
        [(_, a), (_, b)] => {
            let path = format!("/inner-session?a={}&b={}", segment(a), segment(b));
            match client.get(&path).await {
                Ok(reply) => reply.get("inner").cloned(),
                // A service from before the route.
                Err(CliError::Refused(v)) if v["code"] == "not_found" => Some(Value::Null),
                Err(e) => return Err(e),
            }
        }
        // The question is about two.
        _ => Some(Value::Null),
    };
    if inner == Some(Value::Null) {
        let hosts: Vec<_> = found.iter().map(|(id, _)| *id).collect();
        let flags: Vec<_> = hosts.iter().map(|id| format!("--host {id}")).collect();
        return Err(CliError::Usage(format!(
            "this command sees a session of {} at once, and agent-office can't tell which one it \
             runs in; name the app you are running in with {}",
            hosts.join(" and one of "),
            flags.join(" or ")
        )));
    }
    let inner = inner.as_ref().and_then(Value::as_str);
    found
        .into_iter()
        .find(|(_, session)| Some(session.as_str()) == inner)
        .ok_or_else(|| CliError::Service(json!({"code": "unexpected_reply"})))
}

/// Runs one agent command and returns its exit code.
pub fn run(command: AgentCommand) -> ExitCode {
    if let AgentCommand::Hook(args) = command {
        return host::run_integration_hook(args);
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
        AgentCommand::Asset(args) => asset::run(args, &client).await,
        AgentCommand::Answer(args) => answer::run(args, &client).await,
        AgentCommand::Reply(args) => reply::run(args, &client).await,
        AgentCommand::Thread(args) => thread::run(args, &client).await,
        AgentCommand::Take(args) => take::run(args, &client).await,
        AgentCommand::Wait(args) => wait::run(args, &client).await,
        AgentCommand::Answers(args) => answer::run_answers(args, &client).await,
        AgentCommand::QuietSessions => quiet::run(&client).await,
        AgentCommand::Hook(_) => unreachable!("`run` sends hooks to `host::run_integration_hook`"),
        AgentCommand::Open(args) => open::run(args, &client, &home).await,
        AgentCommand::Update(args) => update::run(args, &client, &home).await,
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

/// The folder the agent works in: the current directory.
pub fn folder() -> Result<PathBuf, CliError> {
    std::env::current_dir()
        .map_err(|e| CliError::Usage(format!("can't read the current directory: {e}")))
}

/// Writes one JSON line to stdout and flushes it.
pub fn emit(value: &Value) -> Result<(), CliError> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{value}")
        .and_then(|()| out.flush())
        .map_err(|e| CliError::Output(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::fake::DEFAULT;

    /// Every `--host`, with and without `--session`, with none, either and
    /// both of two hosts giving a session id.
    #[test]
    fn pick_host_covers_every_case() {
        const OTHER: &str = "other";
        let picked = |id, session: &str| Pick::Host(id, session.to_owned());
        let no_session = || Pick::Refuse(PickError::NoSession);
        let ask = || Pick::AskService(vec![(DEFAULT, "d".into()), (OTHER, "o".into())]);
        let unknown = || Pick::Refuse(PickError::UnknownHost(vec![DEFAULT, OTHER]));

        // The options, then the pick with: none, the default host's id, the
        // other's, and both.
        type Row = (Option<&'static str>, Option<&'static str>, [Pick; 4]);
        let table: Vec<Row> = vec![
            (
                None,
                None,
                [
                    no_session(),
                    picked(DEFAULT, "d"),
                    picked(OTHER, "o"),
                    ask(),
                ],
            ),
            (
                None,
                Some("x"),
                [
                    picked(DEFAULT, "x"),
                    picked(DEFAULT, "x"),
                    picked(OTHER, "x"),
                    picked(DEFAULT, "x"),
                ],
            ),
            (
                None,
                Some("d"),
                [
                    picked(DEFAULT, "d"),
                    picked(DEFAULT, "d"),
                    picked(OTHER, "d"),
                    picked(DEFAULT, "d"),
                ],
            ),
            (
                None,
                Some("o"),
                [
                    picked(DEFAULT, "o"),
                    picked(DEFAULT, "o"),
                    picked(OTHER, "o"),
                    picked(OTHER, "o"),
                ],
            ),
            (
                Some(DEFAULT),
                None,
                [
                    no_session(),
                    picked(DEFAULT, "d"),
                    no_session(),
                    picked(DEFAULT, "d"),
                ],
            ),
            (
                Some(OTHER),
                None,
                [
                    no_session(),
                    no_session(),
                    picked(OTHER, "o"),
                    picked(OTHER, "o"),
                ],
            ),
            // The flag names the host even of the other's id.
            (
                Some(DEFAULT),
                Some("o"),
                [(); 4].map(|()| picked(DEFAULT, "o")),
            ),
            (Some(OTHER), Some("x"), [(); 4].map(|()| picked(OTHER, "x"))),
            (Some("gone"), None, [(); 4].map(|()| unknown())),
            (Some("gone"), Some("d"), [(); 4].map(|()| unknown())),
            (Some(""), None, [(); 4].map(|()| unknown())),
        ];
        for (flag, session, want) in table {
            let present = [(false, false), (true, false), (false, true), (true, true)];
            for ((default, other), want) in present.into_iter().zip(want) {
                let found = [
                    (DEFAULT, default.then(|| "d".to_owned())),
                    (OTHER, other.then(|| "o".to_owned())),
                ];
                let got = pick_host(flag, session, &found);
                assert_eq!(got, want, "{flag:?} {session:?} {default} {other}");
            }
        }
    }
}
