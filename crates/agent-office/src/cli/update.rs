//! `agent-office update [--check] [--channel stable|prerelease] [--to <version>]
//! [--mode off|notify|auto]`.
//!
//! `--mode` only sets the update mode, through the running service's
//! `/updates/mode` (after `--channel` through `/updates/settings`), since
//! turning on automatic installs takes the owner's Turn On in the dialog
//! the service shows. It never checks or installs, so it can't be given
//! with `--check` or `--to`. With the service stopped, or no home, it exits
//! 4 and opens nothing. A mode not confirmed is `not_confirmed`, exit 3.
//!
//! With the service running (it holds `<home>/service.lock`), the command
//! asks it over the socket: `--channel` through `/updates/settings`, then
//! `/updates/check` or `/updates/install`. An install the service has
//! swapped in answers `{restarting}`; the command then waits for `/ping` to
//! answer with that version.
//!
//! With the service stopped, the command works only on a home with an
//! installed service: the installed binary
//! (`~/Applications/Agent Office.app/Contents/MacOS/agent-office`) reports
//! a version and the LaunchAgent plist runs a service on this home.
//! Outside test hooks it
//! also has to be that binary, or a build of the version it reports, since
//! opening the store migrates it; any other build is refused with
//! `nothing_to_install` before anything is opened. It takes `service.lock`
//! itself, so no service starts under it, opens the store and runs the
//! installer's steps 1–4 (download, verify, preflight, record backup). Then
//! it boots the LaunchAgent job out, so launchd can't start the old binary
//! once the lock goes, writes `update-state.json` (with `from_schema` and
//! `starts: 0`, for the start guard), moves the installed app to
//! `<home>/updates/previous/Agent Office.app` (copying it across volumes,
//! or going on without a kept copy), and lets the lock go. Last it runs the
//! release app's own `agent-office service install`, which puts the new
//! app in place and starts the new service; that service records how the
//! install ended when it starts. If that install fails, the job is booted
//! out again, the kept app put back, and the old plist bootstrapped again
//! so the old service comes back.
//!
//! Prints one JSON line: `{mode}` for `--mode`; `{version, latest,
//! available, mode, channel, last_error, last_install, plist_outdated}` for
//! `--check` (`plist_outdated` is null with the service stopped, since only
//! a running installed service compares its plist); else `{installed}`.
//! Errors go to stderr as `{code, detail}`, exiting 3 for a refusal (and
//! `not_confirmed`), 1 for a failure and 4 when the service didn't answer
//! or didn't come back as the new version (`restart_timeout`).

use std::fs;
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
use crate::launchd::{self, Targets};
use crate::paths;
use crate::service::lock::{self, ServiceLock};
use crate::service::runner::RunnerConfig;
use crate::service::store_thread::{self, StoreHandle, now_ms};
use crate::update::config::VERSION_LIMIT;
use crate::update::error::{UpdateError, outcome};
use crate::update::install::{
    self, Caller, Installer, Prepared, ProgramCodesign, Request, release_binary,
};
use crate::update::start::{self, StateFile};
use crate::update::{self, LatestView, check, manifest};
use crate::version::VERSION;

/// How long the service may take to answer an install request: it runs
/// the check, the download, the checks, the preflight and the swap before
/// it answers. Their waits add up to 590 s: the installed binary's version
/// 10; up to 60 waiting for a timed check already fetching; the manifest
/// and its signature 30 each; the archive 120; three `tar` runs 60 each;
/// two `codesign` checks 30 each; the new binary's version 10; its
/// `service check` 60; and `lsregister` 30 in the swap. The two database
/// copies (`VACUUM INTO`, for the preflight and the record backup) have no
/// limit of their own; the 50 s left is for them. A request that runs out
/// means the service stopped answering.
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(640);

/// How long the service may take to answer a check: the manifest and its
/// signature, 30 s each, and a margin.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(70);

/// How long the service may take to answer a mode request: the dialog's
/// 70 s outer limit and a margin.
pub const MODE_TIMEOUT: Duration = Duration::from_secs(80);

/// Why the command's own path refuses a home.
const NO_SERVICE: &str = "no installed service in this home";

/// Why the command's own path refuses another build.
const NOT_INSTALLED_BUILD: &str = "run the installed agent-office";

/// Why `--mode` needs the running service.
const MODE_NEEDS_SERVICE: &str =
    "the update mode is set through the running service, which shows the confirm dialog";

/// Why `--mode auto` didn't apply: the dialog wasn't answered Turn On.
const MODE_DECLINED: &str = "Install Automatically wasn't turned on: it needs your Turn On \
     in the confirm dialog on the Mac";

