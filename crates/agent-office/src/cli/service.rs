//! `agent-office service run | install | uninstall | start | stop | status
//! | check`, and `agent-office menu`.
//!
//! `run` runs the service in the foreground. The others print one JSON line
//! on stdout and exit 0. Any failure prints `{code, detail}` on stderr and
//! exits 1, except `start`, which exits 4 when the service doesn't answer
//! in time.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use ao_core::Error;
use clap::Subcommand;
use serde::Serialize;
use serde_json::json;

use super::client::Client;
use super::{CliError, warn};
use crate::launchd::{self, Launchctl, SystemLaunchctl, Targets};
use crate::paths::{self, ServiceInfo};
use crate::service::{Stopped, UPDATE_RESTART_EXIT, hooks_requested, lock};
use crate::update::config::UpdateConfig;
use crate::update::install::launchctl_for;

/// How long `status` gives `/ping` to answer.
pub const PING_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Subcommand)]
pub enum ServiceCommand {
    /// Run the service in the foreground.
    Run,
    /// Install the service as a LaunchAgent and start it (safe to repeat).
    Install,
    /// Stop the LaunchAgent and remove it; your pages and answers are kept.
    Uninstall,
    /// Start the installed service and the menu bar app, and wait until the
    /// service answers.
    Start,
    /// Stop the service until the next start or login; the menu bar app is
    /// left alone.
    Stop,
    /// Show whether the service is running.
    Status,
    /// Check a home's database (migrate, integrity, foreign keys) without
    /// starting the service; refused while a service holds the home.
    Check {
        /// The home folder to check; created if missing.
        #[arg(long)]
        home: PathBuf,
    },
}

/// Whether the service is alive, and if so whether it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum State {
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "running (slow)")]
    RunningSlow,
    #[serde(rename = "not running")]
    NotRunning,
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub state: State,
    /// From `service.json`, for display only; `None` when not running.
    pub pid: Option<u32>,
    /// The running service's version, from its `/ping`; left out when
    /// the service didn't answer with one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Runs one `service` subcommand and returns its exit code.
pub fn run(command: ServiceCommand) -> ExitCode {
    let result = match command {
        ServiceCommand::Run => return run_foreground(),
        ServiceCommand::Install => install(),
        ServiceCommand::Uninstall => uninstall(),
        ServiceCommand::Start => return start_command(),
        ServiceCommand::Stop => stop(),
        ServiceCommand::Status => status_command(),
        ServiceCommand::Check { home } => check(&home),
    };
    match result {
        Ok(line) => match super::emit(&line) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(1),
        },
        Err(e) => {
            warn(&error_line(&e));
            ExitCode::from(1)
        }
    }
}

