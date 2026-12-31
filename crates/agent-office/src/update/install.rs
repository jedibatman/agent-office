//! The installer (add-self-update D4 steps 1–7).
//!
//! An install takes `<home>/update.lock` without waiting, refuses when a
//! run is open, runs its own check so the archive's URL, `sha256` and
//! `size` come from a manifest verified moments before, and refuses early
//! when there is nothing to install. Then it downloads the archive,
//! verifies it (checksum, listing, the unpacked tree, both code signatures,
//! the reported version), runs the new binary's `service check` on a copy
//! of the database, and writes a record backup ([`Installer::prepare`]).
//! In the service it then holds new runs back, checks the quiet-moment
//! gate again under that hold, writes `update-state.json` and swaps the
//! whole new `Agent Office.app` into `~/Applications` in one rename
//! ([`Installer::run`]). Each
//! install in the service runs in a task of its own ([`spawn`]), which asks
//! the service to restart once the new files are in place.
//!
//! An [`InstallGuard`] holds the lock (and, from the gate, the run hold)
//! for the whole run and records how it ended. If it is dropped before that
//! (its task was aborted), it clears the hold and `installing` and records
//! `cancelled`.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::future::Future;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ao_core::updates::{Installing, LastInstall, UpdateState};
use futures_util::future::BoxFuture;
use sha2::{Digest, Sha256};
use tokio::sync::{Notify, oneshot};
use tokio::task::JoinHandle;

use super::auto::{self, Quiet, Wait};
use super::check::Checker;
use super::config::{
    BACKUPS_KEPT, CODESIGN_LIMIT, PREFLIGHT_LIMIT, TAR_LIMIT, UpdateConfig, VERSION_LIMIT,
};
use super::error::{UpdateError, outcome};
use super::http::Http;
use super::manifest::{self, Manifest};
use super::start::{self, StateFile};
use crate::launchd::{
    self, APP_BINARY, APP_NAME, Launchctl, StandInLaunchctl, SystemLaunchctl, Targets,
};
use crate::paths;
use crate::service::lock::{self, ServiceLock};
use crate::service::runner::RunnerHandle;
use crate::service::store_thread::{StoreHandle, now_ms};
use crate::signing;
use crate::version::VERSION;

/// The `tar` the installer lists and unpacks archives with.
#[cfg(target_os = "macos")]
pub const TAR: &str = "/usr/bin/tar";
/// The same on Linux, where `tar` is another program: macOS's is bsdtar.
/// Only the tests run there.
#[cfg(not(target_os = "macos"))]
pub const TAR: &str = "/usr/bin/bsdtar";
/// The `codesign` that checks the new code, outside test hooks.
pub const CODESIGN: &str = "/usr/bin/codesign";

/// `<home>/update.lock`, held for a whole install.
pub fn lock_path(home: &Path) -> PathBuf {
    home.join("update.lock")
}

/// `<home>/updates/<version>`, where an install downloads and unpacks.
pub fn version_dir(home: &Path, version: &str) -> PathBuf {
    home.join("updates").join(version)
}

/// `<home>/backups/agent-office-pre-<version>.sqlite`, the record copy of
/// the database written before `version` is swapped in.
pub fn backup_path(home: &Path, version: &str) -> PathBuf {
    home.join("backups")
        .join(format!("agent-office-pre-{version}.sqlite"))
}

/// The app in a verified release folder,
/// `<home>/updates/<version>/release/agent-office-<version>/Agent Office.app`.
pub fn release_app(release: &Path) -> PathBuf {
    release.join(APP_NAME)
}

/// The `agent-office` binary inside the app of a verified release folder.
pub fn release_binary(release: &Path) -> PathBuf {
    release_app(release).join(APP_BINARY)
}

/// The one top folder a release archive holds.
pub(crate) fn top_name(version: &str) -> String {
    format!("agent-office-{version}")
}

/// Versions an install stopped on after its download started (add-self-update
/// D4 steps 1–4), or an automatic install stopped on at its gate (step 5),
/// held back from automatic installs in memory until the next timed check.
#[derive(Debug, Clone, Default)]
pub struct HeldBack(Arc<Mutex<HashSet<String>>>);

impl HeldBack {
    pub fn hold(&self, version: &str) {
        self.set().insert(version.to_owned());
    }

    pub fn is_held(&self, version: &str) -> bool {
        self.set().contains(version)
    }

    pub fn clear(&self) {
        self.set().clear();
    }

    fn set(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// What checks the new code's signature.
pub trait Codesign: Send + Sync + 'static {
    /// Whether the code at `path` meets `requirement`, as
    /// `codesign --verify --strict -R=<requirement> <path>` decides it.
    fn verify(&self, path: &Path, requirement: &str) -> impl Future<Output = bool> + Send;
}

/// The real check: `/usr/bin/codesign`, or under test hooks the stand-in
/// `AGENT_OFFICE_TEST_CODESIGN`. Under test hooks without a stand-in it
/// runs nothing and every check fails.
#[derive(Debug, Clone)]
pub struct ProgramCodesign {
    program: Option<PathBuf>,
}

impl ProgramCodesign {
    pub fn for_config(config: &UpdateConfig) -> Self {
        let program = if config.test_hooks {
            config.codesign.clone()
        } else {
            Some(PathBuf::from(CODESIGN))
        };
        Self { program }
    }

    /// The program it runs, if any.
    pub fn program(&self) -> Option<&Path> {
        self.program.as_deref()
    }
}

impl Codesign for ProgramCodesign {
    async fn verify(&self, path: &Path, requirement: &str) -> bool {
        let Some(program) = &self.program else {
            tracing::warn!("no codesign stand-in under test hooks: the signature check fails");
            return false;
        };
        let requirement = OsString::from(format!("-R={requirement}"));
        let args = [
            OsStr::new("--verify"),
            OsStr::new("--strict"),
            &requirement,
            path.as_os_str(),
        ];
        matches!(
            run(program, &args, CODESIGN_LIMIT, None).await,
            Ok(out) if out.status.success()
        )
    }
}

/// Runs `program` with `args`, never through a shell, and waits for it at
/// most `limit` (past it, the error is `TimedOut`). It is killed when it
/// runs past `limit` or the waiting task is dropped. With `sandbox`, it runs
/// in that folder with `AGENT_OFFICE_HOME` pointing there, so a new binary
/// never touches the live home.
async fn run(
    program: impl AsRef<OsStr>,
    args: &[&OsStr],
    limit: Duration,
    sandbox: Option<&Path>,
) -> std::io::Result<Output> {
    let mut command = tokio::process::Command::new(program);
    command.args(args).stdin(Stdio::null()).kill_on_drop(true);
    if let Some(dir) = sandbox {
        command.env("AGENT_OFFICE_HOME", dir).current_dir(dir);
    }
    tokio::time::timeout(limit, command.output())
        .await
        .unwrap_or_else(|_| Err(std::io::ErrorKind::TimedOut.into()))
}

/// The version in `--version` output, `agent-office <semver>`.
fn reported_version(stdout: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(stdout).ok()?.trim();
    let version = text.strip_prefix("agent-office ")?;
    semver::Version::parse(version).ok()?;
    Some(version.to_owned())
}

/// The version `binary --version` reports within `limit`, or `None` when
/// it can't run, runs too long or prints something else. With `sandbox` it
/// runs there (see [`run`]).
pub async fn binary_version(
    binary: &Path,
    limit: Duration,
    sandbox: Option<&Path>,
) -> Option<String> {
    let out = run(binary, &[OsStr::new("--version")], limit, sandbox)
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    reported_version(&out.stdout)
}

fn io(e: std::io::Error) -> UpdateError {
    UpdateError::Core(ao_core::Error::Io(e))
}

async fn remove_dir_if_present(dir: &Path) -> Result<(), UpdateError> {
    match tokio::fs::remove_dir_all(dir).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
        _ => Ok(()),
    }
}

async fn remove_file_if_present(file: &Path) -> Result<(), UpdateError> {
    match tokio::fs::remove_file(file).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
        _ => Ok(()),
    }
}

/// An empty folder at `dir`: whatever was there is removed first, so a
/// retry starts clean.
async fn fresh_dir(dir: &Path) -> Result<(), UpdateError> {
    remove_dir_if_present(dir).await?;
    tokio::fs::create_dir_all(dir).await.map_err(io)
}

/// Step 1: downloads the manifest's archive into an emptied
/// `<home>/updates/<version>/`, at most the manifest's `size` within the
/// download limit. Any failure is `download_failed`, and leaves no archive.
pub async fn download<H: Http>(
    http: &H,
    config: &UpdateConfig,
    manifest: &Manifest,
    home: &Path,
) -> Result<PathBuf, UpdateError> {
    let dir = version_dir(home, &manifest.version);
    fresh_dir(&dir).await?;
    // The asset name passed the manifest rules: one plain file name.
    let archive = dir.join(&manifest.asset);
    let url = config
        .fetch_url(&manifest.url)
        .map_err(|why| UpdateError::DownloadFailed(why.to_owned()))?;
    match http
        .download(&url, &archive, manifest.size, config.download_limit)
        .await
    {
        Ok(_) => Ok(archive),
        Err(e) => {
            remove_file_if_present(&archive).await?;
            Err(UpdateError::DownloadFailed(format!("archive: {e}")))
        }
    }
}

/// The SHA-256 of the file at `path`, as lowercase hex.
async fn sha256_file(path: &Path) -> std::io::Result<String> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut file = std::fs::File::open(&path)?;
        let mut hasher = Sha256::new();
        // `Sha256` doesn't implement `io::Write` here, so read in chunks.
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match std::io::Read::read(&mut file, &mut buf) {
                Ok(0) => break,
                Ok(n) => hasher.update(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    })
    .await
    .map_err(std::io::Error::other)?
}

/// Why a listed path is refused, if it is: it must be relative, contain
/// no `..`, and sit under the release folder `top`.
fn listed_path_refused(name: &str, top: &str) -> Option<&'static str> {
    if name.starts_with('/') {
        Some("an entry's path is absolute")
    } else if name.contains("..") {
        Some("an entry's path contains ..")
    } else if name.split('/').next() != Some(top) {
        Some("an entry is outside the release folder")
    } else {
        None
    }
}

/// Checks the archive's listing before anything is unpacked: only regular
/// files and folders, every path relative and under `top`, none holding
/// `..`. The names come from `tar -tzf` and the entry types from the first
/// column of `tar -tvzf`; listings that don't line up are refused.
async fn check_listing(archive: &Path, top: &str) -> Result<(), UpdateError> {
    const UNREADABLE: &str = "the archive's listing couldn't be read";
    let list = |flags: &'static str| async move {
        match run(
            TAR,
            &[OsStr::new(flags), archive.as_os_str()],
            TAR_LIMIT,
            None,
        )
        .await
        {
            Ok(out) if out.status.success() => String::from_utf8(out.stdout)
                .map_err(|_| UpdateError::BadArchive("an entry's name isn't UTF-8")),
            _ => Err(UpdateError::BadArchive(UNREADABLE)),
        }
    };
    let names = list("-tzf").await?;
    let long = list("-tvzf").await?;
    let names: Vec<&str> = names.lines().collect();
    let long: Vec<&str> = long.lines().collect();
    if names.is_empty() || names.len() != long.len() {
        return Err(UpdateError::BadArchive(UNREADABLE));
    }
    for (name, line) in names.iter().zip(&long) {
        if !matches!(line.chars().next(), Some('-' | 'd')) {
            return Err(UpdateError::BadArchive(
                "an entry is a link or a special file",
            ));
        }
        if let Some(why) = listed_path_refused(name, top) {
            return Err(UpdateError::BadArchive(why));
        }
    }
    Ok(())
}

/// Checks an unpacked release in `into`: it holds only the folder `top`,
/// and under it only folders and regular files with one link each. Every
/// entry is read with `symlink_metadata`, so no link is followed.
pub fn check_tree(into: &Path, top: &str) -> Result<(), &'static str> {
    const UNREADABLE: &str = "the unpacked release couldn't be read";
    let mut names = Vec::new();
    for entry in std::fs::read_dir(into).map_err(|_| UNREADABLE)? {
        names.push(entry.map_err(|_| UNREADABLE)?.file_name());
    }
    if names != [OsString::from(top)] {
        return Err("the archive holds more than the release folder");
    }
    let root = into.join(top);
    let meta = std::fs::symlink_metadata(&root).map_err(|_| UNREADABLE)?;
    if !meta.file_type().is_dir() {
        return Err("the release folder isn't a folder");
    }
    walk(&root)
}

/// Sets the modes under an unpacked (and checked) release folder `dir` as
/// an app's: folders 0755, files 0755 when any execute bit is set, else
/// 0644. No setuid, setgid or sticky bit survives.
fn app_modes(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))?;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            app_modes(&path)?;
        } else if meta.is_file() {
            let mode = if meta.permissions().mode() & 0o111 != 0 {
                0o755
            } else {
                0o644
            };
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))?;
        }
    }
    Ok(())
}

fn walk(dir: &Path) -> Result<(), &'static str> {
    const UNREADABLE: &str = "the unpacked release couldn't be read";
    for entry in std::fs::read_dir(dir).map_err(|_| UNREADABLE)? {
        let path = entry.map_err(|_| UNREADABLE)?.path();
        let meta = std::fs::symlink_metadata(&path).map_err(|_| UNREADABLE)?;
        let kind = meta.file_type();
        if kind.is_symlink() {
            return Err("the release holds a link");
        } else if kind.is_dir() {
            walk(&path)?;
        } else if kind.is_file() {
            if meta.nlink() > 1 {
                return Err("a file has more than one hard link");
            }
        } else {
            return Err("the release holds something other than files and folders");
        }
    }
    Ok(())
}