/// Why `--mode auto` didn't apply: another dialog was on screen.
const MODE_DIALOG_OPEN: &str = "another confirm dialog is already open on the Mac; \
     try again once it's closed";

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
    /// Set the update mode through the running service. Install
    /// Automatically (`auto`) applies only once you press Turn On in the
    /// dialog it shows on your Mac.
    #[arg(
        long,
        value_parser = ["off", "notify", "auto"],
        conflicts_with_all = ["check", "to"]
    )]
    mode: Option<String>,
    /// Pick the update channel before anything else runs.
    #[arg(long, value_parser = ["stable", "prerelease"])]
    channel: Option<String>,
    /// Install this version: it must be the one the channel offers and newer
    /// than the installed one. Installs it even when it was set aside after
    /// a failed check.
    #[arg(long, value_name = "VERSION", value_parser = parse_to)]
    to: Option<String>,
}

/// `--to`: a semver version of at most 64 bytes, else a usage error.
fn parse_to(to: &str) -> Result<String, String> {
    if install::valid_to(to) {
        Ok(to.to_owned())
    } else {
        Err(format!(
            "expected a semver version of at most {} bytes",
            install::MAX_TO_LEN
        ))
    }
}

pub async fn run(args: UpdateArgs, client: &Client, home: &Path) -> Result<(), CliError> {
    // First, so `--mode` never reaches the command's own path.
    if let Some(mode) = &args.mode {
        return set_mode(args.channel.as_deref(), mode, client, home).await;
    }
    // No service has run on a home that doesn't exist.
    if !home.is_dir() {
        return Err(no_service());
    }
    let lock_path = paths::lock_path(home);
    // A held lock means a running service; the probe creates no file.
    if lock::is_held(&lock_path).map_err(|e| CliError::Update(UpdateError::Core(e.into())))? {
        return running(args, client, home).await;
    }
    // Checked before the lock is taken, so a refusal creates nothing; it
    // reads only files, and the lock still guards every step after it.
    let (targets, installed) = service_here(home).await?;
    // The own path opens the live store with this build, which migrates
    // it to this build's schema; another build (a newer CLI run from
    // elsewhere) could leave a database the installed service refuses.
    if !installed_build(&targets, &installed) {
        return Err(CliError::Update(UpdateError::NothingToInstall(
            NOT_INSTALLED_BUILD.to_owned(),
        )));
    }
    match lock::acquire(&lock_path) {
        Ok(service_lock) => stopped(args, home, service_lock, targets).await,
        // A service started since the probe.
        Err(ao_core::Error::AlreadyRunning) => running(args, client, home).await,
        Err(e) => Err(CliError::Update(e.into())),
    }
}

// ---- The mode ----

/// `--mode`: the channel first when given, then the mode, both through the
/// running service. Nothing is opened when the service isn't running.
async fn set_mode(
    channel: Option<&str>,
    mode: &str,
    client: &Client,
    home: &Path,
) -> Result<(), CliError> {
    let running = home.is_dir()
        && lock::is_held(&paths::lock_path(home))
            .map_err(|e| CliError::Update(UpdateError::Core(e.into())))?;
    if !running {
        return Err(CliError::Unreachable(MODE_NEEDS_SERVICE.to_owned()));
    }
    if let Some(channel) = channel {
        client
            .post("/updates/settings", &json!({ "channel": channel }))
            .await?;
    }
    let reply = Client::new(home)?
        .with_timeout(MODE_TIMEOUT)
        .post("/updates/mode", &json!({ "mode": mode }))
        .await?;
    if reply["confirmed"] == true {
        return emit(&json!({ "mode": reply["mode"] }));
    }
    let detail = if reply["dialog_open"] == true {
        MODE_DIALOG_OPEN
    } else {
        MODE_DECLINED
    };
    Err(CliError::Update(UpdateError::NotConfirmed(
        detail.to_owned(),
    )))
}

// ---- The service is running ----