/// `service run`: the service in the foreground, logging to stderr. Exits
/// 0 after a signal stop, 75 after an update swap or once the start guard
/// has put the previous app back (launchd starts whatever is now in place),
/// and 1 on any failure, the guard's included.
fn run_foreground() -> ExitCode {
    init_logs();
    match paths::home().and_then(|home| crate::service::run(&home)) {
        Ok(Stopped::Signal) => ExitCode::SUCCESS,
        Ok(Stopped::UpdateRestart | Stopped::Reverted) => ExitCode::from(UPDATE_RESTART_EXIT),
        Err(e) => {
            tracing::error!(code = e.code(), "service stopped");
            warn(&error_line(&e));
            ExitCode::from(1)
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

fn install() -> Result<serde_json::Value, Error> {
    let targets = Targets::from_env()?;
    let source = std::env::current_exe()?;
    let path_var = std::env::var_os("PATH");
    let report = launchd::install(
        &targets,
        &source,
        path_var.as_deref(),
        &mut SystemLaunchctl::for_current_user(),
    )?;
    for warning in &report.warnings {
        warn(&json!({ "warning": warning }).to_string());
    }
    Ok(serde_json::to_value(&report).map_err(std::io::Error::other)?)
}

/// `service uninstall`: the removal report. Refused (exit 1) when the
/// service's plist names another home.
fn uninstall() -> Result<serde_json::Value, Error> {
    let targets = Targets::from_env()?;
    let report = launchd::uninstall(&targets, &mut SystemLaunchctl::for_current_user())?;
    Ok(serde_json::to_value(&report).map_err(std::io::Error::other)?)
}

/// The `launchctl` that `start`, `stop` and `menu` use: the real one, or
/// under test hooks the stand-in `AGENT_OFFICE_TEST_LAUNCHCTL`, and none at
/// all when that is unset.
fn launchctl() -> Result<Box<dyn Launchctl + Send>, Error> {
    launchctl_for(&UpdateConfig::from_env())().ok_or_else(|| {
        Error::Io(std::io::Error::other(
            "under test hooks, AGENT_OFFICE_TEST_LAUNCHCTL must name the launchctl stand-in",
        ))
    })
}

/// Prints each warning code on stderr as `{"warning": <code>}`.
fn warn_codes(codes: &[String]) {
    for code in codes {
        warn(&json!({ "warning": code }).to_string());
    }
}

/// `service stop`: `{"stopped": true}`, or `false` when the service's job
/// wasn't loaded. Refused (exit 1) unless the service is installed for this
/// home.
fn stop() -> Result<serde_json::Value, Error> {
    let targets = Targets::from_env()?;
    let stopped = launchd::stop(&targets, launchctl()?.as_mut())?;
    Ok(json!({ "stopped": stopped }))
}

/// `service start`: starts the service and the menu ([`launchd::start`]),
/// then waits up to 15 s for `/ping` and prints `{"state": "running",
/// "version"}`. Exit 1 when the service isn't installed for this home or a
/// launchctl call for it fails, 4 when it doesn't answer in time.
fn start_command() -> ExitCode {
    let started = (|| {
        let home = paths::home()?;
        let targets = Targets::for_home(home.clone())?;
        let warnings = launchd::start(&targets, launchctl()?.as_mut())?;
        Ok::<_, Error>((home, warnings))
    })();
    let (home, warnings) = match started {
        Ok(started) => started,
        Err(e) => {
            warn(&error_line(&e));
            return ExitCode::from(1);
        }
    };
    warn_codes(&warnings);
    let answered = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| CliError::Output(e.to_string()))
        .and_then(|runtime| runtime.block_on(wait_for_ping(&home, start_wait())));
    let line = match answered {
        Ok(version) => json!({ "state": State::Running, "version": version }),
        Err(e) => {
            warn(&e.report());
            return ExitCode::from(e.exit_code());
        }
    };
    match super::emit(&line) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(1),
    }
}

/// [`launchd::START_WAIT`], or under test hooks
/// `AGENT_OFFICE_TEST_START_WAIT_MS` when set.
fn start_wait() -> Duration {
    if hooks_requested()
        && let Some(ms) = std::env::var("AGENT_OFFICE_TEST_START_WAIT_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|ms| *ms > 0)
    {
        return Duration::from_millis(ms);
    }
    launchd::START_WAIT
}

/// How often `service start` asks `/ping` while it waits.
const START_POLL: Duration = Duration::from_millis(200);

/// Asks the service on `home` for `/ping` until it answers or `limit`
/// passes; the version it answers with, if any. No answer in time is
/// [`CliError::Unreachable`] (exit 4).
async fn wait_for_ping(home: &Path, limit: Duration) -> Result<Option<String>, CliError> {
    let deadline = tokio::time::Instant::now() + limit;
    let client = Client::new(home)?;
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        match client.ping(left.min(PING_TIMEOUT)).await {
            Ok(body) => return Ok(body["version"].as_str().map(str::to_owned)),
            Err(CliError::Refused(_) | CliError::Service(_)) => return Ok(None),
            Err(_) if tokio::time::Instant::now() + START_POLL < deadline => {
                tokio::time::sleep(START_POLL).await;
            }
            Err(_) => {
                return Err(CliError::Unreachable(format!(
                    "the service didn't answer within {} ms",
                    limit.as_millis()
                )));
            }
        }
    }
}

/// `agent-office menu`: starts the menu bar app's job, leaving a running
/// menu alone ([`launchd::start_menu`]), and prints `{"menu": "started"}`.
pub fn menu() -> ExitCode {
    let started = (|| {
        let targets = Targets::from_env()?;
        launchd::start_menu(&targets, launchctl()?.as_mut())
    })();
    match started {
        Ok(()) => match super::emit(&json!({"menu": "started"})) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(1),
        },
        Err(e) => {
            warn(&error_line(&e));
            ExitCode::from(1)
        }
    }
}

