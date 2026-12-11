//! The installer, up to the swap (design D4 steps 1–4).
//!
//! An install takes `<home>/update.lock` without waiting, runs its own
//! check so the archive's URL, `sha256` and `size` come from a manifest
//! verified moments before, and refuses early when there is nothing to
//! install. Then it downloads the archive, verifies it (checksum, listing,
//! the unpacked tree, both code signatures, the reported version), runs the
//! new binary's `service check` on a copy of the database, and writes a
//! record backup. Nothing is replaced here; [`Prepared`] carries the
//! verified release on to the swap.
//!
//! An [`InstallGuard`] holds the lock for the whole run and records how it
//! ended. If it is dropped before that (its task was aborted), it clears
//! `installing` and records `cancelled`.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::future::Future;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ao_core::updates::{Installing, LastInstall};
use sha2::{Digest, Sha256};

use super::check::Checker;
use super::config::{
    BACKUPS_KEPT, CODESIGN_LIMIT, PREFLIGHT_LIMIT, TAR_LIMIT, UpdateConfig, VERSION_LIMIT,
};
use super::error::{UpdateError, outcome};
use super::http::Http;
use super::manifest::{self, Manifest};
use crate::paths;
use crate::service::lock::{self, ServiceLock};
use crate::service::store_thread::{StoreHandle, now_ms};
use crate::signing;
use crate::version::VERSION;

/// The `tar` the installer lists and unpacks archives with.
pub const TAR: &str = "/usr/bin/tar";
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

/// `<home>/bin/agent-office`, the installed binary.
pub fn installed_binary(home: &Path) -> PathBuf {
    home.join("bin").join("agent-office")
}

/// The one top folder a release archive holds.
fn top_name(version: &str) -> String {
    format!("agent-office-{version}")
}

/// Versions whose download or download checks failed (D4 steps 1–2), held
/// back from automatic installs in memory until the next timed check.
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
/// tree (`bad_archive`); the binary's and the notifier's code signatures
/// against the pinned requirements (`signature_mismatch`); and the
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
    tokio::task::spawn_blocking(move || check_tree(&tree, &tree_top))
        .await
        .map_err(|e| io(std::io::Error::other(e)))?
        .map_err(UpdateError::BadArchive)?;

    let release = into.join(&top);
    let binary = release.join("bin").join("agent-office");
    if !codesign.verify(&binary, signing::AGENT_OFFICE_REQ).await {
        return Err(UpdateError::SignatureMismatch(
            "the binary's code signature didn't match",
        ));
    }
    let notifier = release.join("notifier").join("AgentOfficeNotifier.app");
    if !codesign.verify(&notifier, signing::NOTIFIER_REQ).await {
        return Err(UpdateError::SignatureMismatch(
            "the notifier's code signature didn't match",
        ));
    }
    let sandbox = version_dir(home, version).join("check");
    fresh_dir(&sandbox).await?;
    let reported = binary_version(&binary, VERSION_LIMIT, Some(&sandbox)).await;
    if reported.as_deref() != Some(version.as_str()) {
        return Err(UpdateError::WrongVersion);
    }
    Ok(release)
}

