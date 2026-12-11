//! `agent-office update [--check] [--channel stable|prerelease] [--to <version>]`.
//!
//! With the service running (it holds `<home>/service.lock`), the command
//! asks it over the socket: `--channel` through `/updates/settings`, then
//! `/updates/check` or `/updates/install`. An install the service has
//! swapped in answers `{restarting}`; the command then waits for `/ping` to
//! answer with that version.
//!
//! With the service stopped, the command takes `service.lock` itself, so no
//! service starts under it, opens the store and runs the installer's steps
//! 1–4 (download, verify, preflight, record backup), writes
//! `update-state.json`, and lets the lock go. Then it runs the release's
//! own `bin/agent-office service install`, which puts the new binary in
//! place and starts the new service; that service records how the install
//! ended when it starts.
//!
//! Prints one JSON line: `{version, latest, available}` for `--check`, else
//! `{installed}`. Errors go to stderr as `{code, detail}`, exiting 3 for a
//! refusal, 1 for a failure and 4 when the service didn't answer or didn't
//! come back as the new version (`restart_timeout`).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use ao_core::updates::UpdateChannel;
use clap::Args;
use serde_json::{Value, json};

use super::client::Client;
use super::{CliError, emit};
use crate::host;
use crate::paths;
use crate::service::lock::{self, ServiceLock};
use crate::service::runner::RunnerConfig;
use crate::service::store_thread::{self, StoreHandle, now_ms};
use crate::update::error::{UpdateError, outcome};
use crate::update::install::{Caller, Installer, Prepared, ProgramCodesign, Request};
use crate::update::start::{self, StateFile};
use crate::update::{self, LatestView, check, manifest};
use crate::version::VERSION;

/// How long the service may take to answer an install request: it runs
/// the download, the checks and the preflight before it answers.
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(300);

/// How long the command waits for the service to come back as the new
/// version once it has answered `{restarting}`.
pub const RESTART_WAIT: Duration = Duration::from_secs(60);

/// How often `/ping` is asked while waiting for the new version.
const PING_EVERY: Duration = Duration::from_millis(200);

#[derive(Args)]
pub struct UpdateArgs {
    /// Only check for a newer release and print what was found.
    #[arg(long, conflicts_with = "to")]
    check: bool,
    /// Pick the update channel before anything else runs.
    #[arg(long, value_parser = ["stable", "prerelease"])]
    channel: Option<String>,
    /// Install this version: it must be the one the channel offers and newer
    /// than the installed one. Installs it even when it was set aside after
    /// a failed check.
    #[arg(long, value_name = "VERSION")]
    to: Option<String>,
}

pub async fn run(args: UpdateArgs, client: &Client, home: &Path) -> Result<(), CliError> {
    // A home no service has started on has no lock file yet.
    if !home.exists() {
        owner_only();
        fs::create_dir_all(home).map_err(io)?;
        fs::set_permissions(home, fs::Permissions::from_mode(0o700)).map_err(io)?;
    }
    match lock::acquire(&paths::lock_path(home)) {
        Ok(service_lock) => stopped(args, home, service_lock).await,
        Err(ao_core::Error::AlreadyRunning) => running(args, client, home).await,
        Err(e) => Err(CliError::Update(e.into())),
    }
}

// ---- The service is running ----

async fn running(args: UpdateArgs, client: &Client, home: &Path) -> Result<(), CliError> {
    if let Some(channel) = &args.channel {
        client
            .post("/updates/settings", &json!({ "channel": channel }))
            .await?;
    }
    if args.check {
        let reply = client.post("/updates/check", &json!({})).await?;
        return emit(&reply);
    }
    let body = match &args.to {
        Some(to) => json!({ "to": to }),
        None => json!({}),
    };
    let reply = Client::new(home)?
        .with_timeout(INSTALL_TIMEOUT)
        .post("/updates/install", &body)
        .await?;
    let to = reply["restarting"]
        .as_str()
        .ok_or_else(|| CliError::Service(json!({"code": "unexpected_reply"})))?
        .to_owned();
    wait_for_version(client, &to, restart_wait()).await?;
    emit(&json!({ "installed": to }))
}

/// Waits up to `limit` for `/ping` to answer with `version`. A service
/// still on the old version, or not answering yet, is asked again.
async fn wait_for_version(client: &Client, version: &str, limit: Duration) -> Result<(), CliError> {
    let deadline = tokio::time::Instant::now() + limit;
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return Err(CliError::Update(UpdateError::RestartTimeout(format!(
                "the service didn't come back as {version} within {} s",
                limit.as_secs_f64()
            ))));
        }
        if let Ok(body) = client.ping(left.min(Duration::from_secs(2))).await
            && body["version"].as_str() == Some(version)
        {
            return Ok(());
        }
        tokio::time::sleep(PING_EVERY.min(left)).await;
    }
}

