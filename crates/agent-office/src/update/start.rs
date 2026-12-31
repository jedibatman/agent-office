//! What every start does about updates (add-self-update D4 step 8).
//!
//! Before anything is served, [`before_serving`] clears `installing`,
//! records how the last swap ended from `<home>/update-state.json` and
//! deletes that file, and prunes `<home>/updates/`. After the notifier has
//! started, [`after_notifier`] posts how an automatic install ended when
//! one made this start (add-self-update D8), compares the plist
//! (add-self-update D7), brings the installed integration to this version
//! in the background when this is the installed binary, and starts the
//! checker (with its notices) and the automatic loop.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ao_core::Error;
use ao_core::updates::LastInstall;
use serde::{Deserialize, Serialize};

use super::Updates;
use super::auto;
use super::check;
use super::error::outcome;
use super::install::{Installer, ProgramCodesign, Restart, RunHold};
use super::notice::{self, Noticed};
use crate::host::{self, HostTools};
use crate::launchd::{self, Targets};
use crate::paths;
use crate::service::notify::Notifier;
use crate::service::runner::RunnerHandle;
use crate::service::store_thread::{StoreHandle, now_ms};
use crate::version::VERSION;

/// How many version folders `<home>/updates/` keeps.
pub const UPDATES_KEPT: usize = 2;

/// `<home>/update-state.json`: written by the swap just before the app,
/// read and deleted by the next start that reaches serving. The start
/// guard's fields ([`super::guard`]) default when missing, and unknown
/// fields are ignored, so older and newer builds read each other's files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateFile {
    pub from: String,
    pub to: String,
    pub started_ms: i64,
    pub auto: bool,
    /// The old build's `user_version`, read at swap time; without it the
    /// guard never arms.
    #[serde(default)]
    pub from_schema: Option<u32>,
    /// Starts of `to` that didn't reach serving, counted by the guard.
    #[serde(default)]
    pub starts: u32,
    /// Written by the new build just before it puts the previous app back.
    #[serde(default)]
    pub reverted: Option<Reverted>,
    /// Why the new build couldn't start and wasn't put back.
    #[serde(default)]
    pub start_failed: Option<StartFailed>,
}

/// Why the start guard put the previous app back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reverted {
    /// A code: the failed start's error code, `panic`, or `unserved_starts`.
    pub reason: String,
}

/// A start the guard couldn't undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartFailed {
    /// A code: the failed start's error code, or `revert_failed`.
    pub reason: String,
    /// The `user_version` read when it failed, when one could be read.
    #[serde(default)]
    pub schema: Option<u32>,
    /// Whether its one notice has been posted.
    #[serde(default)]
    pub notified: bool,
}

/// What a start found in `update-state.json`: the file, and whether this
/// build is the version it installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restarted {
    pub file: StateFile,
    pub installed: bool,
}

pub fn state_file_path(home: &Path) -> PathBuf {
    home.join("update-state.json")
}

/// Writes `state` to `<home>/update-state.json` (temp file and rename,
/// owner-only).
pub fn write_state_file(home: &Path, state: &StateFile) -> io::Result<()> {
    let json = serde_json::to_vec(state).map_err(io::Error::other)?;
    paths::write_atomic(&state_file_path(home), &json, 0o600)
}