/// Step 3: copies the database on the store thread into an emptied
/// `<home>/updates/<version>/check/` and runs `<binary> service check` on
/// that copy, in that folder with `AGENT_OFFICE_HOME` pointing there. A
/// failure, or a run past its time limit, is `preflight_failed`.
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
    match run(binary, &args, PREFLIGHT_LIMIT, Some(&check)).await {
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
pub struct InstallGuard {
    store: StoreHandle,
    lock: Option<ServiceLock>,
    from: String,
    to: Option<String>,
    /// Whether the end is recorded: always for an asked install, and for
    /// an automatic one once `installing` is set.
    record: bool,
    armed: bool,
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
    /// [`outcome`] constant): clears `installing` and records
    /// `last_install` in one write, when the end is recorded. The lock is
    /// freed once that write has committed.
    pub async fn finish(mut self, outcome: &str) -> Result<(), ao_core::Error> {
        self.armed = false;
        if !self.record {
            return Ok(());
        }
        let ended = self.last_install(outcome);
        self.store.run(move |s| s.finish_install(ended)).await?;
        Ok(())
    }

    /// For the restart: records nothing, leaves `installing` set for the
    /// next start to clear, and keeps the lock until the process exits.
    pub fn disarm(mut self) {
        self.armed = false;
        if let Some(lock) = self.lock.take() {
            std::mem::forget(lock);
        }
    }
}

impl Drop for InstallGuard {
    fn drop(&mut self) {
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
}

impl<H: Http, C: Codesign> Installer<H, C> {
    pub fn new(checker: Arc<Checker<H>>, codesign: C, home: PathBuf, in_service: bool) -> Self {
        Self {
            checker,
            codesign,
            home,
            in_service,
        }
    }

    pub fn checker(&self) -> &Arc<Checker<H>> {
        &self.checker
    }

    /// The version an install must be above: `<home>/bin/agent-office
    /// --version`, or `None` (anything is newer) when that binary is
    /// missing or doesn't report a version. A service under test hooks,
    /// which has no installed binary, compares with its own version.
    async fn installed_version(&self) -> Option<String> {
        if self.in_service && self.checker.config().test_hooks {
            return Some(VERSION.to_owned());
        }
        let binary = installed_binary(&self.home);
        if !tokio::fs::try_exists(&binary).await.unwrap_or(false) {
            return None;
        }
        let version = binary_version(&binary, VERSION_LIMIT, None).await;
        if version.is_none() {
            tracing::warn!("the installed binary didn't report its version");
        }
        version
    }

    /// Steps 1–4 for `request`, holding the update lock throughout:
    /// refuses early (`update_running`, then the install's own check, then
    /// `nothing_to_install`), sets `installing` in the service, then
    /// downloads, verifies, preflights and backs up. A stop past the lock
    /// is recorded in `last_install` (for an automatic install, only once
    /// `installing` is set). A failed download or step 2 check holds the
    /// version back until the next timed check; a failed preflight sets it
    /// aside.
    pub async fn prepare(&self, request: Request) -> Result<Prepared, UpdateError> {
        let lock = take_lock(&self.home).await?;
        let installed = self.installed_version().await;
        let mut guard = InstallGuard {
            store: self.checker.store().clone(),
            lock: Some(lock),
            from: installed.clone().unwrap_or_else(|| VERSION.to_owned()),
            to: request.to.clone(),
            record: request.caller == Caller::Asked,
            armed: true,
        };
        let manifest = match self
            .early_refusals(&request, installed.as_deref(), &mut guard)
            .await
        {
            Ok(manifest) => manifest,
            Err(e) => return Err(stop(guard, e).await),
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
            Err(e) => Err(stop(guard, e).await),
        }
    }

    /// The install's own check, then whether its manifest is something to
    /// install. Notes in `guard` the version the install is for.
    async fn early_refusals(
        &self,
        request: &Request,
        installed: Option<&str>,
        guard: &mut InstallGuard,
    ) -> Result<Manifest, UpdateError> {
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

    /// Steps 1–4; the verified release folder.
    async fn steps(&self, manifest: &Manifest) -> Result<PathBuf, UpdateError> {
        let version = &manifest.version;
        let store = self.checker.store();
        let held = |e: UpdateError| {
            if matches!(
                e,
                UpdateError::DownloadFailed(_)
                    | UpdateError::ChecksumMismatch
                    | UpdateError::BadArchive(_)
                    | UpdateError::SignatureMismatch(_)
                    | UpdateError::WrongVersion
            ) {
                self.checker.held_back().hold(version);
            }
            e
        };
        let archive = download(
            self.checker.http(),
            self.checker.config(),
            manifest,
            &self.home,
        )
        .await
        .map_err(held)?;
        let release = verify(&self.codesign, manifest, &archive, &self.home)
            .await
            .map_err(held)?;
        let binary = release.join("bin").join("agent-office");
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

/// How long a busy update lock is tried again before the install is
/// refused with `update_running`. A child this process is spawning holds a
/// copy of every open file for a moment, so a lock released just then still
/// reads as taken; a real install holds it far longer than this.
const LOCK_SETTLE: Duration = Duration::from_millis(200);

/// Takes `<home>/update.lock` without waiting on an install that holds it.
async fn take_lock(home: &Path) -> Result<ServiceLock, UpdateError> {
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
mod tests {
    use std::collections::HashMap;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use ao_core::updates::{UpdateChannel, UpdateMode};
    use ao_core::{Envelope, Event, EventBus};
    use tokio::sync::broadcast;

    use super::super::check::{Timed, manifest_url};
    use super::super::http::HttpError;
    use super::super::manifest::tests::{TestKey, bytes, manifest};
    use super::*;

    /// The version installed in each test home.
    const OLD: &str = "0.1.0";
    /// The version on offer.
    const NEW: &str = "0.2.0";

    /// A fake `Http` serving one feed: manifests by URL, archives by URL.
    /// A download past its cap writes the bytes up to the cap and leaves
    /// them, so the installer must remove the partial file itself.
    #[derive(Default)]
    struct FeedHttp {
        gets: HashMap<String, Vec<u8>>,
        archives: HashMap<String, Vec<u8>>,
        requests: Mutex<Vec<String>>,
        downloads: Mutex<Vec<String>>,
        /// Downloads never finish.
        stall: bool,
    }

    impl FeedHttp {
        fn requests(&self) -> usize {
            self.requests.lock().unwrap().len()
        }

        fn downloads(&self) -> usize {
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

    /// A fake `Codesign`: passes or refuses everything, and logs each
    /// requirement it was asked about. Clones share their state.
    #[derive(Clone, Default)]
    struct FakeCodesign {
        refuse: Arc<AtomicBool>,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl FakeCodesign {
        fn refusing() -> Self {
            let fake = Self::default();
            fake.refuse.store(true, Ordering::SeqCst);
            fake
        }
    }

    impl Codesign for FakeCodesign {
        async fn verify(&self, _path: &Path, requirement: &str) -> bool {
            self.asked.lock().unwrap().push(requirement.to_owned());
            !self.refuse.load(Ordering::SeqCst)
        }
    }

    /// How a test release differs from a good one.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Twist {
        None,
        Symlink,
        DotDot,
        SecondTop,
        Fifo,
    }

    /// A release archive for `version` in the release layout. Its binary
    /// is a script that appends every call to `log` (its arguments, its
    /// `AGENT_OFFICE_HOME` and its working folder, split by ` | `), reports
    /// `reports` for `--version`, and exits `check_exit` for `service check`.
    fn archive(log: &Path, version: &str, reports: &str, check_exit: i32, twist: Twist) -> Vec<u8> {
        let staging = tempfile::tempdir().unwrap();
        let top_name = top_name(version);
        let top = staging.path().join(&top_name);
        std::fs::create_dir_all(top.join("bin")).unwrap();
        let binary = top.join("bin/agent-office");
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
        let contents = top.join("notifier/AgentOfficeNotifier.app/Contents");
        std::fs::create_dir_all(&contents).unwrap();
        std::fs::write(contents.join("Info.plist"), "fake notifier\n").unwrap();

        let mut args: Vec<String> = Vec::new();
        let mut names = vec![top_name.clone()];
        match twist {
            Twist::None => {}
            Twist::Symlink => {
                std::os::unix::fs::symlink("agent-office", top.join("bin/link")).unwrap();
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
                    .arg(top.join("bin/pipe"))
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

    /// A test home with an installed binary reporting [`OLD`], and its
    /// store.
    struct Home {
        _dir: tempfile::TempDir,
        home: PathBuf,
        store: StoreHandle,
        bus: EventBus,
        key: TestKey,
        /// Where each test release's binary logs its calls.
        log: PathBuf,
    }

    async fn home() -> Home {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        std::fs::create_dir_all(home.join("bin")).unwrap();
        let binary = installed_binary(&home);
        std::fs::write(&binary, format!("#!/bin/sh\necho \"agent-office {OLD}\"\n")).unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (store, bus) = crate::service::store_thread::start(
            paths::db_path(&home),
            false,
            Duration::from_millis(10),
            crate::host::default_host(),
        )
        .await
        .unwrap();
        Home {
            log: dir.path().join("binary.log"),
            _dir: dir,
            home,
            store,
            bus,
            key: TestKey::new(),
        }
    }

    impl Home {
        fn archive(&self, version: &str, reports: &str, check_exit: i32, twist: Twist) -> Vec<u8> {
            archive(&self.log, version, reports, check_exit, twist)
        }

        fn good_archive(&self) -> Vec<u8> {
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

        fn installed(&self) -> Vec<u8> {
            std::fs::read(installed_binary(&self.home)).unwrap()
        }

        /// The installed binary, the same bytes as before.
        fn assert_unchanged(&self, before: &[u8]) {
            assert_eq!(self.installed(), before, "the installed binary changed");
        }

        /// A feed for `config` whose prerelease manifest names `version`
        /// with `archive`'s checksum and size, as `edit` leaves them.
        fn feed(
            &self,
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
                .insert(at(&format!("{url}.minisig")), self.key.sign(&signed));
            http.gets.insert(at(&url), signed);
            http.archives.insert(at(&m.url), archive.to_vec());
            http
        }

        fn installer<C: Codesign>(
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
        }

        async fn state(&self) -> ao_core::updates::UpdateState {
            self.store.run(|s| s.update_state()).await.unwrap()
        }

        async fn set_mode(&self, mode: UpdateMode) {
            self.store
                .run(move |s| s.set_update_setting(Some(mode), None, 1, true))
                .await
                .unwrap();
        }
    }

    /// The real feed, as a release build without test hooks has it.
    fn release_config() -> UpdateConfig {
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
    fn update_events(rx: &mut broadcast::Receiver<Envelope>) -> usize {
        let mut n = 0;
        while let Ok(envelope) = rx.try_recv() {
            if matches!(envelope.event, Event::UpdateChanged) {
                n += 1;
            }
        }
        n
    }

    /// Lets the store thread run what a dropped guard queued.
    async fn settle(store: &StoreHandle) {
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
        // Both pinned requirements were checked, binary first.
        assert_eq!(
            *codesign.asked.lock().unwrap(),
            vec![
                signing::AGENT_OFFICE_REQ.to_owned(),
                signing::NOTIFIER_REQ.to_owned()
            ]
        );
        // The new binary ran twice, both times in the check folder with
        // its home there; the preflight ran on the copy, not the live
        // database.
        let check = version_dir(&h.home, NEW).join("check");
        let inside = format!(
            "{} | {}",
            check.display(),
            check.canonicalize().unwrap().display()
        );
        assert_eq!(
            h.calls(),
            [
                format!("--version | {inside}"),
                format!("service check --home {} | {inside}", check.display()),
            ]
        );
        assert!(paths::db_path(&check).exists());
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
        let bin = dir.path().join(&top).join("bin");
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
            *codesign.asked.lock().unwrap(),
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
        for copy in [
            paths::db_path(&dir.join("check")),
            backup_path(&h.home, NEW),
        ] {
            let conn = rusqlite::Connection::open(&copy).unwrap();
            let schema: u32 = conn
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap();
            assert!(schema > 0, "{} isn't a fresh copy", copy.display());
        }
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
        let http = h.feed(&config, OLD, &h.good_archive(), |_| {});
        let installer = h.installer(config, http, FakeCodesign::default());
        stops_with(&installer, asked(), "nothing_to_install").await;
        assert_eq!(update_events(&mut events), 2);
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
            installed_binary(&h.home),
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
        let last = h.state().await.last_install.unwrap();
        assert_eq!(
            (last.from.as_str(), last.outcome.as_str()),
            ("0.3.0", "nothing_to_install")
        );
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
    fn listed_paths_stay_in_release_folder() {
        for (name, refused) in [
            ("agent-office-0.2.0/", None),
            ("agent-office-0.2.0/bin/agent-office", None),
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
}
