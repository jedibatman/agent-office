//! The service: one process per home that owns the store and serves the
//! agent API on an owner-only Unix socket, and `/healthz`, the browser API
//! and the app shell on loopback TCP.

pub mod agent_api;
pub mod auth;
pub mod browser_api;
pub mod browser_auth;
pub mod dialog;
pub mod lock;
pub mod notify;
pub mod process;
pub mod runner;
pub mod shell;
pub mod store_thread;
pub mod waiters;

use std::fs;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ao_core::Error;
use tokio::net::{TcpListener, UnixListener};
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::MissedTickBehavior;

use crate::host;
use crate::paths::{self, ServiceInfo};
pub use agent_api::status_for;
use store_thread::{StoreHandle, now_ms};

/// The default loopback port.
pub const DEFAULT_PORT: u16 = 4790;
/// Ports the service never uses.
pub const RESERVED_PORTS: std::ops::RangeInclusive<u16> = 4700..=4741;
/// How often expired leases are returned to Held.
pub const SWEEP_INTERVAL: Duration = Duration::from_secs(5);
/// How often finished answers past their retention, idle browser sessions,
/// spent pairing codes and closed runs past theirs are pruned.
pub const PRUNE_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Settings read from the environment at start.
struct Config {
    port: u16,
    sweep: Duration,
    prune: Duration,
    hooks: bool,
}

impl Config {
    fn from_env() -> Result<Self, Error> {
        let port = match std::env::var("AGENT_OFFICE_PORT") {
            Ok(v) => v.parse::<u16>().map_err(|_| {
                Error::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "AGENT_OFFICE_PORT is not a port number",
                ))
            })?,
            Err(_) => DEFAULT_PORT,
        };
        if RESERVED_PORTS.contains(&port) {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "ports 4700-4741 are reserved",
            )));
        }
        // Shorter lease sweep and prune intervals, intended for tests (read
        // in every build).
        let sweep = interval_override("AGENT_OFFICE_SWEEP_MS", SWEEP_INTERVAL);
        let prune = interval_override("AGENT_OFFICE_PRUNE_MS", PRUNE_INTERVAL);
        Ok(Self {
            port,
            sweep,
            prune,
            hooks: hooks_requested(),
        })
    }
}

/// A positive number of milliseconds from `var`, or `default`.
fn interval_override(var: &str, default: Duration) -> Duration {
    std::env::var(var)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map_or(default, Duration::from_millis)
}

/// Test hooks are switched on by `AGENT_OFFICE_TEST_HOOKS=1`, and only in
/// debug builds; a release build never reads the variable.
#[cfg(debug_assertions)]
pub(crate) fn hooks_requested() -> bool {
    std::env::var("AGENT_OFFICE_TEST_HOOKS").as_deref() == Ok("1")
}

#[cfg(not(debug_assertions))]
pub(crate) fn hooks_requested() -> bool {
    false
}

/// How the service stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// SIGTERM or SIGINT.
    Signal,
    /// An update was swapped in; launchd starts the new binary.
    UpdateRestart,
}

/// The exit code for [`Stopped::UpdateRestart`] (`EX_TEMPFAIL`): launchd's
/// KeepAlive starts the new binary.
pub const UPDATE_RESTART_EXIT: u8 = 75;

/// How long the service keeps serving after an install asks for the
/// restart, so the install's answer reaches its caller.
const RESTART_FLUSH: Duration = Duration::from_millis(300);

/// Runs the service in the foreground until it is killed, until SIGTERM or
/// SIGINT ([`Stopped::Signal`], the process exits 0), or until an update
/// has been swapped in ([`Stopped::UpdateRestart`], exit 75). Start-up
/// order:
/// 1. take the lock on `<home>/service.lock`, or fail with `AlreadyRunning`;
/// 2. remove any stale socket;
/// 3. write the socket token atomically;
/// 4. bind the socket, mode 0600;
/// 5. bind TCP and write `service.json` with the actual port and pid;
/// 6. start the store thread, whose first actions are ending the processes
///    of open runs left behind and closing those runs (6a), then clearing
///    `installing` and recording how the last update swap ended, then the
///    lease sweeper and the hourly prune, then the reopen runner, the
///    notifier, the update start-up checks (with the after-install notice),
///    the update checker (with its notices) and the automatic installs,
///    then serve.
///
/// On SIGTERM, SIGINT or an update restart it SIGTERMs every running run's
/// process group, SIGKILLs any still alive after the runner's grace, and
/// returns; the next start closes those runs as `service-restarted`.
pub fn run(home: &Path) -> Result<Stopped, Error> {
    let config = Config::from_env()?;
    let socket = paths::socket_path(home)?;
    // Everything the service creates is owner-only.
    // SAFETY: umask has no preconditions; it only sets the process mask.
    unsafe {
        libc::umask(0o077);
    }
    fs::create_dir_all(home)?;
    fs::set_permissions(home, fs::Permissions::from_mode(0o700))?;

    let _lock = lock::acquire(&paths::lock_path(home))?;
    remove_stale_socket(&socket)?;
    let token = auth::new_token()?;
    paths::write_private(&paths::token_path(home), token.as_bytes())?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let served = runtime.block_on(serve(home, &socket, token, config));
    // Don't wait on blocking work (a liveness check) past a moment.
    runtime.shutdown_timeout(Duration::from_secs(1));
    served
}