/// Step 2: verifies the downloaded `archive` for `manifest` and unpacks it
/// into an emptied `<home>/updates/<version>/release/`, returning the
/// release folder. In order: the archive's SHA-256 against the manifest's
/// (`checksum_mismatch`); its listing, before unpacking, and the unpacked
/// tree (`bad_archive`); the code signatures of the app's `agent-office`
/// binary, then of the whole app, against the pinned requirements
/// (`signature_mismatch`); and the
/// version the new binary reports (`wrong_version`), run in an emptied
/// `<home>/updates/<version>/check/`. The new binary runs only after its
/// signature passed. On any failure `release/` and `check/` are removed.
pub async fn verify<C: Codesign>(
    codesign: &C,
    manifest: &Manifest,
    archive: &Path,
    home: &Path,
) -> Result<PathBuf, UpdateError> {
    let result = verify_unpacked(codesign, manifest, archive, home).await;
    if result.is_err() {
        let dir = version_dir(home, &manifest.version);
        for leftover in [dir.join("release"), dir.join("check")] {
            if remove_dir_if_present(&leftover).await.is_err() {
                tracing::warn!("couldn't remove a failed update's files");
            }
        }
    }
    result
}

async fn verify_unpacked<C: Codesign>(
    codesign: &C,
    manifest: &Manifest,
    archive: &Path,
    home: &Path,
) -> Result<PathBuf, UpdateError> {
    let version = &manifest.version;
    let digest = sha256_file(archive).await.map_err(io)?;
    if !digest.eq_ignore_ascii_case(&manifest.sha256) {
        return Err(UpdateError::ChecksumMismatch);
    }

    let top = top_name(version);
    check_listing(archive, &top).await?;
    let into = version_dir(home, version).join("release");
    fresh_dir(&into).await?;
    let unpacked = run(
        TAR,
        &[
            OsStr::new("-xzf"),
            archive.as_os_str(),
            OsStr::new("-C"),
            into.as_os_str(),
        ],
        TAR_LIMIT,
        None,
    )
    .await;
    if !matches!(unpacked, Ok(ref out) if out.status.success()) {
        return Err(UpdateError::BadArchive("the archive couldn't be unpacked"));
    }
    let (tree, tree_top) = (into.clone(), top.clone());
    tokio::task::spawn_blocking(move || {
        check_tree(&tree, &tree_top).map_err(UpdateError::BadArchive)?;
        // The service unpacks under umask 077; the app goes into
        // `~/Applications` with the modes `service install` gives it.
        app_modes(&tree.join(&tree_top)).map_err(io)
    })
    .await
    .map_err(|e| io(std::io::Error::other(e)))??;

    let release = into.join(&top);
    verify_app(codesign, &release_app(&release)).await?;
    let binary = release_binary(&release);
    let sandbox = version_dir(home, version).join("check");
    fresh_dir(&sandbox).await?;
    let reported = binary_version(&binary, VERSION_LIMIT, Some(&sandbox)).await;
    if reported.as_deref() != Some(version.as_str()) {
        return Err(UpdateError::WrongVersion);
    }
    Ok(release)
}

/// Checks the code signatures of `app`'s `agent-office` binary against
/// [`signing::AGENT_OFFICE_REQ`], then of the whole app against
/// [`signing::NOTIFIER_REQ`] (the app's id is the notifier's).
async fn verify_app<C: Codesign>(codesign: &C, app: &Path) -> Result<(), UpdateError> {
    if !codesign
        .verify(&app.join(APP_BINARY), signing::AGENT_OFFICE_REQ)
        .await
    {
        return Err(UpdateError::SignatureMismatch(
            "the binary's code signature didn't match",
        ));
    }
    if !codesign.verify(app, signing::NOTIFIER_REQ).await {
        return Err(UpdateError::SignatureMismatch(
            "the app's code signature didn't match",
        ));
    }
    Ok(())
}

/// Step 3: copies the database on the store thread into an emptied
/// `<home>/updates/<version>/check/` and runs `<binary> service check` on
/// that copy, in that folder with `AGENT_OFFICE_HOME` pointing there. A
/// failure, or a run past its time limit, is `preflight_failed`. Once the
/// check has run, pass or fail, the folder and the copy in it are removed
/// (a failure to remove only warns).
pub async fn preflight(
    store: &StoreHandle,
    binary: &Path,
    home: &Path,
    version: &str,
) -> Result<(), UpdateError> {
    let check = version_dir(home, version).join("check");
    fresh_dir(&check).await?;
    let copy = paths::db_path(&check);
    store.run(move |s| s.vacuum_into(&copy)).await?;
    let args = [
        OsStr::new("service"),
        OsStr::new("check"),
        OsStr::new("--home"),
        check.as_os_str(),
    ];
    let checked = run(binary, &args, PREFLIGHT_LIMIT, Some(&check)).await;
    if remove_dir_if_present(&check).await.is_err() {
        tracing::warn!("removing the preflight's database copy failed");
    }
    match checked {
        Ok(out) if out.status.success() => Ok(()),
        _ => Err(UpdateError::PreflightFailed),
    }
}

/// Step 4: writes the record copy of the database for `version` on the
/// store thread, replacing one of the same name, and keeps the newest
/// [`BACKUPS_KEPT`]. Nothing restores from it.
pub async fn backup(
    store: &StoreHandle,
    home: &Path,
    version: &str,
) -> Result<PathBuf, UpdateError> {
    let path = backup_path(home, version);
    let dir = home.join("backups");
    tokio::fs::create_dir_all(&dir).await.map_err(io)?;
    remove_file_if_present(&path).await?;
    let copy = path.clone();
    store.run(move |s| s.vacuum_into(&copy)).await?;
    let keep = path.clone();
    let pruned =
        tokio::task::spawn_blocking(move || prune_backups(&dir, &keep, BACKUPS_KEPT)).await;
    if !matches!(pruned, Ok(Ok(()))) {
        tracing::warn!("pruning old record backups failed");
    }
    Ok(path)
}

/// Keeps `newest` (always) and the newest `kept - 1` other record backups
/// in `dir`, by modification time; removes the rest.
fn prune_backups(dir: &Path, newest: &Path, kept: usize) -> std::io::Result<()> {
    let mut others = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        if path == newest || !name.starts_with("agent-office-pre-") || !name.ends_with(".sqlite") {
            continue;
        }
        others.push((entry.metadata()?.modified()?, path));
    }
    others.sort_by(|a, b| b.cmp(a));
    for (_, path) in others.into_iter().skip(kept.saturating_sub(1)) {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

/// Who asked for an install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    /// Install Now, the agent route or `agent-office update`: every
    /// outcome past the lock is recorded, and a set-aside version can be
    /// asked for by name.
    Asked,
    /// The automatic loop: an early refusal records nothing, and a
    /// version set aside or held back is never installed.
    Auto,
}

/// The longest version an install may be asked for by name.
pub const MAX_TO_LEN: usize = 64;

/// Whether `to` may be asked for by name (the agent route's `to`, the
/// CLI's `--to`): a semver version of at most [`MAX_TO_LEN`] bytes, so
/// nothing else reaches the lock or `last_install`.
pub fn valid_to(to: &str) -> bool {
    to.len() <= MAX_TO_LEN && semver::Version::parse(to).is_ok()
}

/// An install request.
#[derive(Debug, Clone)]
pub struct Request {
    /// The version asked for (`--to`); the channel's manifest must name
    /// it. `None` installs what the manifest names.
    pub to: Option<String>,
    pub caller: Caller,
}

/// Holds the update lock for an install and records how it ended. Ended
/// with [`InstallGuard::finish`]; dropped without that (its task was
/// aborted), it queues one store write that clears `installing` and
/// records `cancelled`, without waiting. The lock is freed when it drops.
/// An automatic install whose swap failed also sets its version aside in
/// that write, so no automatic install tries it again.
pub struct InstallGuard {
    store: StoreHandle,
    lock: Option<ServiceLock>,
    from: String,
    to: Option<String>,
    /// Whether the end is recorded: always for an asked install, and for
    /// an automatic one once `installing` is set.
    record: bool,
    /// An automatic install.
    auto: bool,
    armed: bool,
    /// The run hold, once the gate has taken it; released when the guard
    /// ends, on every path but the restart.
    holding: Option<Arc<dyn RunHold>>,
}

impl InstallGuard {
    /// The version installed when the install started.
    pub fn from(&self) -> &str {
        &self.from
    }

    /// The version asked for, or else the last one found.
    pub fn to(&self) -> Option<&str> {
        self.to.as_deref()
    }

    fn last_install(&self, outcome: &str) -> LastInstall {
        LastInstall {
            from: self.from.clone(),
            to: self.to.clone(),
            outcome: outcome.to_owned(),
            ms: now_ms(),
        }
    }

    /// Ends the install with `outcome` (an error code or an
    /// [`outcome`] constant): clears the run hold, then clears
    /// `installing` and records `last_install` in one write, when the end
    /// is recorded. The lock is freed once that write has committed.
    pub async fn finish(mut self, outcome: &str) -> Result<(), ao_core::Error> {
        self.armed = false;
        self.release_hold();
        if !self.record {
            return Ok(());
        }
        let ended = self.last_install(outcome);
        let aside = self
            .to
            .clone()
            .filter(|_| self.auto && outcome == outcome::SWAP_FAILED);
        let retry = (ended.clone(), aside.clone());
        if let Err(e) = self.store.run(move |s| end_install(s, ended, aside)).await {
            // Queued as `Drop` does, so `installing` doesn't stay set until
            // the next start.
            self.store.queue(move |s| {
                if let Err(e) = end_install(s, retry.0, retry.1) {
                    tracing::error!(code = e.code(), "recording the install's end failed again");
                }
            });
            return Err(e);
        }
        Ok(())
    }

    /// For an automatic install stopped at its gate: clears the run hold
    /// and `installing`, and records nothing.
    pub async fn clear(mut self) -> Result<(), ao_core::Error> {
        self.armed = false;
        self.release_hold();
        if self.record
            && let Err(e) = self.store.run(|s| s.clear_installing()).await
        {
            self.store.queue(|s| {
                if let Err(e) = s.clear_installing() {
                    tracing::error!(code = e.code(), "clearing installing failed again");
                }
            });
            return Err(e);
        }
        Ok(())
    }

    /// For the restart: records nothing, leaves `installing` set for the
    /// next start to clear, and keeps the run hold and the lock until the
    /// process exits.
    pub fn disarm(mut self) {
        self.armed = false;
        self.holding = None;
        if let Some(lock) = self.lock.take() {
            std::mem::forget(lock);
        }
    }

    fn release_hold(&mut self) {
        if let Some(runs) = self.holding.take() {
            runs.release();
        }
    }
}

impl Drop for InstallGuard {
    fn drop(&mut self) {
        self.release_hold();
        if self.armed && self.record {
            let ended = self.last_install(outcome::CANCELLED);
            self.store.queue(move |s| {
                if let Err(e) = s.finish_install(ended) {
                    tracing::error!(code = e.code(), "recording a cancelled install failed");
                }
            });
        }
    }
}

/// Ends an install in one write: clears `installing`, records `ended`, and
/// sets `aside` aside when given.
fn end_install(
    s: &ao_core::Store,
    ended: LastInstall,
    aside: Option<String>,
) -> Result<UpdateState, ao_core::Error> {
    match aside {
        Some(version) => s.finish_install_setting_aside(ended, &version),
        None => s.finish_install(ended),
    }
}

/// An install that passed steps 1–4: the verified release, ready to swap.
pub struct Prepared {
    /// Still armed: the swap ends it.
    pub guard: InstallGuard,
    pub manifest: Manifest,
    /// The verified release folder, `<home>/updates/<version>/release/agent-office-<version>`.
    pub release: PathBuf,
}

/// Runs installs against one home.
pub struct Installer<H: Http, C: Codesign> {
    checker: Arc<Checker<H>>,
    codesign: C,
    home: PathBuf,
    /// In the service, `installing` is set once the early refusals pass;
    /// the CLI's own path never sets it.
    in_service: bool,
    /// The service's runs, which the gate holds back and counts.
    runs: Arc<dyn RunHold>,
    /// What registers the new app in the swap.
    launchctl: LaunchctlFactory,
    /// Whether the running build is a dev build (the automatic gate).
    dev_build: bool,
    /// Whether the swap needs the service to be running as the installed
    /// binary, the one launchd starts again.
    needs_installed_run: bool,
    /// Where the app is installed (under the user's `HOME`); `None` when
    /// `HOME` isn't set, and then nothing is swapped.
    targets: Option<Targets>,
    /// Tests set this to take the home for another volume than the
    /// applications folder (or the same one); `None` asks the file system.
    cross_volume: Option<bool>,
}

impl<H: Http, C: Codesign> Installer<H, C> {
    /// An installer with no runs to hold (the CLI's own path), the
    /// `launchctl` its config calls for, and this build's kind.
    pub fn new(checker: Arc<Checker<H>>, codesign: C, home: PathBuf, in_service: bool) -> Self {
        let launchctl = launchctl_for(checker.config());
        let needs_installed_run = !checker.config().test_hooks;
        let targets = Targets::for_home(home.clone()).ok();
        Self {
            checker,
            codesign,
            targets,
            cross_volume: None,
            home,
            in_service,
            needs_installed_run,
            runs: Arc::new(NoRuns),
            launchctl,
            dev_build: super::dev_build(),
        }
    }

    /// Whether the swap refuses unless the service runs as the installed
    /// binary (outside test hooks, it does).
    pub fn with_needs_installed_run(mut self, needs: bool) -> Self {
        self.needs_installed_run = needs;
        self
    }

    /// Holds back and counts `runs` at the gate.
    pub fn with_runs(mut self, runs: Arc<dyn RunHold>) -> Self {
        self.runs = runs;
        self
    }

    /// Installs into `targets` instead of the user's.
    pub fn with_targets(mut self, targets: Targets) -> Self {
        self.targets = Some(targets);
        self
    }

    /// Takes the release for another volume than the applications folder
    /// (`true`) or the same one, whatever the file system says.
    #[cfg(test)]
    pub(crate) fn with_cross_volume(mut self, cross: bool) -> Self {
        self.cross_volume = Some(cross);
        self
    }