async fn running(args: UpdateArgs, client: &Client, home: &Path) -> Result<(), CliError> {
    if let Some(channel) = &args.channel {
        client
            .post("/updates/settings", &json!({ "channel": channel }))
            .await?;
    }
    if args.check {
        let reply = Client::new(home)?
            .with_timeout(CHECK_TIMEOUT)
            .post("/updates/check", &json!({}))
            .await?;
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
        .ok_or_else(|| {
            CliError::Service(json!({
                "code": "unexpected_reply",
                "detail": "the install reply named no version",
            }))
        })?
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
    /// Steps 1–4 passed, the job is booted out, `update-state.json` is
    /// written and the installed app moved aside: the verified release
    /// folder, whose `service install` comes next, its version, and whether
    /// the installed app was kept (and so is to be put back on a failure).
    Ready {
        release: PathBuf,
        to: String,
        kept: bool,
    },
}

/// Holds `service_lock` while the command's own steps run on the store,
/// then lets it go (the service the release's install starts takes it)
/// before running that install. `targets` are the installed service's,
/// as [`service_here`] found them before the lock was taken.
async fn stopped(
    args: UpdateArgs,
    home: &Path,
    service_lock: ServiceLock,
    targets: Targets,
) -> Result<(), CliError> {
    owner_only();
    let grace = RunnerConfig::from_env().grace;
    let (store, _bus, orphans) =
        store_thread::start_counting(paths::db_path(home), false, grace, host::default_host())
            .await
            .map_err(|e| CliError::Update(e.into()))?;
    // After the orphans' SIGKILL timers started, so the wait below never
    // ends before them.
    let opened = tokio::time::Instant::now();
    let launchctl = install::launchctl_for(&update::config::UpdateConfig::from_env());
    let own = own_steps(args, home, &store, &targets, &launchctl).await;
    // Every write, queued ones included, has run before the lock goes; the
    // installer's handles on the store are gone with `own_steps`.
    let _ = store.run(|_| Ok(())).await;
    drop(store);
    drop(service_lock);
    let result = match own.map_err(CliError::Update) {
        Ok(Own::Checked(line)) => emit(&line),
        Ok(Own::Ready { release, to, kept }) => match service_install(&release).await {
            Ok(()) => emit(&json!({ "installed": to })),
            Err(e) => {
                bootstrap_again(&launchctl, &targets, kept);
                Err(e)
            }
        },
        Err(e) => Err(e),
    };
    // Opening the store ended the processes of runs left open, as a
    // service start does; their SIGKILL comes from this process after the
    // grace, so it stays alive until then.
    if orphans > 0 {
        tokio::time::sleep_until(opened + grace).await;
    }
    result
}

/// The service's install targets and the installed binary's version when
/// this home has an installed service: the installed binary
/// ([`Targets::installed_binary`]) reports a version, and the LaunchAgent
/// plist exists and runs a service on this home. Anything else is `nothing_to_install`, since the release's
/// `service install` would make a service here or move the one
/// LaunchAgent to this home.
async fn service_here(home: &Path) -> Result<(Targets, String), CliError> {
    let targets = Targets::for_home(home.to_owned()).map_err(|e| CliError::Update(e.into()))?;
    let installed = install::binary_version(&targets.installed_binary(), VERSION_LIMIT, None)
        .await
        .ok_or_else(no_service)?;
    let plist_home = fs::read_to_string(targets.plist())
        .ok()
        .and_then(|text| launchd::plist_home(&text))
        .ok_or_else(no_service)?;
    if !same_dir(&plist_home, home) {
        return Err(no_service());
    }
    Ok((targets, installed))
}

/// Whether this process may run the own path for `targets`: it is the
/// installed binary (canonicalised, as the service's swap requires), or it
/// carries the version that binary reports (`installed`).
/// Under test hooks, whose tests run the build from `target/` against a
/// stand-in installed binary, any build may, as the service's swap rule
/// has it.
fn installed_build(targets: &Targets, installed: &str) -> bool {
    update::config::UpdateConfig::from_env().test_hooks
        || installed == VERSION
        || start::running_installed(targets)
}

/// Whether two paths name the same folder, links resolved where they can
/// be.
fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn no_service() -> CliError {
    CliError::Update(UpdateError::NothingToInstall(NO_SERVICE.to_owned()))
}

async fn own_steps(
    args: UpdateArgs,
    home: &Path,
    store: &StoreHandle,
    targets: &Targets,
    launchctl: &install::LaunchctlFactory,
) -> Result<Own, UpdateError> {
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
        let setting = store
            .run(move |s| s.update_setting(prerelease_build))
            .await?;
        // Only a running installed service compares its plist.
        return Ok(Own::Checked(json!({
            "version": version,
            "latest": latest,
            "available": available,
            "mode": setting.mode,
            "channel": setting.channel,
            "last_error": state.last_error,
            "last_install": state.last_install,
            "plist_outdated": null,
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
    // So launchd can't start the old binary once the lock goes. Not loaded
    // is fine, as in `service install`.
    let Some(mut job) = launchctl() else {
        tracing::warn!("no launchctl stand-in under test hooks: the install stops");
        if let Err(se) = guard.finish(outcome::SWAP_FAILED).await {
            tracing::error!(code = se.code(), "recording the install's end failed");
        }
        return Err(UpdateError::SwapFailed(
            "no launchctl stand-in under test hooks".to_owned(),
        ));
    };
    let _ = job.bootout();
    launchd::wait_until_unloaded(job.as_mut());
    let state = StateFile {
        from: guard.from().to_owned(),
        to: manifest.version.clone(),
        started_ms: now_ms(),
        auto: false,
        from_schema: update::guard::schema_now(home),
        starts: 0,
        ..StateFile::default()
    };
    if let Err(e) = start::write_state_file(home, &state) {
        tracing::warn!(kind = ?e.kind(), "the update state file couldn't be written");
        if let Err(se) = guard.finish(outcome::SWAP_FAILED).await {
            tracing::error!(code = se.code(), "recording the install's end failed");
        }
        bootstrap_again(launchctl, targets, false);
        return Err(UpdateError::SwapFailed(
            "the update state file couldn't be written".to_owned(),
        ));
    }
    let kept = keep_installed_app(
        targets,
        update::config::UpdateConfig::from_env().cross_volume,
    );
    // The new service records how this ended, from the state file. The
    // update lock stays held until this process exits.
    guard.disarm();
    Ok(Own::Ready {
        release,
        to: state.to,
        kept,
    })
}

/// Moves the installed app to `<home>/updates/previous/Agent Office.app`
/// for the start guard, replacing any copy kept before: one rename, or
/// across volumes (or with `cross`, the test hook) a copy and then the
/// removal of the installed app. Whether it was kept; when it wasn't, the
/// install goes on without a kept copy (fail-forward), and the installed
/// app stays wherever it still is.
fn keep_installed_app(targets: &Targets, cross: bool) -> bool {
    let previous = update::guard::previous_dir(&targets.home);
    let kept = update::guard::previous_app(&targets.home);
    let installed = targets.app();
    if let Err(e) = launchd::remove_any(&previous) {
        tracing::warn!(kind = ?e.kind(), "an earlier kept app couldn't be removed; going on without one");
        update::guard::never_arm(&targets.home);
        return false;
    }
    if !installed.is_dir() {
        return false;
    }
    if let Err(e) = fs::create_dir_all(&previous) {
        tracing::warn!(kind = ?e.kind(), "the installed app couldn't be kept; going on without it");
        return false;
    }
    if !cross && fs::rename(&installed, &kept).is_ok() {
        return true;
    }
    if let Err(e) = launchd::copy_tree(&installed, &kept) {
        tracing::warn!(kind = ?e.kind(), "the installed app couldn't be kept; going on without it");
        // A copy that may be partial is never put back, nor armed on.
        let _ = launchd::remove_any(&previous);
        update::guard::never_arm(&targets.home);
        return false;
    }
    // Kept whole; whatever is left in place, the release's install swaps
    // out.
    if let Err(e) = launchd::remove_any(&installed) {
        tracing::warn!(kind = ?e.kind(), "the installed app couldn't be removed after keeping it");
    }
    true
}

/// Loads the LaunchAgent plist again after the job was booted out and the
/// install didn't go through, so the service on disk comes back: first boots
/// the job out again and waits until it is unloaded (the release's install
/// may have loaded it), then, when the installed app was `kept`, puts it
/// back (a swap when the release's install placed a new app, a rename
/// otherwise), so the plist has its program. Best effort: a failure only
/// warns.
fn bootstrap_again(launchctl: &install::LaunchctlFactory, targets: &Targets, kept: bool) {
    let Some(mut job) = launchctl() else { return };
    let _ = job.bootout();
    launchd::wait_until_unloaded(job.as_mut());
    if kept && let Err(e) = update::guard::put_back(targets, job.as_mut()) {
        tracing::warn!(kind = ?e.kind(), "the kept app couldn't be put back");
    }
    if let Err(e) = launchd::bootstrap_with_retry(job.as_mut(), &targets.plist()) {
        tracing::warn!(exit = ?e.exit, "bootstrapping the service again failed");
        super::warn(
            &json!({"warning": "the service couldn't be started again; run agent-office service install"})
                .to_string(),
        );
    }
}

/// Runs the release app's `agent-office service install`, the manual
/// install, which copies the app into place,
/// with this command's environment. Its report line is not passed on; its
/// warnings on stderr are. A failure is `swap_failed`, and
/// `update-state.json` stays for the next start to record.
async fn service_install(release: &Path) -> Result<(), CliError> {
    let binary = release_binary(release);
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