/// `<home>/update-state.json`, when it is there and parses.
pub fn read_state_file(home: &Path) -> Option<StateFile> {
    let bytes = fs::read(state_file_path(home)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// On the store thread, before any request: clears `installing` and, when
/// `update-state.json` is there, records `installed` if this build is its
/// `to`, else `not_applied` (one write; an automatic install that didn't
/// take, or one the start guard put back, also sets its version aside in
/// it), then deletes the file. A
/// garbled file records nothing and is deleted too. Then keeps the newest
/// [`UPDATES_KEPT`] folders in `<home>/updates/`. Answers what the file
/// held, for the after-install notice.
pub async fn before_serving(store: &StoreHandle, home: &Path) -> Result<Option<Restarted>, Error> {
    let path = state_file_path(home);
    let bytes = match fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => {
            tracing::warn!(kind = ?e.kind(), "the update state file couldn't be read");
            None
        }
    };
    let file = bytes.as_deref().and_then(|bytes| {
        let parsed = serde_json::from_slice::<StateFile>(bytes).ok();
        if parsed.is_none() {
            tracing::warn!("the update state file is garbled; nothing recorded");
        }
        parsed
    });
    let ended = file.as_ref().map(|f| LastInstall {
        from: f.from.clone(),
        to: Some(f.to.clone()),
        outcome: if f.to == VERSION {
            outcome::INSTALLED
        } else {
            outcome::NOT_APPLIED
        }
        .to_owned(),
        ms: now_ms(),
    });
    if let Some(ended) = &ended {
        tracing::info!(to = ?ended.to, outcome = %ended.outcome, "update restart recorded");
    }
    let restarted = file.map(|file| Restarted {
        installed: file.to == VERSION,
        file,
    });
    // An automatic install that didn't take, or any the start guard put
    // back, is set aside.
    let aside = restarted
        .as_ref()
        .filter(|r| (r.file.auto || r.file.reverted.is_some()) && !r.installed)
        .map(|r| r.file.to.clone());
    store
        .run(move |s| {
            match (ended, aside) {
                (Some(ended), Some(version)) => s.finish_install_setting_aside(ended, &version),
                (Some(ended), None) => s.finish_install(ended),
                (None, _) => s.clear_installing(),
            }
            .map(|_| ())
        })
        .await?;
    if bytes.is_some()
        && let Err(e) = fs::remove_file(&path)
        && e.kind() != io::ErrorKind::NotFound
    {
        tracing::error!(kind = ?e.kind(), "removing the update state file failed");
    }
    if let Err(e) = prune_updates(&home.join("updates"), UPDATES_KEPT) {
        tracing::warn!(kind = ?e.kind(), "pruning old update folders failed");
    }
    Ok(restarted)
}

/// Keeps the newest `kept` version folders in `dir`, by version; removes
/// the rest. Anything not named as a version is left alone.
fn prune_updates(dir: &Path, kept: usize) -> io::Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut versions = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        if let Some(v) = entry
            .file_name()
            .to_str()
            .and_then(|n| semver::Version::parse(n).ok())
        {
            versions.push((v, entry.path()));
        }
    }
    versions.sort_by(|a, b| b.0.cmp_precedence(&a.0).then_with(|| b.0.cmp(&a.0)));
    for (_, path) in versions.into_iter().skip(kept) {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

/// Whether the running executable is the installed binary of `t`
/// ([`Targets::installed_binary`], inside the installed app), both
/// canonicalised: dev runs and test services started from the build folder
/// aren't.
pub fn running_installed(t: &Targets) -> bool {
    let Ok(exe) = std::env::current_exe().and_then(fs::canonicalize) else {
        return false;
    };
    fs::canonicalize(t.installed_binary()).is_ok_and(|installed| installed == exe)
}

/// Whether the plist on disk is other than what install would write now
/// for `t`, with the `PATH` this service was started with.
fn plist_outdated(t: &Targets) -> bool {
    let on_disk = fs::read_to_string(t.plist()).ok();
    let path = launchd::plist_path(std::env::var_os("PATH").as_deref());
    launchd::plist_outdated(on_disk.as_deref(), t, &path)
}

/// After the notifier: builds the service's [`Updates`] posting through
/// `notifier`, posts how an automatic install ended in the background when
/// `restarted` (what [`before_serving`] answered) came from one, compares the plist and checks the integration (both only when
/// this is the installed binary; the integration in the background), then
/// starts the checker's timer, which posts "Update available" when due,
/// and the automatic loop.
pub fn after_notifier(
    store: StoreHandle,
    home: &Path,
    runner: RunnerHandle,
    notifier: Arc<dyn Notifier>,
    restarted: Option<Restarted>,
) -> Arc<Updates> {
    let checker = check::build_checker(store);
    let config = checker.config().clone();
    let codesign = ProgramCodesign::for_config(&config);
    let installer = Installer::new(Arc::clone(&checker), codesign, home.to_owned(), true)
        .with_runs(Arc::new(runner) as Arc<dyn RunHold>);
    let dev_build = installer.dev_build();
    let updates = Arc::new(
        Updates::new(Arc::new(installer), Restart::default()).with_notifier(Arc::clone(&notifier)),
    );
    tokio::spawn(notice::after_restart(Arc::clone(&notifier), restarted));
    let targets = Targets::for_home(home.to_owned()).ok();
    if let Some(targets) = targets.as_ref().filter(|t| running_installed(t)) {
        if plist_outdated(targets) {
            tracing::warn!("the LaunchAgent plist is out of date; run service install");
            updates.set_plist_outdated(true);
        }
        let home = home.to_owned();
        tokio::task::spawn_blocking(move || {
            let path_var = std::env::var_os("PATH");
            refresh_integrations(host::tools(), &home, path_var.as_deref());
        });
    }
    tokio::spawn(check::run_timer(
        Arc::new(Noticed::new(checker, notifier, dev_build)),
        config.first_check,
        config.check_every,
    ));
    tokio::spawn(auto::run_loop(Arc::clone(&updates), config.relook));
    updates
}

/// Brings the integration of each of `tools` that needs it
/// ([`HostTools::needs_write`]) to this build's version, logging any
/// warnings: writes them all, then has each host whose write went well
/// refresh its own, with its programs looked for on `path_var`. One that
/// fails stops no other. Blocking: it runs the hosts' programs.
fn refresh_integrations(tools: &[&dyn HostTools], home: &Path, path_var: Option<&OsStr>) {
    let due: Vec<_> = tools
        .iter()
        .copied()
        .filter(|host| host.needs_write(home))
        .collect();
    for host in &due {
        let installed = host.integration_version(home).unwrap_or_default();
        tracing::info!(from = %installed, to = VERSION, "bringing the integration up to date");
    }
    let (written, warnings) = host::write_all(&due, home);
    for warning in warnings {
        tracing::warn!(detail = %warning, "writing the integration failed");
    }
    for host in written {
        for warning in host.refresh_integration(path_var) {
            tracing::warn!(detail = %warning, "refreshing the integration");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::host::fake::FakeTools;

    /// A buffer that log lines are written to. No other unit test may log
    /// from the lines read here: `tracing` settles once, for every thread,
    /// whether a line is listened to.
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Every write comes before any refresh, and one that fails or isn't due
    /// holds up no other.
    #[test]
    fn integrations_are_written_host_by_host() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut first = FakeTools::new("first", &calls);
        first.fails = true;
        let mut current = FakeTools::new("current", &calls);
        current.due = false;
        let next = FakeTools::new("next", &calls);
        let last = FakeTools::new("last", &calls);
        let log = Log::default();
        let writer = log.clone();
        let logging = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(logging, || {
            let tools: [&dyn HostTools; 4] = [&first, &current, &next, &last];
            refresh_integrations(&tools, Path::new("/home"), None);
        });
        assert_eq!(
            *calls.lock().unwrap(),
            [
                "first write",
                "next write",
                "last write",
                "next refresh",
                "last refresh"
            ]
        );
        let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
        assert!(log.contains("first failed"), "{log}");
    }

    /// The first built-in host's rule: a home without its integration gets
    /// none. Another host may have a rule of its own.
    #[test]
    fn missing_integration_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        let first = host::find_tools(host::tools(), &host::default_id()).unwrap();
        assert!(!first.needs_write(home.path()));
        // No program can be found on this path, in case one is looked for.
        let nowhere = home.path().join("missing");
        refresh_integrations(&[first], home.path(), Some(nowhere.as_os_str()));
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
    }

    #[test]
    fn prune_updates_keeps_the_newest_versions() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["0.1.0", "0.2.0-pre.3", "0.2.0", "0.1.10", "notes"] {
            fs::create_dir_all(dir.path().join(name)).unwrap();
        }
        fs::write(dir.path().join("0.0.1"), "a file").unwrap();
        prune_updates(dir.path(), 2).unwrap();
        let mut left: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["0.0.1", "0.2.0", "0.2.0-pre.3", "notes"]);
        assert!(prune_updates(&dir.path().join("missing"), 2).is_ok());
    }
}