    /// Registers the new app through what `launchctl` makes.
    pub fn with_launchctl(mut self, launchctl: LaunchctlFactory) -> Self {
        self.launchctl = launchctl;
        self
    }

    /// Takes the running build for a dev build, or not.
    pub fn with_dev_build(mut self, dev_build: bool) -> Self {
        self.dev_build = dev_build;
        self
    }

    pub fn checker(&self) -> &Arc<Checker<H>> {
        &self.checker
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn runs(&self) -> &Arc<dyn RunHold> {
        &self.runs
    }

    pub fn dev_build(&self) -> bool {
        self.dev_build
    }

    /// Whether the service runs as the installed binary, which launchd
    /// starts again after the swap; true where that isn't needed.
    pub fn installed_run(&self) -> bool {
        !self.needs_installed_run || self.targets.as_ref().is_some_and(start::running_installed)
    }

    /// The version an install must be above: the installed binary's
    /// (inside the installed app) `--version`. When that binary is missing
    /// or doesn't report a
    /// version, the service compares with its own version (it swaps only
    /// when it runs as that binary), and the CLI's own path takes anything
    /// as newer (`None`). A service under test hooks, which has no
    /// installed binary, always compares with its own version.
    pub async fn installed_version(&self) -> Option<String> {
        if self.in_service && self.checker.config().test_hooks {
            return Some(VERSION.to_owned());
        }
        let binary = self.targets.as_ref().map(Targets::installed_binary);
        let version = if let Some(binary) = binary
            && tokio::fs::try_exists(&binary).await.unwrap_or(false)
        {
            let version = binary_version(&binary, VERSION_LIMIT, None).await;
            if version.is_none() {
                tracing::warn!("the installed binary didn't report its version");
            }
            version
        } else {
            None
        };
        version.or_else(|| self.in_service.then(|| VERSION.to_owned()))
    }

    /// Steps 1–4 for `request`, holding the update lock throughout:
    /// refuses early (`update_running`, then the install's own check, then
    /// `nothing_to_install`), sets `installing` in the service, then
    /// downloads, verifies, preflights and backs up. A stop past the lock
    /// is recorded in `last_install` (for an automatic install, only once
    /// `installing` is set), except `nothing_to_install`, which records
    /// nothing. Any stop once the download has started holds the version
    /// back until the next timed check; a failed preflight also sets it
    /// aside.
    pub async fn prepare(&self, request: Request) -> Result<Prepared, UpdateError> {
        self.prepare_with(request, None).await
    }

    /// [`Self::prepare`], sending the version on `started` once the early
    /// refusals have passed and `installing` is set.
    async fn prepare_with(
        &self,
        request: Request,
        mut started: Option<oneshot::Sender<String>>,
    ) -> Result<Prepared, UpdateError> {
        let lock = take_lock(&self.home).await?;
        let installed = self.installed_version().await;
        let mut guard = InstallGuard {
            store: self.checker.store().clone(),
            lock: Some(lock),
            from: installed.clone().unwrap_or_else(|| VERSION.to_owned()),
            to: request.to.clone(),
            record: request.caller == Caller::Asked,
            auto: request.caller == Caller::Auto,
            armed: true,
            holding: None,
        };
        let manifest = match self
            .early_refusals(&request, installed.as_deref(), &mut guard)
            .await
        {
            Ok(manifest) => manifest,
            Err(e) => {
                // Like `update_running`, not an install: a routine
                // `agent-office update` mustn't overwrite how the last one
                // went.
                if matches!(e, UpdateError::NothingToInstall(_)) {
                    guard.record = false;
                }
                return Err(stop(guard, e).await);
            }
        };
        let version = manifest.version.clone();
        if self.in_service {
            let installing = Installing {
                to: version.clone(),
                started_ms: now_ms(),
            };
            // Recorded from here, before the write is awaited: if the task
            // is aborted while it commits, the guard still clears it.
            guard.record = true;
            let set = self
                .checker
                .store()
                .run(move |s| s.start_install(installing))
                .await;
            if let Err(e) = set {
                return Err(stop(guard, e.into()).await);
            }
        }
        if let Some(started) = started.take() {
            let _ = started.send(version.clone());
        }
        tracing::info!(to = %version, "installing an update");
        match self.steps(&manifest).await {
            Ok(release) => {
                tracing::info!(to = %version, "update verified and checked");
                Ok(Prepared {
                    guard,
                    manifest,
                    release,
                })
            }
            Err(e) => {
                // A local failure (the store, a copy, the disk) would fail
                // the same way at every re-look, so whatever stopped it, the
                // automatic loop waits for the next timed check.
                self.checker.held_back().hold(&version);
                Err(stop(guard, e).await)
            }
        }
    }

    /// A run open (the same count as the gate's), then the install's own
    /// check, then whether its manifest is something to install. Notes in
    /// `guard` the version the install is for.
    async fn early_refusals(
        &self,
        request: &Request,
        installed: Option<&str>,
        guard: &mut InstallGuard,
    ) -> Result<Manifest, UpdateError> {
        if run_open(self.runs.as_ref(), self.checker.store()).await? {
            return Err(UpdateError::Core(ao_core::Error::RunOpen));
        }
        let (state, fetched) = self.checker.check_and_record().await?;
        if guard.to.is_none() {
            guard.to = state.latest.as_ref().map(|l| l.version.clone());
        }
        let manifest = match fetched {
            Ok(Some(manifest)) => manifest,
            Ok(None) => {
                return Err(UpdateError::NothingToInstall(
                    "nothing is published on the channel".to_owned(),
                ));
            }
            Err(error) => return Err(UpdateError::from_check(error)),
        };
        let version = manifest.version.clone();
        if request.to.is_none() {
            guard.to = Some(version.clone());
        }
        let refuse = |why: String| Err(UpdateError::NothingToInstall(why));
        if request.to.as_ref().is_some_and(|to| *to != version) {
            return refuse(format!(
                "the channel offers {version}, not the version asked for"
            ));
        }
        if let Some(installed) = installed
            && !manifest::available(&version, installed, &[])
        {
            return refuse(format!(
                "{version} isn't newer than the installed {installed}"
            ));
        }
        let set_aside = state.skipped.contains(&version);
        match request.caller {
            Caller::Asked if set_aside && request.to.is_none() => refuse(format!(
                "{version} was set aside after its check failed; ask for it by version"
            )),
            Caller::Auto if set_aside || self.checker.held_back().is_held(&version) => {
                refuse(format!("{version} is held back"))
            }
            _ => Ok(manifest),
        }
    }

    /// The whole install in the service, steps 1–6: [`Self::prepare`]
    /// (sending the version on `started` once `installing` is set), then
    /// the gate under the run hold, then the swap. Answers the version
    /// swapped in, for the restart; the guard is disarmed then, so the
    /// hold, `installing` and the lock stay until the process exits. Any
    /// other end clears the hold and `installing` and frees the lock.
    pub async fn run(
        &self,
        request: Request,
        started: Option<oneshot::Sender<String>>,
    ) -> Result<String, UpdateError> {
        let caller = request.caller;
        let Prepared {
            mut guard,
            manifest,
            release,
        } = self.prepare_with(request, started).await?;
        // Step 5: from here no unattended run can start.
        self.runs.hold();
        guard.holding = Some(Arc::clone(&self.runs));
        let quiet = match self.quiet().await {
            Ok(quiet) => quiet,
            Err(e) => {
                if caller == Caller::Auto {
                    self.checker.held_back().hold(&manifest.version);
                }
                return Err(stop(guard, e).await);
            }
        };
        if let Err(wait) = auto::gate(caller, &quiet) {
            let e = wait_error(wait);
            if caller == Caller::Auto {
                // Downloaded and checked already: rather than repeat all of
                // that every re-look, wait for the next timed check.
                self.checker.held_back().hold(&manifest.version);
                tracing::info!(
                    code = e.code(),
                    "automatic install waits for a quiet moment"
                );
                if let Err(se) = guard.clear().await {
                    tracing::error!(code = se.code(), "clearing the install failed");
                }
                return Err(e);
            }
            return Err(stop(guard, e).await);
        }
        // Step 6. The swap itself runs to its end without yielding, so an
        // aborted task can't leave it half done. The schema the store has
        // now is what the start guard compares with (D15).
        let state = StateFile {
            from: guard.from().to_owned(),
            to: manifest.version.clone(),
            started_ms: now_ms(),
            auto: caller == Caller::Auto,
            from_schema: super::guard::schema_now(&self.home),
            starts: 0,
            ..StateFile::default()
        };
        let swapped = if !self.installed_run() {
            tracing::warn!(
                "not running as the installed binary: nothing would restart the new one"
            );
            Err(UpdateError::SwapFailed(
                "the service isn't running as the installed binary, so nothing would start the new one"
                    .to_owned(),
            ))
        } else if let Some(targets) = &self.targets {
            self.swap_in(&release, targets, &state).await
        } else {
            tracing::warn!("HOME isn't set: there is no applications folder to swap into");
            Err(UpdateError::SwapFailed(
                "HOME isn't set, so there is no applications folder".to_owned(),
            ))
        };
        match swapped {
            Ok(()) => {
                tracing::info!(to = %state.to, "update swapped in; restarting");
                guard.disarm();
                Ok(state.to)
            }
            Err(e) => Err(stop(guard, e).await),
        }
    }

    /// Step 6 for the verified `release`. Refuses (`swap_failed`) before
    /// anything changes when there is no `launchctl` to register through or
    /// the applications folder can't be written. Then picks the app to
    /// swap in: the release's own when it is on the applications folder's
    /// volume (one rename can move it), else a copy in the applications
    /// folder checked again ([`stage_in_applications`]); and runs
    /// [`swap`] without yielding. A copy left by a failed swap is removed.
    async fn swap_in(
        &self,
        release: &Path,
        targets: &Targets,
        state: &StateFile,
    ) -> Result<(), UpdateError> {
        let failed = |why: &str| UpdateError::SwapFailed(why.to_owned());
        let Some(launchctl) = (self.launchctl)() else {
            tracing::warn!("no launchctl stand-in under test hooks: the swap stops");
            return Err(failed("no launchctl stand-in under test hooks"));
        };
        if !writable(&targets.applications) {
            tracing::warn!("the applications folder can't be written: the swap stops");
            return Err(failed("the applications folder can't be written"));
        }
        let own = release_app(release);
        let cross = self
            .cross_volume
            .unwrap_or_else(|| !same_volume(&own, &targets.applications));
        let app = if cross {
            stage_in_applications(&self.codesign, &own, targets).await?
        } else {
            own.clone()
        };
        let swapped = without_yielding(|| swap(targets, &app, state, launchctl));
        if swapped.is_err() && app != own && launchd::remove_any(&app).is_err() {
            tracing::warn!("the new app's copy couldn't be removed");
        }
        swapped
    }

    /// What the gate reads, under the hold.
    async fn quiet(&self) -> Result<Quiet, UpdateError> {
        let run_open = run_open(self.runs.as_ref(), self.checker.store()).await?;
        let prerelease_build = self.checker.prerelease_build();
        let (setting, last_person_answer_ms) = self
            .checker
            .store()
            .run(move |s| {
                Ok((
                    s.update_setting(prerelease_build)?,
                    s.last_person_answer_ms()?,
                ))
            })
            .await?;
        Ok(Quiet {
            mode: setting.mode,
            // Steps 1–4 found it newer and not held back.
            available: true,
            dev_build: self.dev_build,
            installed_run: self.installed_run(),
            run_open,
            last_person_answer_ms,
            now_ms: now_ms(),
        })
    }

    /// Steps 1–4; the verified release folder.
    async fn steps(&self, manifest: &Manifest) -> Result<PathBuf, UpdateError> {
        let version = &manifest.version;
        let store = self.checker.store();
        let archive = download(
            self.checker.http(),
            self.checker.config(),
            manifest,
            &self.home,
        )
        .await?;
        let release = verify(&self.codesign, manifest, &archive, &self.home).await?;
        let binary = release_binary(&release);
        if let Err(e) = preflight(store, &binary, &self.home, version).await {
            if matches!(e, UpdateError::PreflightFailed) {
                let v = version.clone();
                if let Err(se) = store.run(move |s| s.add_skipped_version(&v)).await {
                    tracing::error!(code = se.code(), "setting a failed version aside failed");
                }
            }
            return Err(e);
        }
        backup(store, &self.home, version).await?;
        Ok(release)
    }
}

/// What an install's gate holds back and counts: the service's unattended
/// runs.
pub trait RunHold: Send + Sync + 'static {
    /// From now on no new run starts.
    fn hold(&self);
    /// New runs may start again; one waiting starts at once.
    fn release(&self);
    /// Whether a run is in flight, a start under way included.
    fn in_flight(&self) -> BoxFuture<'_, bool>;
}

impl RunHold for RunnerHandle {
    fn hold(&self) {
        self.hold_new_runs();
    }

    fn release(&self) {
        self.release_new_runs();
    }

    fn in_flight(&self) -> BoxFuture<'_, bool> {
        Box::pin(RunnerHandle::in_flight(self))
    }
}

/// No runs: the CLI's own path, which never swaps.
struct NoRuns;

impl RunHold for NoRuns {
    fn hold(&self) {}

    fn release(&self) {}

    fn in_flight(&self) -> BoxFuture<'_, bool> {
        Box::pin(async { false })
    }
}

/// Whether an unattended run is open: one in flight in the runner, or one
/// the store has open (`/test-hooks/open-run` opens runs the runner never
/// sees).
pub async fn run_open(runs: &dyn RunHold, store: &StoreHandle) -> Result<bool, ao_core::Error> {
    if runs.in_flight().await {
        return Ok(true);
    }
    Ok(!store.run(|s| s.open_runs()).await?.is_empty())
}