fn status_command() -> Result<serde_json::Value, Error> {
    let home = paths::home()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let status = runtime.block_on(status(&home, ping_timeout()))?;
    Ok(serde_json::to_value(&status).map_err(std::io::Error::other)?)
}

/// `service check`: opens or creates the database in `home`, applies its
/// migrations and runs SQLite's integrity and foreign key checks.
///
/// The service lock is taken first and kept until the end, so a live
/// service's database is never opened (`already_running`) and none can
/// start meanwhile.
fn check(home: &Path) -> Result<serde_json::Value, Error> {
    if !home.is_absolute() {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("--home must be an absolute path, not {}", home.display()),
        )));
    }
    if !home.exists() {
        std::fs::create_dir_all(home)?;
        std::fs::set_permissions(home, std::fs::Permissions::from_mode(0o700))?;
    }
    let _lock = lock::acquire(&paths::lock_path(home))?;
    let conn = ao_core::open(&paths::db_path(home))?;
    let schema: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let problems: Vec<String> = {
        let mut stmt = conn.prepare("PRAGMA integrity_check")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    if problems != ["ok"] {
        return Err(Error::Io(std::io::Error::other(format!(
            "integrity check failed: {}",
            problems.join("; ")
        ))));
    }
    let violations: i64 =
        conn.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    if violations > 0 {
        return Err(Error::Io(std::io::Error::other(format!(
            "foreign key check failed: {violations} violation(s)"
        ))));
    }
    conn.close().map_err(|(_, e)| e)?;
    Ok(json!({"version": crate::version::VERSION, "schema": schema, "integrity": "ok"}))
}

/// `AGENT_OFFICE_PING_TIMEOUT_MS` (a timing override intended for tests, read in
/// every build), else 10 s.
fn ping_timeout() -> Duration {
    std::env::var("AGENT_OFFICE_PING_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map_or(PING_TIMEOUT, Duration::from_millis)
}

/// The service's status on `home`.
///
/// Liveness comes from the lock alone: if a try-lock on `service.lock`
/// fails, the service holds it and is alive, and status never says "not
/// running". Then `/ping` gets `ping_timeout`: any reply means "running";
/// no reply in time, or no connection at all (a service still starting, or
/// stalled), means "running (slow)". The pid in `service.json` is only
/// shown, never trusted, since it may belong to another process by now.
pub async fn status(home: &Path, ping_timeout: Duration) -> Result<Status, Error> {
    if !lock::is_held(&paths::lock_path(home))? {
        return Ok(Status {
            state: State::NotRunning,
            pid: None,
            version: None,
        });
    }
    let pid = std::fs::read(paths::service_json_path(home))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ServiceInfo>(&bytes).ok())
        .map(|info| info.pid);
    let (answered, version) = match Client::new(home) {
        Ok(client) => match client.ping(ping_timeout).await {
            Ok(body) => (
                true,
                body.get("version")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned),
            ),
            Err(CliError::Refused(_) | CliError::Service(_)) => (true, None),
            Err(_) => (false, None),
        },
        Err(_) => (false, None),
    };
    let state = if answered {
        State::Running
    } else {
        State::RunningSlow
    };
    Ok(Status {
        state,
        pid,
        version,
    })
}

/// `{code, detail}` for a failed command. These errors never involve page
/// content, so the detail includes the underlying cause.
fn error_line(e: &Error) -> String {
    let detail = match (e, std::error::Error::source(e)) {
        (Error::SocketPathTooLong { len, max }, _) => {
            format!("the socket path is {len} bytes; the limit is {max}")
        }
        (Error::AlreadyRunning, _) => "another service holds the lock on this home".to_owned(),
        (_, Some(cause)) => format!("{e}: {cause}"),
        (_, None) => e.to_string(),
    };
    json!({"code": e.code(), "detail": detail}).to_string()
}