/// [`RESTART_WAIT`], or in debug builds under test hooks
/// `AGENT_OFFICE_TEST_UPDATE_WAIT_MS` when set.
fn restart_wait() -> Duration {
    #[cfg(debug_assertions)]
    if crate::service::hooks_requested()
        && let Some(ms) = std::env::var("AGENT_OFFICE_TEST_UPDATE_WAIT_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|ms| *ms > 0)
    {
        return Duration::from_millis(ms);
    }
    RESTART_WAIT
}

// ---- The service is stopped ----

/// What the command's own steps came to, under `service.lock`.
enum Own {
    /// `--check`: the line to print.
    Checked(Value),
    /// Steps 1–4 passed and `update-state.json` is written: the verified
    /// release folder, whose `service install` comes next, and its version.
    Ready { release: PathBuf, to: String },
}

/// Holds `service_lock` while the command's own steps run on the store,
/// then lets it go (the service the release's install starts takes it)
/// before running that install.
async fn stopped(args: UpdateArgs, home: &Path, service_lock: ServiceLock) -> Result<(), CliError> {
    owner_only();
    let (store, _bus) = store_thread::start(
        paths::db_path(home),
        false,
        RunnerConfig::from_env().grace,
        host::default_host(),
    )
    .await
    .map_err(|e| CliError::Update(e.into()))?;
    let own = own_steps(args, home, &store).await;
    // Every write, queued ones included, has run before the lock goes; the
    // installer's handles on the store are gone with `own_steps`.
    let _ = store.run(|_| Ok(())).await;
    drop(store);
    drop(service_lock);
    match own.map_err(CliError::Update)? {
        Own::Checked(line) => emit(&line),
        Own::Ready { release, to } => {
            service_install(&release).await?;
            emit(&json!({ "installed": to }))
        }
    }
}

async fn own_steps(args: UpdateArgs, home: &Path, store: &StoreHandle) -> Result<Own, UpdateError> {
    let prerelease_build = update::prerelease_build();
    if let Some(channel) = &args.channel {
        let channel: UpdateChannel = channel.parse()?;
        store
            .run(move |s| s.set_update_setting(None, Some(channel), now_ms(), prerelease_build))
            .await?;
    }
    let checker = check::build_checker(store.clone());
    let codesign = ProgramCodesign::for_config(checker.config());
    let installer = Installer::new(Arc::clone(&checker), codesign, home.to_owned(), false);
    if args.check {
        let state = checker.check_now().await?;
        let version = installer
            .installed_version()
            .await
            .unwrap_or_else(|| VERSION.to_owned());
        let available = state
            .latest
            .as_ref()
            .is_some_and(|l| manifest::available(&l.version, &version, &state.skipped));
        let latest = state.latest.map(|l| LatestView {
            version: l.version,
            url: l.url,
        });
        return Ok(Own::Checked(json!({
            "version": version,
            "latest": latest,
            "available": available,
        })));
    }
    let Prepared {
        guard,
        manifest,
        release,
    } = installer
        .prepare(Request {
            to: args.to,
            caller: Caller::Asked,
        })
        .await?;
    let state = StateFile {
        from: guard.from().to_owned(),
        to: manifest.version.clone(),
        started_ms: now_ms(),
        auto: false,
    };
    if let Err(e) = start::write_state_file(home, &state) {
        tracing::warn!(kind = ?e.kind(), "the update state file couldn't be written");
        if let Err(se) = guard.finish(outcome::SWAP_FAILED).await {
            tracing::error!(code = se.code(), "recording the install's end failed");
        }
        return Err(UpdateError::SwapFailed(
            "the update state file couldn't be written".to_owned(),
        ));
    }
    // The new service records how this ended, from the state file. The
    // update lock stays held until this process exits.
    guard.disarm();
    Ok(Own::Ready {
        release,
        to: state.to,
    })
}

/// Runs `<release>/bin/agent-office service install`, the manual install,
/// with this command's environment. Its report line is not passed on; its
/// warnings on stderr are. A failure is `swap_failed`, and
/// `update-state.json` stays for the next start to record.
async fn service_install(release: &Path) -> Result<(), CliError> {
    let binary = release.join("bin").join("agent-office");
    let out = tokio::process::Command::new(&binary)
        .args(["service", "install"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .await;
    let failed = |why: String| CliError::Update(UpdateError::SwapFailed(why));
    match out {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(failed(format!(
            "the release's service install failed ({})",
            out.status
        ))),
        Err(e) => Err(failed(format!(
            "the release's service install couldn't be run ({})",
            e.kind()
        ))),
    }
}

/// Everything the command creates on its own path is owner-only, as the
/// service's files are.
fn owner_only() {
    // SAFETY: umask has no preconditions; it only sets the process mask.
    unsafe {
        libc::umask(0o077);
    }
}

fn io(e: std::io::Error) -> CliError {
    CliError::Update(UpdateError::Core(ao_core::Error::Io(e)))
}