/// The error an install stops with at its gate.
fn wait_error(wait: Wait) -> UpdateError {
    match wait {
        Wait::RunOpen => UpdateError::Core(ao_core::Error::RunOpen),
        other => UpdateError::NothingToInstall(other.detail().to_owned()),
    }
}

/// Makes the `Launchctl` the swap registers the notifier with: `None` when
/// there is none to use.
pub type LaunchctlFactory = Arc<dyn Fn() -> Option<Box<dyn Launchctl + Send>> + Send + Sync>;

/// The real `launchctl` and `lsregister`, or under test hooks the stand-in
/// `AGENT_OFFICE_TEST_LAUNCHCTL`; under test hooks without a stand-in,
/// none, so the swap stops before replacing anything.
pub fn launchctl_for(config: &UpdateConfig) -> LaunchctlFactory {
    if config.test_hooks {
        let program = config.launchctl.clone();
        Arc::new(move || {
            program
                .clone()
                .map(|p| Box::new(StandInLaunchctl::new(p)) as Box<dyn Launchctl + Send>)
        })
    } else {
        Arc::new(
            || Some(Box::new(SystemLaunchctl::for_current_user()) as Box<dyn Launchctl + Send>),
        )
    }
}

/// Runs `f`, which blocks, on this task. Having no `.await` inside is what
/// keeps an abort out: a task is only cancelled at an await. On a
/// multi-thread runtime `block_in_place` also hands the worker's other
/// tasks on, so they aren't starved meanwhile.
fn without_yielding<T>(f: impl FnOnce() -> T) -> T {
    match tokio::runtime::Handle::try_current().map(|h| h.runtime_flavor()) {
        Ok(tokio::runtime::RuntimeFlavor::MultiThread) => tokio::task::block_in_place(f),
        _ => f(),
    }
}

/// Whether `path` and `folder` (or, while it doesn't exist, its nearest
/// existing parent) are on the same volume, so one rename moves between
/// them.
pub(crate) fn same_volume(path: &Path, folder: &Path) -> bool {
    let Ok(from) = std::fs::metadata(path) else {
        return false;
    };
    folder
        .ancestors()
        .find_map(|dir| std::fs::metadata(dir).ok())
        .is_some_and(|to| to.dev() == from.dev())
}

/// Copies the verified `app` into the applications folder of `targets`
/// under a temp name (`.Agent Office.app.<pid>.tmp`, which install and
/// uninstall sweep), then checks the copy's signatures again
/// ([`verify_app`]), for a home on another volume than the applications
/// folder. Any failure removes the copy and is `swap_failed`; nothing in
/// place has changed.
async fn stage_in_applications<C: Codesign>(
    codesign: &C,
    app: &Path,
    targets: &Targets,
) -> Result<PathBuf, UpdateError> {
    let temp = targets
        .applications
        .join(format!(".{APP_NAME}.{}.tmp", std::process::id()));
    let (from, to, apps) = (app.to_owned(), temp.clone(), targets.applications.clone());
    let copied = tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&apps)?;
        launchd::remove_any(&to)?;
        launchd::copy_tree(&from, &to)
    })
    .await
    .map_err(std::io::Error::other)
    .and_then(|r| r);
    let checked = match copied {
        Ok(()) => verify_app(codesign, &temp).await.map_err(|e| {
            tracing::warn!(
                code = e.code(),
                "the copy in the applications folder failed its check"
            );
            UpdateError::SwapFailed("the new app's copy failed its signature check".to_owned())
        }),
        Err(e) => {
            tracing::warn!(kind = ?e.kind(), "the new app couldn't be copied to the applications folder");
            Err(UpdateError::SwapFailed(
                "the new app couldn't be copied to the applications folder".to_owned(),
            ))
        }
    };
    if checked.is_err() && launchd::remove_any(&temp).is_err() {
        tracing::warn!("the new app's copy couldn't be removed");
    }
    checked.map(|()| temp)
}

/// The swap itself, for the verified `app` (the release's, or its checked
/// copy in the applications folder), with no `.await` inside:
///
/// 1. writes `update-state.json`;
/// 2. swaps `app` into place in one rename ([`launchd::swap_into_place`]):
///    the installed app moves to `app`'s path. If that fails,
///    `update-state.json` is removed again and the old app runs on;
/// 3. has LaunchServices register the new app through `launchctl` (a
///    failure warns);
/// 4. keeps the earlier app, now at `app`'s path, in the home for the start
///    guard ([`keep_earlier`]).
///
/// Details hold no local path.
fn swap(
    targets: &Targets,
    app: &Path,
    state: &StateFile,
    mut launchctl: Box<dyn Launchctl + Send>,
) -> Result<(), UpdateError> {
    let failed = |why: &str| UpdateError::SwapFailed(why.to_owned());
    if let Err(e) = start::write_state_file(&targets.home, state) {
        tracing::warn!(kind = ?e.kind(), "the update state file couldn't be written");
        return Err(failed("the update state file couldn't be written"));
    }
    if let Err(e) = launchd::swap_into_place(app, &targets.app()) {
        tracing::warn!(kind = ?e.kind(), "the new app couldn't be put in place");
        if let Err(re) = std::fs::remove_file(start::state_file_path(&targets.home)) {
            tracing::error!(error = %re, "removing the update state file failed");
        }
        return Err(failed("the new app couldn't be put in place"));
    }
    if let Err(e) = launchctl.register_app(&targets.app()) {
        // As service install does: the app is in place, and macOS reads it
        // again on its own.
        tracing::warn!(exit = ?e.exit, "registering the new app failed");
    }
    keep_earlier(&targets.home, app);
    Ok(())
}

/// The last step of the swap: keeps the earlier app, which the swap left
/// at `earlier`, at `<home>/updates/previous/Agent Office.app` for the
/// start guard (D15), replacing any copy kept before. It moves by rename
/// from the release folder; from the applications folder's temp name (a
/// home on another volume) it is copied through a temp name in the kept
/// folder ([`super::guard::copy_to_previous`]), then removed there. Nothing at
/// `earlier` (a first install) keeps nothing. A failure only warns, and the
/// install goes on without a kept copy (and [`super::guard::never_arm`]); an
/// earlier kept copy that can't be removed is never added to. What is
/// left goes as before: one in the release folder when that version's
/// folder is pruned, one under the temp name with the next `service
/// install` or `service uninstall`.
fn keep_earlier(home: &Path, earlier: &Path) {
    let previous = super::guard::previous_dir(home);
    if let Err(e) = launchd::remove_any(&previous) {
        // Never move or copy into what is left of it.
        tracing::warn!(kind = ?e.kind(), "an earlier kept app couldn't be removed; going on without one");
        super::guard::never_arm(home);
        discard(earlier);
        return;
    }
    if std::fs::symlink_metadata(earlier).is_err() {
        return;
    }
    let kept = super::guard::previous_app(home);
    let moved = std::fs::create_dir_all(&previous).and_then(|()| {
        std::fs::rename(earlier, &kept).or_else(|_| super::guard::copy_to_previous(earlier, home))
    });
    if let Err(e) = moved {
        tracing::warn!(kind = ?e.kind(), "the earlier app couldn't be kept; going on without it");
        super::guard::never_arm(home);
    }
    discard(earlier);
}

/// Removes the earlier app the swap left (nothing there is fine), warning
/// on failure.
fn discard(earlier: &Path) {
    if let Err(e) = launchd::remove_any(earlier) {
        tracing::warn!(kind = ?e.kind(), "the earlier app couldn't be removed");
    }
}

/// Whether `folder` exists, or can be made, and can be written.
fn writable(folder: &Path) -> bool {
    if std::fs::create_dir_all(folder).is_err() {
        return false;
    }
    let Ok(path) = std::ffi::CString::new(folder.as_os_str().as_encoded_bytes()) else {
        return false;
    };
    // SAFETY: a valid NUL-terminated path.
    unsafe { libc::access(path.as_ptr(), libc::W_OK) == 0 }
}

/// Asks the service to restart once an install has swapped in its files.
#[derive(Debug, Clone, Default)]
pub struct Restart(Arc<RestartInner>);

#[derive(Debug, Default)]
struct RestartInner {
    asked: AtomicBool,
    notify: Notify,
}

impl Restart {
    pub fn request(&self) {
        self.0.asked.store(true, Ordering::SeqCst);
        self.0.notify.notify_one();
    }

    pub fn requested(&self) -> bool {
        self.0.asked.load(Ordering::SeqCst)
    }

    /// Waits until a restart is asked for.
    pub async fn wait(&self) {
        while !self.requested() {
            self.0.notify.notified().await;
        }
    }
}

/// An install running in its own task.
pub struct Ticket {
    /// The version, once the early refusals have passed and `installing`
    /// is set. Closed without a value if the install stopped before that.
    pub started: oneshot::Receiver<String>,
    /// How it ended: the version swapped in (the service restarts), or why
    /// it stopped.
    pub done: oneshot::Receiver<Result<String, UpdateError>>,
    pub task: JoinHandle<()>,
}

/// Runs `request` in a task of its own, so a caller that gives up or is
/// dropped doesn't stop it. Once it has swapped the new files in, it asks
/// `restart` for the restart.
pub fn spawn<H: Http, C: Codesign>(
    installer: Arc<Installer<H, C>>,
    request: Request,
    restart: Restart,
) -> Ticket {
    let (started_tx, started) = oneshot::channel();
    let (done_tx, done) = oneshot::channel();
    let task = tokio::spawn(async move {
        let result = installer.run(request, Some(started_tx)).await;
        let swapped = result.is_ok();
        let _ = done_tx.send(result);
        if swapped {
            restart.request();
        }
    });
    Ticket {
        started,
        done,
        task,
    }
}

/// How long a busy update lock is tried again before the install is
/// refused with `update_running`. A child this process is spawning holds a
/// copy of every open file for a moment, so a lock released just then still
/// reads as taken; a real install holds it far longer than this.
const LOCK_SETTLE: Duration = Duration::from_millis(200);

/// Takes `<home>/update.lock` without waiting on an install that holds it.
pub(crate) async fn take_lock(home: &Path) -> Result<ServiceLock, UpdateError> {
    let path = lock_path(home);
    let deadline = tokio::time::Instant::now() + LOCK_SETTLE;
    loop {
        match lock::acquire(&path) {
            Ok(lock) => return Ok(lock),
            Err(ao_core::Error::AlreadyRunning) if tokio::time::Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Err(ao_core::Error::AlreadyRunning) => return Err(UpdateError::UpdateRunning),
            Err(e) => return Err(UpdateError::Core(e)),
        }
    }
}