async fn serve(
    home: &Path,
    socket: &Path,
    token: String,
    config: Config,
) -> Result<Stopped, Error> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let unix = UnixListener::bind(socket)?;
    fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;

    let tcp = TcpListener::bind(("127.0.0.1", config.port))
        .await
        .map_err(|e| {
            std::io::Error::new(
                e.kind(),
                format!("can't bind 127.0.0.1:{}: {e}", config.port),
            )
        })?;
    let port = tcp.local_addr()?.port();
    let info = ServiceInfo {
        port,
        pid: std::process::id(),
    };
    let json = serde_json::to_vec(&info).map_err(std::io::Error::other)?;
    paths::write_private(&paths::service_json_path(home), &json)?;

    let runner_config = runner::RunnerConfig::from_env();
    // The host exists before the store thread, whose orphan cleanup uses it.
    let host = host::default_host();
    let (store, bus) = store_thread::start(
        paths::db_path(home),
        config.hooks,
        runner_config.grace,
        Arc::clone(&host),
    )
    .await?;
    let restarted = crate::update::start::before_serving(&store, home).await?;
    spawn_timer(store.clone(), config.sweep, "lease_sweep", |s| {
        let expired = s.expire_leases(now_ms())?;
        if expired > 0 {
            tracing::info!(expired, "leases expired");
        }
        Ok(())
    });
    spawn_timer(store.clone(), config.prune, "prune", |s| {
        let now = now_ms();
        // Each prune runs even if the other fails.
        let answers = s.prune(now).map(|pruned| {
            if pruned > 0 {
                tracing::info!(pruned, "finished answers pruned");
            }
        });
        let browser = s.prune_browser(now).map(|pruned_browser| {
            if pruned_browser > 0 {
                tracing::info!(pruned_browser, "browser sessions and pairing codes pruned");
            }
        });
        let runs = s.prune_runs(now).map(|pruned_runs| {
            if pruned_runs > 0 {
                tracing::info!(pruned_runs, "closed runs pruned");
            }
        });
        answers.and(browser).and(runs)
    });
    let runner = runner::spawn(store.clone(), bus.clone(), runner_config, host);
    let notifier = notify::notifier_from_env(home);
    notify::spawn_notifier(store.clone(), bus.clone(), Arc::clone(&notifier));
    let updates = crate::update::start::after_notifier(
        store.clone(),
        home,
        runner.clone(),
        notifier,
        restarted,
    );
    let restart = updates.restart().clone();

    let auth = Arc::new(auth::Auth {
        uid: auth::own_uid(),
        token,
    });
    let state = agent_api::AppState {
        store,
        bus,
        waiters: waiters::Waiters::default(),
        runner: runner.clone(),
        dialog: dialog::dialog_program_from_env(),
        updates,
    };
    let tcp_app = agent_api::tcp_router(state.clone(), port);
    let socket_app =
        agent_api::socket_router(state, auth).into_make_service_with_connect_info::<auth::Peer>();
    tracing::info!(port, pid = info.pid, "service started");
    let served = tokio::select! {
        served = async {
            tokio::try_join!(async { axum::serve(unix, socket_app).await }, async {
                axum::serve(tcp, tcp_app).await
            },)
        } => served.map(|_| Stopped::Signal),
        _ = terminate.recv() => Ok(Stopped::Signal),
        _ = interrupt.recv() => Ok(Stopped::Signal),
        () = async {
            restart.wait().await;
            tokio::time::sleep(RESTART_FLUSH).await;
        } => Ok(Stopped::UpdateRestart),
    };
    tracing::info!("service stopping");
    runner.shutdown().await;
    Ok(served?)
}

/// Removes a socket left by an earlier run. Only a socket is removed; the
/// lock is held, so no live service is using it.
fn remove_stale_socket(socket: &Path) -> Result<(), Error> {
    match fs::symlink_metadata(socket) {
        Ok(meta) if meta.file_type().is_socket() => Ok(fs::remove_file(socket)?),
        Ok(_) => Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "the socket path is taken by something that is not a socket",
        ))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Runs `job` on the store thread every `every`, starting now. A failure is
/// logged by code and the timer carries on.
fn spawn_timer(
    store: StoreHandle,
    every: Duration,
    name: &'static str,
    job: fn(&ao_core::Store) -> Result<(), Error>,
) {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(every);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            if let Err(e) = store.run(job).await {
                tracing::error!(job = name, code = e.code(), "store job failed");
            }
        }
    });
}