/// Ends the install on `e`, recording it when the guard records, and
/// returns `e`.
async fn stop(guard: InstallGuard, e: UpdateError) -> UpdateError {
    tracing::warn!(code = e.code(), "install stopped");
    if let Err(se) = guard.finish(e.code()).await {
        tracing::error!(code = se.code(), "recording the install's end failed");
    }
    e
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::time::Duration;

    use ao_core::model::SessionId;
    use ao_core::updates::{UpdateChannel, UpdateMode};
    use ao_core::{Envelope, Event, EventBus};
    use tokio::sync::broadcast;

    use super::super::auto::{Quiet, Wait, gate};
    use super::super::check::{Timed, manifest_url};
    use super::super::http::HttpError;
    use super::super::manifest::tests::{TestKey, bytes, manifest};
    use super::super::start::{StateFile, state_file_path};
    use super::*;
    use crate::launchd::{APP_NAME, Launchctl, LaunchctlError, Targets};

    /// The version installed in each test home.
    pub(crate) const OLD: &str = "0.1.0";
    /// The version on offer.
    pub(crate) const NEW: &str = "0.2.0";

    /// A fake run hold: records the hold, and says runs are in flight as
    /// told. With `opens_at_gate`, a run counts as in flight once the hold
    /// is taken, as if one opened between the early refusal and the gate.
    #[derive(Default)]
    pub(crate) struct FakeRuns {
        held: AtomicBool,
        holds: AtomicU32,
        pub(crate) in_flight: AtomicBool,
        pub(crate) opens_at_gate: AtomicBool,
        /// How many times the runs in flight were asked about.
        pub(crate) looks: AtomicU32,
        /// How long the count takes once the hold is taken.
        pub(crate) gate_delay: Mutex<Option<Duration>>,
    }

    impl FakeRuns {
        pub(crate) fn held(&self) -> bool {
            self.held.load(Ordering::SeqCst)
        }

        pub(crate) fn holds(&self) -> u32 {
            self.holds.load(Ordering::SeqCst)
        }
    }

    impl RunHold for FakeRuns {
        fn hold(&self) {
            self.held.store(true, Ordering::SeqCst);
            self.holds.fetch_add(1, Ordering::SeqCst);
        }

        fn release(&self) {
            self.held.store(false, Ordering::SeqCst);
        }

        fn in_flight(&self) -> futures_util::future::BoxFuture<'_, bool> {
            self.looks.fetch_add(1, Ordering::SeqCst);
            let open = self.in_flight.load(Ordering::SeqCst)
                || (self.opens_at_gate.load(Ordering::SeqCst) && self.held());
            let delay = (*self.gate_delay.lock().unwrap()).filter(|_| self.held());
            Box::pin(async move {
                if let Some(delay) = delay {
                    tokio::time::sleep(delay).await;
                }
                open
            })
        }
    }

    /// A fake `launchctl` for the swap: logs each call; `missing` makes the
    /// factory give none (an unset stand-in), and `block` makes
    /// `register_app` take that long.
    #[derive(Clone, Default)]
    pub(crate) struct FakeLaunch {
        calls: Arc<Mutex<Vec<String>>>,
        pub(crate) missing: Arc<AtomicBool>,
        pub(crate) block: Arc<Mutex<Option<Duration>>>,
    }

    struct Recorder(FakeLaunch);

    impl Launchctl for Recorder {
        fn bootout(&mut self) -> Result<(), LaunchctlError> {
            self.0.calls.lock().unwrap().push("bootout".into());
            Ok(())
        }

        fn bootout_label(&mut self, label: &str) -> Result<(), LaunchctlError> {
            self.0
                .calls
                .lock()
                .unwrap()
                .push(format!("bootout {label}"));
            Ok(())
        }

        fn is_label_loaded(&mut self, _label: &str) -> bool {
            false
        }

        fn kickstart(&mut self, label: &str, _kill: bool) -> Result<(), LaunchctlError> {
            self.0
                .calls
                .lock()
                .unwrap()
                .push(format!("kickstart {label}"));
            Ok(())
        }

        fn bootstrap(&mut self, plist: &Path) -> Result<(), LaunchctlError> {
            self.0
                .calls
                .lock()
                .unwrap()
                .push(format!("bootstrap {}", plist.display()));
            Ok(())
        }

        fn is_loaded(&mut self) -> bool {
            false
        }

        fn register_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError> {
            let block = *self.0.block.lock().unwrap();
            if let Some(block) = block {
                std::thread::sleep(block);
            }
            self.0
                .calls
                .lock()
                .unwrap()
                .push(format!("register {}", bundle.display()));
            Ok(())
        }

        fn unregister_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError> {
            self.0
                .calls
                .lock()
                .unwrap()
                .push(format!("unregister {}", bundle.display()));
            Ok(())
        }
    }

    impl FakeLaunch {
        pub(crate) fn factory(&self) -> LaunchctlFactory {
            let fake = self.clone();
            Arc::new(move || {
                if fake.missing.load(Ordering::SeqCst) {
                    None
                } else {
                    Some(Box::new(Recorder(fake.clone())) as Box<dyn Launchctl + Send>)
                }
            })
        }

        pub(crate) fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    /// A fake `Http` serving one feed: manifests by URL, archives by URL.
    /// A download past its cap writes the bytes up to the cap and leaves
    /// them, so the installer must remove the partial file itself.
    #[derive(Default)]
    pub(crate) struct FeedHttp {
        gets: HashMap<String, Vec<u8>>,
        archives: HashMap<String, Vec<u8>>,
        requests: Mutex<Vec<String>>,
        downloads: Mutex<Vec<String>>,
        /// Downloads never finish.
        stall: bool,
    }

    impl FeedHttp {
        pub(crate) fn requests(&self) -> usize {
            self.requests.lock().unwrap().len()
        }

        pub(crate) fn downloads(&self) -> usize {
            self.downloads.lock().unwrap().len()
        }
    }

    impl Http for FeedHttp {
        async fn get(&self, url: &str, _cap: u64, _limit: Duration) -> Result<Vec<u8>, HttpError> {
            self.requests.lock().unwrap().push(url.to_owned());
            self.gets.get(url).cloned().ok_or(HttpError::Status(404))
        }

        async fn download(
            &self,
            url: &str,
            to: &Path,
            cap: u64,
            _limit: Duration,
        ) -> Result<u64, HttpError> {
            self.requests.lock().unwrap().push(url.to_owned());
            self.downloads.lock().unwrap().push(url.to_owned());
            if self.stall {
                std::future::pending::<()>().await;
            }
            let body = self.archives.get(url).ok_or(HttpError::Status(404))?;
            let n = body.len().min(cap as usize);
            std::fs::write(to, &body[..n]).map_err(|_| HttpError::Write)?;
            if body.len() as u64 > cap {
                return Err(HttpError::TooLarge);
            }
            Ok(n as u64)
        }
    }

    /// A fake `Codesign`: passes or refuses everything, and logs each path
    /// and requirement it was asked about. Clones share their state.
    #[derive(Clone, Default)]
    pub(crate) struct FakeCodesign {
        refuse: Arc<AtomicBool>,
        asked: Arc<Mutex<Vec<(PathBuf, String)>>>,
    }

    impl FakeCodesign {
        fn refusing() -> Self {
            let fake = Self::default();
            fake.refuse.store(true, Ordering::SeqCst);
            fake
        }

        /// The requirements asked about, in order.
        fn requirements(&self) -> Vec<String> {
            self.asked
                .lock()
                .unwrap()
                .iter()
                .map(|(_, r)| r.clone())
                .collect()
        }

        /// The paths asked about, in order.
        fn paths(&self) -> Vec<PathBuf> {
            self.asked
                .lock()
                .unwrap()
                .iter()
                .map(|(p, _)| p.clone())
                .collect()
        }
    }

    impl Codesign for FakeCodesign {
        async fn verify(&self, path: &Path, requirement: &str) -> bool {
            self.asked
                .lock()
                .unwrap()
                .push((path.to_owned(), requirement.to_owned()));
            !self.refuse.load(Ordering::SeqCst)
        }
    }

    /// How a test release differs from a good one.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Twist {
        None,
        Symlink,
        DotDot,
        SecondTop,
        Fifo,
    }

    /// A release archive for `version` in the release layout: one
    /// `Agent Office.app` whose `Info.plist` reads `fake app`. Its binary
    /// is a script that appends every call to `log` (its arguments, its
    /// `AGENT_OFFICE_HOME` and its working folder, split by ` | `), reports
    /// `reports` for `--version`, and exits `check_exit` for `service check`.
    fn archive(log: &Path, version: &str, reports: &str, check_exit: i32, twist: Twist) -> Vec<u8> {
        let staging = tempfile::tempdir().unwrap();
        let top_name = top_name(version);
        let top = staging.path().join(&top_name);
        let macos = top.join(APP_NAME).join("Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        let binary = macos.join("agent-office");
        std::fs::write(
            &binary,
            format!(
                "#!/bin/sh\n\
                 printf '%s | %s | %s\\n' \"$*\" \"${{AGENT_OFFICE_HOME:-}}\" \"$(pwd -P)\" >> '{log}'\n\
                 case \"$1 ${{2:-}}\" in\n\
                 \"--version \") echo \"agent-office {reports}\"; exit 0 ;;\n\
                 \"service check\") exit {check_exit} ;;\n\
                 esac\n\
                 exit 2\n",
                log = log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        let menu = macos.join("Agent Office");
        std::fs::write(&menu, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&menu, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(top.join(APP_NAME).join("Contents/Info.plist"), "fake app\n").unwrap();

        let mut args: Vec<String> = Vec::new();
        let mut names = vec![top_name.clone()];
        match twist {
            Twist::None => {}
            Twist::Symlink => {
                std::os::unix::fs::symlink("agent-office", macos.join("link")).unwrap();
            }
            Twist::DotDot | Twist::SecondTop => {
                std::fs::create_dir_all(staging.path().join("extra")).unwrap();
                std::fs::write(staging.path().join("extra/file"), "x").unwrap();
                names.push("extra".into());
                if twist == Twist::DotDot {
                    args.push("-s".into());
                    args.push(format!(",^extra,{top_name}/../extra,"));
                }
            }
            Twist::Fifo => {
                let made = std::process::Command::new("/usr/bin/mkfifo")
                    .arg(macos.join("pipe"))
                    .status()
                    .unwrap();
                assert!(made.success());
            }
        }
        let out = staging.path().join("release.tar.gz");
        let status = std::process::Command::new(TAR)
            .env("COPYFILE_DISABLE", "1")
            .arg("-czf")
            .arg(&out)
            .arg("-C")
            .arg(staging.path())
            .args(&args)
            .args(&names)
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::read(out).unwrap()
    }

    fn good_archive(log: &Path) -> Vec<u8> {
        archive(log, NEW, NEW, 0, Twist::None)
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// A test home, its store, and test folders for the user's
    /// (`targets`) holding an installed app whose binary reports [`OLD`]
    /// and whose `Info.plist` reads `old app`.
    pub(crate) struct Home {
        _dir: tempfile::TempDir,
        pub(crate) home: PathBuf,
        pub(crate) targets: Targets,
        pub(crate) store: StoreHandle,
        pub(crate) bus: EventBus,
        key: TestKey,
        /// Where each test release's binary logs its calls.
        log: PathBuf,
        pub(crate) runs: Arc<FakeRuns>,
        pub(crate) launch: FakeLaunch,
    }

    pub(crate) async fn home() -> Home {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let targets = Targets::for_user(&dir.path().join("user"), home.clone());
        let binary = targets.installed_binary();
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        std::fs::write(&binary, format!("#!/bin/sh\necho \"agent-office {OLD}\"\n")).unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(targets.app().join("Contents/Info.plist"), "old app\n").unwrap();
        let (store, bus) = crate::service::store_thread::start(
            paths::db_path(&home),
            false,
            Duration::from_millis(10),
            crate::host::Hosts::built_in(),
        )
        .await
        .unwrap();
        Home {
            log: dir.path().join("binary.log"),
            _dir: dir,
            home,
            targets,
            store,
            bus,
            key: TestKey::new(),
            runs: Arc::new(FakeRuns::default()),
            launch: FakeLaunch::default(),
        }
    }

    impl Home {
        pub(crate) fn archive(
            &self,
            version: &str,
            reports: &str,
            check_exit: i32,
            twist: Twist,
        ) -> Vec<u8> {
            archive(&self.log, version, reports, check_exit, twist)
        }

        pub(crate) fn good_archive(&self) -> Vec<u8> {
            good_archive(&self.log)
        }

        /// The calls the test releases' binaries logged.
        fn calls(&self) -> Vec<String> {
            std::fs::read_to_string(&self.log)
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect()
        }

        pub(crate) fn installed(&self) -> Vec<u8> {
            std::fs::read(self.targets.installed_binary()).unwrap()
        }

        /// The installed app's `Info.plist`.
        pub(crate) fn app_info(&self) -> String {
            std::fs::read_to_string(self.targets.app().join("Contents/Info.plist"))
                .unwrap_or_default()
        }

        /// The names in the applications folder that start with a dot.
        fn hidden_apps(&self) -> Vec<String> {
            std::fs::read_dir(&self.targets.applications)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with('.'))
                .collect()
        }

        /// The installed binary, the same bytes as before.
        pub(crate) fn assert_unchanged(&self, before: &[u8]) {
            assert_eq!(self.installed(), before, "the installed binary changed");
        }

        /// A feed for `config` whose prerelease manifest names `version`
        /// with `archive`'s checksum and size, as `edit` leaves them.
        pub(crate) fn feed(
            &self,
            config: &UpdateConfig,
            version: &str,
            archive: &[u8],
            edit: impl FnOnce(&mut Manifest),
        ) -> FeedHttp {
            self.feed_signed_by(&self.key, config, version, archive, edit)
        }

        /// [`Self::feed`] with the manifest signed by `key`.
        fn feed_signed_by(
            &self,
            key: &TestKey,
            config: &UpdateConfig,
            version: &str,
            archive: &[u8],
            edit: impl FnOnce(&mut Manifest),
        ) -> FeedHttp {
            let mut m = manifest(version, UpdateChannel::Prerelease);
            m.sha256 = sha256_hex(archive);
            m.size = archive.len() as u64;
            edit(&mut m);
            let signed = bytes(&m);
            let url = manifest_url(UpdateChannel::Prerelease);
            let at = |u: &str| config.fetch_url(u).unwrap();
            let mut http = FeedHttp::default();
            http.gets
                .insert(at(&format!("{url}.minisig")), key.sign(&signed));
            http.gets.insert(at(&url), signed);
            http.archives.insert(at(&m.url), archive.to_vec());
            http
        }

        /// An installer for the service on this home, with the home's fake
        /// run hold and `launchctl`, as a build that isn't a dev build.
        pub(crate) fn installer<C: Codesign>(
            &self,
            config: UpdateConfig,
            http: FeedHttp,
            codesign: C,
        ) -> Installer<FeedHttp, C> {
            let checker = Arc::new(Checker::new(
                self.store.clone(),
                http,
                config,
                self.key.keys(),
                true,
            ));
            Installer::new(checker, codesign, self.home.clone(), true)
                .with_targets(self.targets.clone())
                .with_runs(Arc::clone(&self.runs) as Arc<dyn RunHold>)
                .with_launchctl(self.launch.factory())
                .with_dev_build(false)
                .with_needs_installed_run(false)
        }

        pub(crate) async fn state(&self) -> ao_core::updates::UpdateState {
            self.store.run(|s| s.update_state()).await.unwrap()
        }

        pub(crate) async fn set_mode(&self, mode: UpdateMode) {
            self.store
                .run(move |s| s.set_update_setting(Some(mode), None, 1, true))
                .await
                .unwrap();
        }
    }

    /// The real feed, as a release build without test hooks has it.
    pub(crate) fn release_config() -> UpdateConfig {
        UpdateConfig::from_vars_in(|_| None, false, false)
    }

    /// A debug build with test hooks on, a test feed and no `codesign`
    /// stand-in.
    fn hooked_config() -> UpdateConfig {
        UpdateConfig::from_vars_in(
            |k| (k == "AGENT_OFFICE_TEST_FEED_URL").then(|| "http://127.0.0.1:9/".into()),
            true,
            true,
        )
    }

    fn asked() -> Request {
        Request {
            to: None,
            caller: Caller::Asked,
        }
    }

    fn auto() -> Request {
        Request {
            to: None,
            caller: Caller::Auto,
        }
    }

    /// The `UpdateChanged` events received since the last call.
    pub(crate) fn update_events(rx: &mut broadcast::Receiver<Envelope>) -> usize {
        let mut n = 0;
        while let Ok(envelope) = rx.try_recv() {
            if matches!(envelope.event, Event::UpdateChanged) {
                n += 1;
            }
        }
        n
    }

    /// Lets the store thread run what a dropped guard queued.
    pub(crate) async fn settle(store: &StoreHandle) {
        store.run(|_| Ok(())).await.unwrap();
    }

    /// Runs `request` and expects it to stop with `code`.
    async fn stops_with<C: Codesign>(
        installer: &Installer<FeedHttp, C>,
        request: Request,
        code: &str,
    ) {
        match installer.prepare(request).await {
            Err(e) => assert_eq!(e.code(), code, "{e}"),
            Ok(p) => panic!("expected {code}, but {} was prepared", p.manifest.version),
        }
    }

    #[tokio::test]
    async fn prepare_verifies_checks_and_backs_up() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let codesign = FakeCodesign::default();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, codesign.clone());
        let prepared = installer.prepare(asked()).await.unwrap();

        assert_eq!(prepared.manifest.version, NEW);
        assert_eq!(prepared.guard.from(), OLD);
        assert_eq!(prepared.guard.to(), Some(NEW));
        assert_eq!(
            prepared.release,
            version_dir(&h.home, NEW)
                .join("release")
                .join(top_name(NEW))
        );
        // Both pinned requirements were checked, binary first, on the
        // release's app.
        assert_eq!(
            codesign.requirements(),
            vec![
                signing::AGENT_OFFICE_REQ.to_owned(),
                signing::NOTIFIER_REQ.to_owned()
            ]
        );
        assert_eq!(
            codesign.paths(),
            vec![
                release_binary(&prepared.release),
                release_app(&prepared.release)
            ]
        );
        // The new binary ran twice, both times in the check folder with
        // its home there; the preflight ran on the copy, not the live
        // database.
        let check = version_dir(&h.home, NEW).join("check");
        let inside = format!(
            "{} | {}",
            check.display(),
            version_dir(&h.home.canonicalize().unwrap(), NEW)
                .join("check")
                .display()
        );
        assert_eq!(
            h.calls(),
            [
                format!("--version | {inside}"),
                format!("service check --home {} | {inside}", check.display()),
            ]
        );
        // The copy is gone once the preflight is done.
        assert!(!check.exists());
        assert!(backup_path(&h.home, NEW).exists());
        let installing = h.state().await.installing.unwrap();
        assert_eq!(installing.to, NEW);
        // Nothing is replaced before the swap.
        h.assert_unchanged(&before);

        // A prepared install that is dropped records `cancelled`.
        drop(prepared);
        settle(&h.store).await;
        let state = h.state().await;
        assert_eq!(state.installing, None);
        assert_eq!(state.last_install.unwrap().outcome, outcome::CANCELLED);
    }

    #[tokio::test]
    async fn install_refuses_checksum_mismatch() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |m| {
            m.sha256 = "ab".repeat(32)
        });
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "checksum_mismatch").await;
        // Nothing was unpacked.
        assert!(!version_dir(&h.home, NEW).join("release").exists());
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn download_stops_past_manifest_size() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let archive = h.good_archive();
        let http = h.feed(&config, NEW, &archive, |m| m.size -= 1);
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "download_failed").await;
        let asset = manifest::asset_name(NEW);
        assert!(
            !version_dir(&h.home, NEW).join(asset).exists(),
            "partial file left"
        );
        assert_eq!(
            h.state().await.last_install.unwrap().outcome,
            "download_failed"
        );
        h.assert_unchanged(&before);

        // Held back: automatic installs don't download it again until the
        // next timed check.
        assert!(installer.checker().held_back().is_held(NEW));
        stops_with(&installer, auto(), "nothing_to_install").await;
        assert_eq!(installer.checker().http().downloads(), 1);
        installer.checker().check().await;
        stops_with(&installer, auto(), "download_failed").await;
        assert_eq!(installer.checker().http().downloads(), 2);
    }

    #[tokio::test]
    async fn install_refuses_path_outside_release_folder() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let http = h.feed(&config, NEW, &h.archive(NEW, NEW, 0, Twist::DotDot), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "bad_archive").await;
        // Refused before unpacking.
        assert!(!version_dir(&h.home, NEW).join("release").exists());
        assert!(!version_dir(&h.home, NEW).join("extra").exists());
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn install_refuses_link_entries() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        for twist in [Twist::Symlink, Twist::Fifo] {
            let http = h.feed(&config, NEW, &h.archive(NEW, NEW, 0, twist), |_| {});
            let codesign = FakeCodesign::default();
            let installer = h.installer(config.clone(), http, codesign.clone());
            match installer.prepare(asked()).await {
                Err(UpdateError::BadArchive(why)) => {
                    assert_eq!(why, "an entry is a link or a special file")
                }
                Err(e) => panic!("expected bad_archive, got {e}"),
                Ok(_) => panic!("expected bad_archive"),
            }
            // Refused from the listing, before unpacking.
            assert!(!version_dir(&h.home, NEW).join("release").exists());
            assert!(codesign.asked.lock().unwrap().is_empty());
        }
        assert!(h.calls().is_empty());
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn install_checks_extracted_tree() {
        // The unpacked tree is checked on its own, whatever the listing
        // let through.
        let dir = tempfile::tempdir().unwrap();
        let top = top_name(NEW);
        let bin = dir.path().join(&top).join(APP_NAME).join("Contents/MacOS");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("agent-office"), "x").unwrap();
        assert_eq!(check_tree(dir.path(), &top), Ok(()));
        std::fs::hard_link(bin.join("agent-office"), bin.join("second")).unwrap();
        assert_eq!(
            check_tree(dir.path(), &top),
            Err("a file has more than one hard link")
        );
        std::fs::remove_file(bin.join("second")).unwrap();
        std::fs::create_dir(dir.path().join("other")).unwrap();
        assert_eq!(
            check_tree(dir.path(), &top),
            Err("the archive holds more than the release folder")
        );
        std::fs::remove_dir(dir.path().join("other")).unwrap();
        std::os::unix::fs::symlink("agent-office", bin.join("link")).unwrap();
        assert_eq!(
            check_tree(dir.path(), &top),
            Err("the release holds a link")
        );

        // A second top folder in an archive stops the install.
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let http = h.feed(
            &config,
            NEW,
            &h.archive(NEW, NEW, 0, Twist::SecondTop),
            |_| {},
        );
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "bad_archive").await;
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn install_refuses_unpinned_signature() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let codesign = FakeCodesign::refusing();
        let installer = h.installer(config, http, codesign.clone());
        stops_with(&installer, asked(), "signature_mismatch").await;
        assert_eq!(
            codesign.requirements(),
            vec![signing::AGENT_OFFICE_REQ.to_owned()]
        );
        // The unverified binary never ran, and what was unpacked is gone.
        assert!(h.calls().is_empty(), "{:?}", h.calls());
        assert!(!version_dir(&h.home, NEW).join("check").exists());
        assert!(!version_dir(&h.home, NEW).join("release").exists());
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn install_refuses_wrong_reported_version() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let http = h.feed(
            &config,
            NEW,
            &h.archive(NEW, "0.2.1", 0, Twist::None),
            |_| {},
        );
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "wrong_version").await;
        assert_eq!(h.calls().len(), 1, "only --version ran");
        assert!(!version_dir(&h.home, NEW).join("check").exists());
        assert!(!version_dir(&h.home, NEW).join("release").exists());
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn install_sets_aside_failed_preflight() {
        let h = home().await;
        let before = h.installed();
        h.set_mode(UpdateMode::Auto).await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.archive(NEW, NEW, 1, Twist::None), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "preflight_failed").await;
        let state = h.state().await;
        assert_eq!(state.skipped, vec![NEW.to_owned()]);
        assert_eq!(state.last_install.unwrap().outcome, "preflight_failed");
        assert!(!backup_path(&h.home, NEW).exists());
        h.assert_unchanged(&before);

        // Later automatic installs skip it without downloading.
        let downloads = installer.checker().http().downloads();
        stops_with(&installer, auto(), "nothing_to_install").await;
        assert_eq!(installer.checker().http().downloads(), downloads);
        // And an asked install without the version named does too.
        stops_with(&installer, asked(), "nothing_to_install").await;
        assert_eq!(installer.checker().http().downloads(), downloads);
    }

    #[tokio::test]
    async fn failed_verify_holds_until_next_check() {
        let h = home().await;
        let before = h.installed();
        h.set_mode(UpdateMode::Auto).await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::refusing());
        let downloads = || installer.checker().http().downloads();

        stops_with(&installer, auto(), "signature_mismatch").await;
        assert_eq!(downloads(), 1);
        assert!(installer.checker().held_back().is_held(NEW));
        let recorded = h.state().await.last_install;
        assert_eq!(recorded.as_ref().unwrap().outcome, "signature_mismatch");

        // Held back: not downloaded again, and nothing more recorded.
        stops_with(&installer, auto(), "nothing_to_install").await;
        stops_with(&installer, auto(), "nothing_to_install").await;
        assert_eq!(downloads(), 1);
        assert_eq!(h.state().await.last_install, recorded);

        // The next timed check ends the hold.
        installer.checker().check().await;
        assert!(!installer.checker().held_back().is_held(NEW));
        stops_with(&installer, auto(), "signature_mismatch").await;
        assert_eq!(downloads(), 2);
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn auto_install_failing_after_download_is_held() {
        let h = home().await;
        let before = h.installed();
        h.set_mode(UpdateMode::Auto).await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let updates = super::super::Updates::new(Arc::clone(&installer), Restart::default());
        let downloads = || installer.checker().http().downloads();
        // The record backup can't be written: a local failure, not the
        // release's.
        std::fs::write(h.home.join("backups"), "not a folder").unwrap();

        stops_with(&installer, auto(), "io").await;
        assert_eq!(downloads(), 1);
        assert!(installer.checker().held_back().is_held(NEW));
        // The loop's own gate sees nothing to install, and an install that
        // gets past it anyway is refused before downloading.
        let quiet = super::super::auto::AutoInstall::quiet(&updates)
            .await
            .unwrap();
        assert_eq!(gate(Caller::Auto, &quiet), Err(Wait::NothingAvailable));
        stops_with(&installer, auto(), "nothing_to_install").await;
        assert_eq!(downloads(), 1);

        // The next timed check ends the hold.
        installer.checker().check().await;
        assert!(!installer.checker().held_back().is_held(NEW));
        stops_with(&installer, auto(), "io").await;
        assert_eq!(downloads(), 2);
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn auto_gate_stop_holds_version() {
        let h = home().await;
        let before = h.installed();
        h.set_mode(UpdateMode::Auto).await;
        // A run opens between the early refusal and the gate.
        h.runs.opens_at_gate.store(true, Ordering::SeqCst);
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        let stopped = swap_ends(&installer, auto()).await.unwrap_err();
        assert_eq!(stopped.code(), "run_open");
        assert!(installer.checker().held_back().is_held(NEW));
        h.runs.opens_at_gate.store(false, Ordering::SeqCst);
        stops_with(&installer, auto(), "nothing_to_install").await;
        assert_eq!(installer.checker().http().downloads(), 1);
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    async fn service_floor_falls_back_to_own_version() {
        let h = home().await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        let cli = Installer::new(
            Arc::clone(installer.checker()),
            FakeCodesign::default(),
            h.home.clone(),
            false,
        )
        .with_targets(h.targets.clone());
        // The installed binary reports no version, then is missing.
        std::fs::write(h.targets.installed_binary(), "#!/bin/sh\necho garbage\n").unwrap();
        assert_eq!(
            installer.installed_version().await.as_deref(),
            Some(VERSION)
        );
        assert_eq!(cli.installed_version().await, None);
        std::fs::remove_file(h.targets.installed_binary()).unwrap();
        assert_eq!(
            installer.installed_version().await.as_deref(),
            Some(VERSION)
        );
        assert_eq!(cli.installed_version().await, None);
    }

    #[tokio::test]
    async fn preflight_removes_database_copy() {
        let h = home().await;
        let check = version_dir(&h.home, NEW).join("check");
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        let prepared = installer.prepare(asked()).await.unwrap();
        assert!(!check.exists(), "the copy stayed after a passing preflight");
        drop(prepared);
        settle(&h.store).await;

        let h = home().await;
        let check = version_dir(&h.home, NEW).join("check");
        let config = release_config();
        let http = h.feed(&config, NEW, &h.archive(NEW, NEW, 1, Twist::None), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "preflight_failed").await;
        assert!(!check.exists(), "the copy stayed after a failed preflight");
    }

    #[tokio::test]
    async fn install_retries_same_version_cleanly() {
        let h = home().await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let codesign = FakeCodesign::refusing();
        let installer = h.installer(config, http, codesign.clone());
        stops_with(&installer, asked(), "signature_mismatch").await;

        // Leftovers from the stopped run, and stale copies in the way.
        let dir = version_dir(&h.home, NEW);
        std::fs::write(dir.join("stale"), "x").unwrap();
        std::fs::create_dir_all(dir.join("check")).unwrap();
        std::fs::write(paths::db_path(&dir.join("check")), "not a database").unwrap();
        std::fs::create_dir_all(h.home.join("backups")).unwrap();
        std::fs::write(backup_path(&h.home, NEW), "not a database").unwrap();

        codesign.refuse.store(false, Ordering::SeqCst);
        let prepared = installer.prepare(asked()).await.unwrap();
        assert_eq!(installer.checker().http().downloads(), 2);
        assert!(!dir.join("stale").exists());
        assert!(!dir.join("check").exists());
        let copy = backup_path(&h.home, NEW);
        let conn = rusqlite::Connection::open(&copy).unwrap();
        let schema: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert!(schema > 0, "{} isn't a fresh copy", copy.display());
        drop(prepared);
    }

    #[tokio::test]
    async fn backup_keeps_newest_three() {
        let h = home().await;
        for v in ["0.2.0", "0.2.1", "0.2.2", "0.2.3"] {
            let path = backup(&h.store, &h.home, v).await.unwrap();
            assert!(path.exists());
        }
        let mut left: Vec<String> = std::fs::read_dir(h.home.join("backups"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "agent-office-pre-0.2.1.sqlite",
                "agent-office-pre-0.2.2.sqlite",
                "agent-office-pre-0.2.3.sqlite"
            ]
        );
        // Writing the same version again replaces its copy.
        backup(&h.store, &h.home, "0.2.3").await.unwrap();
        assert_eq!(
            std::fs::read_dir(h.home.join("backups")).unwrap().count(),
            3
        );
    }

    #[tokio::test]
    async fn install_failure_clears_installing() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::refusing());
        let mut events = h.bus.subscribe();
        stops_with(&installer, asked(), "signature_mismatch").await;
        let state = h.state().await;
        assert_eq!(state.installing, None);
        let last = state.last_install.unwrap();
        assert_eq!(
            (
                last.from.as_str(),
                last.to.as_deref(),
                last.outcome.as_str()
            ),
            (OLD, Some(NEW), "signature_mismatch")
        );
        // The check's, setting `installing`, and the end.
        assert_eq!(update_events(&mut events), 3);
        h.assert_unchanged(&before);

        // An early refusal is one write after the check's: `installing`
        // was never set.
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        h.runs.in_flight.store(true, Ordering::SeqCst);
        stops_with(&installer, asked(), "run_open").await;
        h.runs.in_flight.store(false, Ordering::SeqCst);
        assert_eq!(update_events(&mut events), 1);
        assert_eq!(h.state().await.last_install.unwrap().outcome, "run_open");

        // Nothing to install records nothing, as `update_running` doesn't:
        // only the check's write.
        let config = release_config();
        let http = h.feed(&config, OLD, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "nothing_to_install").await;
        assert_eq!(update_events(&mut events), 1);
        assert_eq!(h.state().await.last_install.unwrap().outcome, "run_open");
    }

    #[tokio::test]
    async fn test_hooks_without_codesign_never_run_it() {
        let h = home().await;
        let before = h.installed();
        let config = hooked_config();
        assert_eq!(config.codesign, None);
        let codesign = ProgramCodesign::for_config(&config);
        assert_eq!(codesign.program(), None);
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, codesign);
        stops_with(&installer, asked(), "signature_mismatch").await;
        assert!(!version_dir(&h.home, NEW).join("check").exists());
        h.assert_unchanged(&before);

        // Outside test hooks it is the real one, by absolute path.
        let real = ProgramCodesign::for_config(&release_config());
        assert_eq!(real.program(), Some(Path::new(CODESIGN)));
    }

    #[tokio::test]
    async fn install_compares_with_installed_binary() {
        let h = home().await;
        std::fs::write(
            h.targets.installed_binary(),
            "#!/bin/sh\necho \"agent-office 0.3.0\"\n",
        )
        .unwrap();
        let before = h.installed();
        // A dev service without test hooks, offered 0.2.0.
        let config = release_config();
        assert!(!config.test_hooks);
        let http = h.feed(&config, "0.2.0", &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "nothing_to_install").await;
        assert_eq!(installer.checker().http().downloads(), 0);
        assert_eq!(h.state().await.last_install, None);
        h.assert_unchanged(&before);

        // `--to` must name what the manifest offers.
        let request = Request {
            to: Some("0.4.0".into()),
            caller: Caller::Asked,
        };
        stops_with(&installer, request, "nothing_to_install").await;
        assert_eq!(installer.checker().http().downloads(), 0);

        // Under test hooks the service compares with its own version.
        let config = hooked_config();
        let http = h.feed(&config, "0.2.0", &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        assert_eq!(
            installer.installed_version().await.as_deref(),
            Some(VERSION)
        );
    }

    #[tokio::test]
    async fn second_installer_refuses_update_running() {
        let h = home().await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        let first = installer.prepare(asked()).await.unwrap();
        let requests = installer.checker().http().requests();
        let recorded = h.state().await;

        stops_with(&installer, asked(), "update_running").await;
        // No lock taken, no request made, nothing recorded.
        assert_eq!(installer.checker().http().requests(), requests);
        assert_eq!(h.state().await, recorded);

        // Once the first ends, the lock is free again.
        first.guard.finish(outcome::SWAP_FAILED).await.unwrap();
        let again = installer.prepare(asked()).await.unwrap();
        drop(again);
    }

    #[test]
    fn reported_version_reads_version_output() {
        assert_eq!(
            reported_version(b"agent-office 0.2.0\n").as_deref(),
            Some("0.2.0")
        );
        assert_eq!(
            reported_version(b"agent-office 0.0.0-dev+abc1234").as_deref(),
            Some("0.0.0-dev+abc1234")
        );
        assert_eq!(reported_version(b"something 0.2.0"), None);
        assert_eq!(reported_version(b"agent-office not-a-version"), None);
    }

    #[test]
    fn unpacked_app_gets_app_modes() {
        // Unpacked under umask 077, or carrying odd bits from the archive.
        let dir = tempfile::tempdir().unwrap();
        let macos = dir.path().join("top").join(APP_NAME).join("Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o7777;
        let set = |p: &Path, m: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
        };
        let (exe, setuid, plist) = (
            macos.join("agent-office"),
            macos.join("Agent Office"),
            macos.parent().unwrap().join("Info.plist"),
        );
        for (file, m) in [(&exe, 0o700), (&setuid, 0o4755), (&plist, 0o600)] {
            std::fs::write(file, "x").unwrap();
            set(file, m);
        }
        set(&macos, 0o700);
        app_modes(&dir.path().join("top")).unwrap();
        assert_eq!(mode(&exe), 0o755);
        assert_eq!(mode(&setuid), 0o755);
        assert_eq!(mode(&plist), 0o644);
        assert_eq!(mode(&macos), 0o755);
    }

    #[test]
    fn listed_paths_stay_in_release_folder() {
        for (name, refused) in [
            ("agent-office-0.2.0/", None),
            (
                "agent-office-0.2.0/Agent Office.app/Contents/MacOS/agent-office",
                None,
            ),
            ("/agent-office-0.2.0/x", Some("an entry's path is absolute")),
            (
                "agent-office-0.2.0/../x",
                Some("an entry's path contains .."),
            ),
            (
                "./agent-office-0.2.0/x",
                Some("an entry is outside the release folder"),
            ),
            (
                "agent-office-0.2.00/x",
                Some("an entry is outside the release folder"),
            ),
        ] {
            assert_eq!(
                listed_path_refused(name, "agent-office-0.2.0"),
                refused,
                "{name}"
            );
        }
    }

    /// Runs the real `codesign` on an ad hoc signed binary (this test's
    /// own executable, which the linker signs ad hoc): it verifies as
    /// signed, but not against the pinned requirement. Nothing is signed.
    #[tokio::test]
    #[ignore = "runs the real codesign; run by hand"]
    async fn real_codesign_rejects_adhoc_binary() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("agent-office");
        std::fs::copy(std::env::current_exe().unwrap(), &binary).unwrap();
        let shown = std::process::Command::new(CODESIGN)
            .args(["--display", "--verbose=2"])
            .arg(&binary)
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&shown.stderr).contains("Signature=adhoc"),
            "the copy isn't ad hoc signed"
        );
        let plain = std::process::Command::new(CODESIGN)
            .args(["--verify", "--strict"])
            .arg(&binary)
            .status()
            .unwrap();
        assert!(plain.success(), "the ad hoc signature itself should verify");
        let real = ProgramCodesign::for_config(&release_config());
        assert!(!real.verify(&binary, signing::AGENT_OFFICE_REQ).await);
        // The same check passes a binary that meets its requirement.
        assert!(
            real.verify(Path::new("/bin/ls"), "identifier \"com.apple.ls\"")
                .await
        );
    }

    #[tokio::test]
    async fn binary_version_stops_at_its_limit() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("agent-office");
        std::fs::write(&binary, "#!/bin/sh\nexec /bin/sleep 30\n").unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        let started = std::time::Instant::now();
        let reported = binary_version(&binary, Duration::from_millis(200), None).await;
        assert_eq!(reported, None);
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[tokio::test]
    async fn aborted_auto_install_clears_installing() {
        let h = home().await;
        let config = release_config();
        let mut http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        http.stall = true;
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let task = tokio::spawn({
            let installer = Arc::clone(&installer);
            async move { installer.prepare(auto()).await.map(|p| p.manifest.version) }
        });
        // Wait until the download has started, then abort the task.
        for _ in 0..500 {
            if installer.checker().http().downloads() > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(installer.checker().http().downloads(), 1);
        assert_eq!(h.state().await.installing.unwrap().to, NEW);
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        settle(&h.store).await;

        let state = h.state().await;
        assert_eq!(state.installing, None);
        assert_eq!(state.last_install.unwrap().outcome, outcome::CANCELLED);
        // The lock is free.
        assert!(take_lock(&h.home).await.is_ok());
    }

    /// Runs `request` to its end in this task; the version swapped in.
    async fn swap_ends<C: Codesign>(
        installer: &Installer<FeedHttp, C>,
        request: Request,
    ) -> Result<String, UpdateError> {
        installer.run(request, None).await
    }

    #[tokio::test]
    async fn swap_replaces_binary_and_notifier() {
        let h = home().await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let restart = Restart::default();
        let ticket = spawn(Arc::clone(&installer), asked(), restart.clone());
        assert_eq!(ticket.done.await.unwrap().unwrap(), NEW);
        ticket.task.await.unwrap();
        assert!(restart.requested());

        // The checked app, swapped in whole (binary, main executable and
        // Info.plist) and registered again.
        assert_eq!(h.app_info(), "fake app\n");
        let binary = String::from_utf8(h.installed()).unwrap();
        assert!(binary.contains(&format!("agent-office {NEW}")), "{binary}");
        for exe in [h.targets.installed_binary(), h.targets.app_executable()] {
            let mode = std::fs::metadata(&exe).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755, "{}", exe.display());
        }
        assert_eq!(
            h.launch.calls(),
            [format!("register {}", h.targets.app().display())]
        );
        // The old app, which the swap left at the release's path, is kept
        // in the home, and nothing else was put in the applications folder.
        let release = version_dir(&h.home, NEW)
            .join("release")
            .join(top_name(NEW));
        assert!(!release.join(APP_NAME).exists());
        let kept = h.home.join("updates/previous").join(APP_NAME);
        assert_eq!(
            std::fs::read_to_string(kept.join("Contents/Info.plist")).unwrap(),
            "old app\n"
        );
        assert!(h.hidden_apps().is_empty(), "{:?}", h.hidden_apps());
        // What the next start reads.
        let file: StateFile =
            serde_json::from_slice(&std::fs::read(state_file_path(&h.home)).unwrap()).unwrap();
        assert_eq!(
            (file.from.as_str(), file.to.as_str(), file.auto),
            (OLD, NEW, false)
        );
        assert_eq!(file.from_schema, Some(ao_core::db::SCHEMA_VERSION));
        assert_eq!(file.starts, 0);
        // Left for the restart: `installing`, the hold and the lock.
        assert_eq!(h.state().await.installing.unwrap().to, NEW);
        assert!(h.runs.held());
        assert!(matches!(
            take_lock(&h.home).await,
            Err(UpdateError::UpdateRunning)
        ));
    }

    #[test]
    fn keep_earlier_never_fills_a_stale_copy() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let earlier = dir.path().join("release/Agent Office.app");
        std::fs::create_dir_all(earlier.join("Contents")).unwrap();
        std::fs::write(earlier.join("Contents/Info.plist"), "old app\n").unwrap();
        // What is left of an earlier kept copy, and can't be removed.
        let locked = super::super::guard::previous_dir(&home).join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::write(locked.join("file"), "x").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();

        keep_earlier(&home, &earlier);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();

        // Nothing was kept in the stale folder, and the earlier app went as
        // before.
        assert!(!super::super::guard::previous_app(&home).exists());
        assert!(!earlier.exists());
    }

    #[tokio::test]
    async fn swap_keeps_previous_app_in_home() {
        for cross in [false, true] {
            let h = home().await;
            // An earlier kept copy is replaced.
            let kept = h.home.join("updates/previous").join(APP_NAME);
            std::fs::create_dir_all(kept.join("Contents")).unwrap();
            std::fs::write(kept.join("Contents/Info.plist"), "older app\n").unwrap();
            let old_binary = h.installed();
            let config = release_config();
            let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
            let installer = h
                .installer(config, http, FakeCodesign::default())
                .with_cross_volume(cross);
            assert_eq!(swap_ends(&installer, asked()).await.unwrap(), NEW);

            assert_eq!(h.app_info(), "fake app\n", "cross: {cross}");
            assert_eq!(
                std::fs::read_to_string(kept.join("Contents/Info.plist")).unwrap(),
                "old app\n",
                "cross: {cross}"
            );
            assert_eq!(
                std::fs::read(kept.join(APP_BINARY)).unwrap(),
                old_binary,
                "cross: {cross}"
            );
            // No other copy of it is left in the applications folder.
            assert!(
                h.hidden_apps().is_empty(),
                "cross: {cross}: {:?}",
                h.hidden_apps()
            );
            let file: StateFile =
                serde_json::from_slice(&std::fs::read(state_file_path(&h.home)).unwrap()).unwrap();
            assert_eq!(file.from_schema, Some(ao_core::db::SCHEMA_VERSION));
            assert_eq!(file.starts, 0);
        }
    }

    #[tokio::test]
    async fn quiet_gate_rechecked_before_swap() {
        let h = home().await;
        let before = h.installed();
        // A run opens between the early refusal and the gate.
        h.runs.opens_at_gate.store(true, Ordering::SeqCst);
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        let stopped = swap_ends(&installer, asked()).await.unwrap_err();
        assert_eq!(stopped.code(), "run_open");

        // The gate was checked under the hold, which is cleared again.
        assert_eq!(h.runs.holds(), 1);
        assert!(!h.runs.held());
        // Nothing replaced.
        h.assert_unchanged(&before);
        assert_eq!(h.app_info(), "old app\n");
        assert!(h.launch.calls().is_empty());
        assert!(!state_file_path(&h.home).exists());
        let state = h.state().await;
        assert_eq!(state.installing, None);
        assert_eq!(state.last_install.unwrap().outcome, "run_open");

        // An automatic install stopped there records nothing.
        h.set_mode(UpdateMode::Auto).await;
        let recorded = h.state().await.last_install;
        let stopped = swap_ends(&installer, auto()).await.unwrap_err();
        assert_eq!(stopped.code(), "run_open");
        assert!(!h.runs.held());
        let state = h.state().await;
        assert_eq!(state.installing, None);
        assert_eq!(state.last_install, recorded);
        h.assert_unchanged(&before);
    }

    #[tokio::test]
    #[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's chflags")]
    async fn swap_failure_clears_hold_and_keeps_running() {
        // The applications folder isn't writable, so the swap is refused;
        // then the rename of an app that can't be moved fails.
        for case in ["applications not writable", "rename fails"] {
            let h = home().await;
            let before = h.installed();
            let config = release_config();
            let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
            let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
            let apps = h.targets.applications.clone();
            let _unlock = Unlock(h.targets.app());
            if case == "rename fails" {
                let locked = std::process::Command::new("/usr/bin/chflags")
                    .arg("uchg")
                    .arg(h.targets.app())
                    .status()
                    .unwrap();
                assert!(locked.success());
            } else {
                std::fs::set_permissions(&apps, std::fs::Permissions::from_mode(0o555)).unwrap();
            }
            let restart = Restart::default();
            let ticket = spawn(Arc::clone(&installer), asked(), restart.clone());
            let stopped = ticket.done.await.unwrap().unwrap_err();
            std::fs::set_permissions(&apps, std::fs::Permissions::from_mode(0o755)).unwrap();
            drop(_unlock);
            assert_eq!(stopped.code(), "swap_failed", "{case}");

            // The old app is whole, the state file is gone, and the
            // service keeps running with runs free to start.
            h.assert_unchanged(&before);
            assert_eq!(h.app_info(), "old app\n", "{case}");
            assert!(h.hidden_apps().is_empty(), "{case}: {:?}", h.hidden_apps());
            assert!(!state_file_path(&h.home).exists(), "{case}");
            assert!(!restart.requested());
            assert!(!h.runs.held());
            let state = h.state().await;
            assert_eq!(state.installing, None);
            assert_eq!(
                state.last_install.unwrap().outcome,
                super::super::error::outcome::SWAP_FAILED
            );
            // An asked install never sets a version aside.
            assert!(state.skipped.is_empty());
            // The lock is free again.
            assert!(take_lock(&h.home).await.is_ok());
        }
    }

    #[tokio::test]
    #[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's chflags")]
    async fn swap_goes_through_a_checked_copy_across_volumes() {
        // The new app ends up installed from its copy in the applications
        // folder; the earlier app, left at the copy's temp name, is gone
        // from there (kept in the home).
        let h = home().await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let codesign = FakeCodesign::default();
        let installer = Arc::new(
            h.installer(config, http, codesign.clone())
                .with_cross_volume(true),
        );
        let ticket = spawn(Arc::clone(&installer), asked(), Restart::default());
        assert_eq!(ticket.done.await.unwrap().unwrap(), NEW);
        ticket.task.await.unwrap();
        assert_eq!(h.app_info(), "fake app\n");
        let binary = String::from_utf8(h.installed()).unwrap();
        assert!(binary.contains(&format!("agent-office {NEW}")), "{binary}");
        assert!(h.hidden_apps().is_empty(), "{:?}", h.hidden_apps());
        // The copy was checked again: both requirements, twice, the second
        // time on the staged copy in the applications folder.
        assert_eq!(codesign.asked.lock().unwrap().len(), 4);
        let paths = codesign.paths();
        let release_app = release_app(
            &version_dir(&h.home, NEW)
                .join("release")
                .join(top_name(NEW)),
        );
        assert_eq!(paths[..2], [release_app.join(APP_BINARY), release_app]);
        let staged = h
            .targets
            .applications
            .join(format!(".{APP_NAME}.{}.tmp", std::process::id()));
        assert_eq!(paths[2..], [staged.join(APP_BINARY), staged]);
        // Only a copy moved; the release keeps its own app.
        let release = version_dir(&h.home, NEW)
            .join("release")
            .join(top_name(NEW));
        assert!(release.join(APP_NAME).is_dir());

        // A swap that fails after the copy was made removes the copy.
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = Arc::new(
            h.installer(config, http, FakeCodesign::default())
                .with_cross_volume(true),
        );
        let unlock = Unlock(h.targets.app());
        let locked = std::process::Command::new("/usr/bin/chflags")
            .arg("uchg")
            .arg(h.targets.app())
            .status()
            .unwrap();
        assert!(locked.success());
        let ticket = spawn(Arc::clone(&installer), asked(), Restart::default());
        let stopped = ticket.done.await.unwrap().unwrap_err();
        drop(unlock);
        assert_eq!(stopped.code(), "swap_failed");
        h.assert_unchanged(&before);
        assert_eq!(h.app_info(), "old app\n");
        assert!(h.hidden_apps().is_empty(), "{:?}", h.hidden_apps());
        assert!(!state_file_path(&h.home).exists());

        // With no launchctl to register through, nothing is copied at all.
        let h = home().await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let codesign = FakeCodesign::default();
        let installer = Arc::new(
            h.installer(config, http, codesign.clone())
                .with_cross_volume(true),
        );
        h.launch.missing.store(true, Ordering::SeqCst);
        let ticket = spawn(Arc::clone(&installer), asked(), Restart::default());
        let stopped = ticket.done.await.unwrap().unwrap_err();
        assert_eq!(stopped.code(), "swap_failed");
        assert_eq!(
            codesign.asked.lock().unwrap().len(),
            2,
            "no copy was checked"
        );
        assert!(h.hidden_apps().is_empty(), "{:?}", h.hidden_apps());
        assert_eq!(h.app_info(), "old app\n");
    }

    /// Clears the immutable flag when dropped, so the temp dir can be
    /// removed even if the test fails.
    pub(crate) struct Unlock(pub(crate) PathBuf);

    impl Drop for Unlock {
        fn drop(&mut self) {
            let _ = std::process::Command::new("/usr/bin/chflags")
                .arg("nouchg")
                .arg(&self.0)
                .status();
        }
    }

    #[tokio::test]
    async fn cross_volume_copy_is_checked_again() {
        // When the home is on another volume, the checked app is copied
        // into the applications folder under a temp name, and that copy is
        // checked again before anything is swapped.
        let h = home().await;
        let release = h.home.join("release");
        let app = release.join(APP_NAME);
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/Info.plist"), "fake app\n").unwrap();
        std::fs::write(app.join("Contents/MacOS/agent-office"), "new").unwrap();

        let codesign = FakeCodesign::default();
        let copy = stage_in_applications(&codesign, &app, &h.targets)
            .await
            .unwrap();
        assert_eq!(copy.parent(), Some(h.targets.applications.as_path()));
        assert!(
            copy.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".Agent Office.app.")
        );
        assert_eq!(
            std::fs::read(copy.join("Contents/MacOS/agent-office")).unwrap(),
            b"new"
        );
        assert_eq!(
            codesign.requirements(),
            vec![
                signing::AGENT_OFFICE_REQ.to_owned(),
                signing::NOTIFIER_REQ.to_owned()
            ]
        );
        // The copy was checked, not the app it came from.
        let staged = h
            .targets
            .applications
            .join(format!(".{APP_NAME}.{}.tmp", std::process::id()));
        assert_eq!(copy, staged);
        assert_eq!(codesign.paths(), vec![staged.join(APP_BINARY), staged]);
        std::fs::remove_dir_all(&copy).unwrap();

        // A copy that fails its check is removed, and nothing is swapped.
        let refused = stage_in_applications(&FakeCodesign::refusing(), &app, &h.targets)
            .await
            .unwrap_err();
        assert_eq!(refused.code(), "swap_failed");
        assert!(h.hidden_apps().is_empty(), "{:?}", h.hidden_apps());
        assert_eq!(h.app_info(), "old app\n");
    }

    #[tokio::test]
    async fn install_cancelled_clears_hold_and_installing() {
        // A caller that goes away after the gate doesn't stop the install.
        let h = home().await;
        h.launch
            .block
            .lock()
            .unwrap()
            .replace(Duration::from_millis(300));
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let restart = Restart::default();
        let Ticket {
            started,
            done,
            task,
        } = spawn(Arc::clone(&installer), asked(), restart.clone());
        for _ in 0..500 {
            if h.runs.holds() > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(h.runs.holds(), 1, "the install never reached its gate");
        drop(started);
        drop(done);
        task.await.unwrap();
        assert!(restart.requested());
        assert_eq!(h.launch.calls().len(), 1);
        assert_eq!(h.app_info(), "fake app\n");

        // The install task itself aborted during the download.
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let mut http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        http.stall = true;
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let restart = Restart::default();
        let ticket = spawn(Arc::clone(&installer), asked(), restart.clone());
        for _ in 0..500 {
            if installer.checker().http().downloads() > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(h.state().await.installing.unwrap().to, NEW);
        ticket.task.abort();
        assert!(
            ticket.done.await.is_err(),
            "an aborted install answers nothing"
        );
        settle(&h.store).await;
        let state = h.state().await;
        assert_eq!(state.installing, None);
        assert_eq!(state.last_install.unwrap().outcome, outcome::CANCELLED);
        assert!(!h.runs.held());
        assert!(take_lock(&h.home).await.is_ok());
        assert!(!restart.requested());
        h.assert_unchanged(&before);

        // And aborted under the hold, while its gate counts the runs: the
        // hold is cleared too. (The swap itself runs to its end without
        // yielding, so it can't be cut short.)
        let h = home().await;
        h.runs
            .gate_delay
            .lock()
            .unwrap()
            .replace(Duration::from_secs(5));
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let ticket = spawn(Arc::clone(&installer), asked(), Restart::default());
        for _ in 0..500 {
            if h.runs.held() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(h.runs.held());
        ticket.task.abort();
        let _ = ticket.task.await;
        settle(&h.store).await;
        assert!(!h.runs.held());
        let state = h.state().await;
        assert_eq!(state.installing, None);
        assert_eq!(state.last_install.unwrap().outcome, outcome::CANCELLED);
        assert!(h.launch.calls().is_empty());
        assert!(!state_file_path(&h.home).exists());
        assert!(take_lock(&h.home).await.is_ok());
    }

    #[tokio::test]
    async fn install_refusals_in_order() {
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let archive = h.good_archive();
        let good = || h.feed(&config, NEW, &archive, |_| {});

        // The lock held and a run open: `update_running` first.
        let held = lock::acquire(&lock_path(&h.home)).unwrap();
        h.runs.in_flight.store(true, Ordering::SeqCst);
        let installer = h.installer(config.clone(), good(), FakeCodesign::default());
        stops_with(&installer, asked(), "update_running").await;
        assert_eq!(installer.checker().http().requests(), 0);
        drop(held);

        // Only a run open: `run_open`, before any request.
        stops_with(&installer, asked(), "run_open").await;
        assert_eq!(installer.checker().http().requests(), 0);
        assert!(!h.runs.held());
        h.runs.in_flight.store(false, Ordering::SeqCst);

        // A manifest signed by a key that isn't trusted: the check's error.
        let stranger = TestKey::new();
        let http = h.feed_signed_by(&stranger, &config, NEW, &archive, |_| {});
        let installer = h.installer(config.clone(), http, FakeCodesign::default());
        stops_with(&installer, asked(), "bad_signature").await;
        assert_eq!(installer.checker().http().downloads(), 0);

        // A good manifest naming nothing newer.
        let http = h.feed(&config, OLD, &archive, |_| {});
        let installer = h.installer(config.clone(), http, FakeCodesign::default());
        stops_with(&installer, asked(), "nothing_to_install").await;
        assert_eq!(installer.checker().http().downloads(), 0);
        h.assert_unchanged(&before);
        assert_eq!(h.runs.holds(), 0, "no refusal reached the gate");
    }

    #[tokio::test]
    async fn gate_sees_store_only_runs() {
        let h = home().await;
        let runner = crate::service::runner::spawn(
            h.store.clone(),
            h.bus.clone(),
            crate::service::runner::RunnerConfig::from_vars(|_| None, false),
            crate::host::Hosts::built_in(),
        );
        // A run in the store only, as `/test-hooks/open-run` opens one.
        let session = SessionId::parse("bare-session").unwrap();
        h.store
            .run(move |s| s.open_bare_run(&session, now_ms()))
            .await
            .unwrap();
        assert!(!runner.in_flight().await, "the runner's map is empty");
        let runs: Arc<dyn RunHold> = Arc::new(runner.clone());
        assert!(run_open(runs.as_ref(), &h.store).await.unwrap());

        // The gate refuses on it.
        let quiet = Quiet {
            mode: UpdateMode::Auto,
            available: true,
            dev_build: false,
            installed_run: true,
            run_open: true,
            last_person_answer_ms: None,
            now_ms: now_ms(),
        };
        assert_eq!(gate(Caller::Asked, &quiet), Err(Wait::RunOpen));
        assert_eq!(gate(Caller::Auto, &quiet), Err(Wait::RunOpen));

        // And so does the early refusal, before any request.
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h
            .installer(config, http, FakeCodesign::default())
            .with_runs(runs);
        stops_with(&installer, asked(), "run_open").await;
        assert_eq!(installer.checker().http().requests(), 0);
        assert!(!runner.holding_new_runs());
        runner.shutdown().await;
    }

    #[tokio::test]
    async fn swap_refused_when_not_running_as_installed_binary() {
        // Outside test hooks the service must be the installed binary, or
        // nothing would start the new one; this test process isn't.
        let h = home().await;
        let before = h.installed();
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = h
            .installer(config, http, FakeCodesign::default())
            .with_needs_installed_run(true);
        let stopped = swap_ends(&installer, asked()).await.unwrap_err();
        assert_eq!(stopped.code(), "swap_failed");
        h.assert_unchanged(&before);
        assert_eq!(h.app_info(), "old app\n");
        assert!(h.launch.calls().is_empty());
        assert!(!state_file_path(&h.home).exists());
        assert!(!h.runs.held());
        let state = h.state().await;
        assert_eq!(state.installing, None);
        assert_eq!(state.last_install.unwrap().outcome, outcome::SWAP_FAILED);
        assert!(state.skipped.is_empty());
    }
}
