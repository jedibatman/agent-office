//! The start guard (add-menu-bar-app D15): puts the previous app back when
//! an update's new build can't start.
//!
//! The installing build keeps the app it replaces at
//! `<home>/updates/previous/Agent Office.app` and writes `update-state.json`
//! with `from_schema` (its own `user_version`) and `starts: 0`. A start of
//! the new build then:
//!
//! - **arms** ([`arm`]) after the lock is taken and the port is bound,
//!   before the store opens, when the state file names this build as `to`
//!   with `from_schema`, the kept app exists, and the file takes `starts`
//!   one higher. Errors before that (the config, the socket, the lock, the
//!   port) never count or revert;
//! - on its 3rd unserved start, tries the revert before opening the store
//!   ([`after_unserved_starts`]), and opens it as usual when the revert is
//!   refused;
//! - on an error or a panic while armed, before serving, decides
//!   ([`after_failure`]): the schema unchanged puts the previous app back
//!   (exit 75); a moved schema records `start_failed` and posts one notice
//!   (exit 1); a schema that can't be read decides again next start (exit
//!   1, nothing recorded);
//! - takes its count back when a signal stops it before serving
//!   ([`Armed::take_back`]);
//! - once serving, removes the kept app ([`served`]).
//!
//! The database is only ever read here, read-only. Logs hold codes only.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ao_core::Error;

use super::config::UpdateConfig;
use super::install::{launchctl_for, same_volume};
use super::notice;
use super::start::{self, Reverted, StartFailed, StateFile};
use crate::launchd::{self, APP_NAME, Launchctl, Targets};
use crate::paths;
use crate::service::notify;
use crate::version::VERSION;

/// The unserved start that puts the previous app back.
pub const STARTS_LIMIT: u32 = 3;

/// `reverted.reason` when the counter put the previous app back.
pub const UNSERVED_STARTS: &str = "unserved_starts";
/// `start_failed.reason` when the previous app couldn't be put back.
pub const REVERT_FAILED: &str = "revert_failed";
/// The reason a panic gives.
pub const PANIC: &str = "panic";

/// `<home>/updates/previous`, the folder the kept app lives in. Not a
/// version, so the update folders' pruning leaves it.
pub fn previous_dir(home: &Path) -> PathBuf {
    home.join("updates").join("previous")
}

/// `<home>/updates/previous/Agent Office.app`, the app an install replaced.
pub fn previous_app(home: &Path) -> PathBuf {
    previous_dir(home).join(APP_NAME)
}

/// Copies the app at `from` to [`previous_app`], for when a rename can't
/// (another volume): first to `previous/.Agent Office.app.tmp` (any copy
/// there a killed run left is removed first), then renamed into place on
/// the same volume, so a copy cut short never shows at the kept path, where
/// it would arm the guard. `previous/` must exist and hold no kept app. A
/// failure removes the temp copy.
pub fn copy_to_previous(from: &Path, home: &Path) -> io::Result<()> {
    let temp = previous_dir(home).join(format!(".{APP_NAME}.tmp"));
    launchd::remove_any(&temp)?;
    let copied =
        launchd::copy_tree(from, &temp).and_then(|()| std::fs::rename(&temp, previous_app(home)));
    if copied.is_err() {
        let _ = launchd::remove_any(&temp);
    }
    copied
}

/// Where a test build fails its start on purpose
/// (`AGENT_OFFICE_TEST_FAIL_START`, test hooks only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailPoint {
    /// After arming, before the store opens: an error.
    BeforeOpen,
    /// Once the store has opened and migrated: an error.
    AfterMigrate,
    /// After arming, before the store opens: a panic.
    Panic,
}

impl FailPoint {
    fn name(self) -> &'static str {
        match self {
            Self::BeforeOpen => "before_open",
            Self::AfterMigrate => "after_migrate",
            Self::Panic => "panic",
        }
    }
}

/// The fail point this start was given, read only with test hooks on.
pub fn fail_point() -> Option<FailPoint> {
    fail_point_from(|k| std::env::var(k).ok(), crate::service::hooks_requested())
}

/// [`fail_point`] from the variables `get` gives; nothing with test hooks
/// off.
pub fn fail_point_from(
    get: impl Fn(&str) -> Option<String>,
    test_hooks: bool,
) -> Option<FailPoint> {
    if !test_hooks {
        return None;
    }
    match get("AGENT_OFFICE_TEST_FAIL_START")?.as_str() {
        "before_open" => Some(FailPoint::BeforeOpen),
        "after_migrate" => Some(FailPoint::AfterMigrate),
        "panic" => Some(FailPoint::Panic),
        _ => None,
    }
}

/// Fails the start here when `given` is `at`: an error, or for
/// [`FailPoint::Panic`] a panic.
pub fn trip(given: Option<FailPoint>, at: FailPoint) -> Result<(), Error> {
    if given != Some(at) {
        return Ok(());
    }
    tracing::warn!(point = at.name(), "failing the start on purpose");
    if at == FailPoint::Panic {
        panic!("a start failed on purpose (test hook)");
    }
    Err(Error::Io(io::Error::other(
        "a start failed on purpose (test hook)",
    )))
}

/// The database's `user_version` now, read-only; `None` when it can't be
/// read.
pub fn schema_now(home: &Path) -> Option<u32> {
    ao_core::db::read_user_version(&paths::db_path(home)).ok()
}

/// A start armed in this process: its targets and the state file as it
/// wrote it.
#[derive(Debug, Clone)]
pub struct Armed {
    targets: Targets,
    state: StateFile,
}

impl Armed {
    /// This start's count, itself included.
    pub fn starts(&self) -> u32 {
        self.state.starts
    }

    fn home(&self) -> &Path {
        &self.targets.home
    }

    /// Writes the state file as this start now has it.
    fn write(&self) -> io::Result<()> {
        start::write_state_file(self.home(), &self.state)
    }

    /// A signal stopped this start before serving: its start doesn't count.
    pub fn take_back(mut self) {
        self.state.starts = self.state.starts.saturating_sub(1);
        if let Err(e) = self.write() {
            tracing::warn!(kind = ?e.kind(), "taking the start count back failed");
        }
    }
}

/// Keeping the previous app failed part-way, so what is left at the kept
/// path can't be trusted: drops `from_schema` from the state file, so the
/// guard never arms on it.
pub fn never_arm(home: &Path) {
    let Some(mut state) = start::read_state_file(home) else {
        return;
    };
    if state.from_schema.take().is_none() {
        return;
    }
    if let Err(e) = start::write_state_file(home, &state) {
        tracing::warn!(kind = ?e.kind(), code = "guard_never_arm_failed", "the state file couldn't be rewritten without from_schema");
    }
}

/// Arms the guard for a service on `home` (the applications folder from
/// [`Targets::for_home`], under `HOME`); see [`arm`].
pub fn arm_home(home: &Path) -> Option<Armed> {
    arm(&Targets::for_home(home.to_owned()).ok()?)
}

/// Arms the guard for the service of `targets` when `update-state.json`
/// names this build as `to` with `from_schema`, the kept app exists, and
/// the file can be written with `starts` one higher. Anything else starts
/// unarmed (fail-forward), a failed write with a log line.
pub fn arm(targets: &Targets) -> Option<Armed> {
    let home = &targets.home;
    let mut state = start::read_state_file(home)?;
    if state.to != VERSION || state.from_schema.is_none() || !previous_app(home).is_dir() {
        return None;
    }
    state.starts = state.starts.saturating_add(1);
    let armed = Armed {
        targets: targets.clone(),
        state,
    };
    if let Err(e) = armed.write() {
        tracing::warn!(kind = ?e.kind(), code = "guard_unarmed", "the start count couldn't be written; starting unarmed");
        return None;
    }
    tracing::info!(starts = armed.starts(), "start guard armed");
    Some(armed)
}

/// Where `service::run` keeps the armed guard while it starts: set when
/// arming succeeds, taken when the start reaches serving, by a signal stop,
/// or by the failure path.
#[derive(Debug, Default)]
pub struct Slot(Mutex<Option<Armed>>);

impl Slot {
    pub fn set(&self, armed: Armed) {
        *self.lock() = Some(armed);
    }

    pub fn take(&self) -> Option<Armed> {
        self.lock().take()
    }

    /// Runs `f` on the armed guard, if any, leaving it armed.
    pub fn with<R>(&self, f: impl FnOnce(&mut Armed) -> R) -> Option<R> {
        self.lock().as_mut().map(f)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Armed>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// How a guarded start that didn't serve ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The previous app is back: exit 75 so launchd starts it.
    Reverted,
    /// Exit 1 (launchd starts this build again).
    Failed,
}

/// Before the store opens: on the [`STARTS_LIMIT`]th unserved start, tries
/// to put the previous app back. `None` means open the store as usual: not
/// due yet, or the revert is refused (the schema moved or can't be read,
/// or `start_failed` is set). A moved schema with no `start_failed` yet is
/// first recorded (`unserved_starts`) with its one notice, so a build that
/// dies without an error after moving the schema still says so once.
pub fn after_unserved_starts(armed: &mut Armed) -> Option<Ended> {
    if armed.starts() < STARTS_LIMIT || armed.state.start_failed.is_some() {
        return None;
    }
    let Some(schema) = schema_now(armed.home()) else {
        tracing::warn!(
            starts = armed.starts(),
            code = "schema_unreadable",
            "unserved starts, but the schema can't be read: opening the store"
        );
        return None;
    };
    if Some(schema) != armed.state.from_schema {
        tracing::error!(
            starts = armed.starts(),
            code = "schema_moved",
            schema,
            "unserved starts, but the schema moved: opening the store"
        );
        let failed = StartFailed {
            reason: UNSERVED_STARTS.to_owned(),
            schema: Some(schema),
            notified: false,
        };
        report(armed, failed);
        return None;
    }
    tracing::warn!(
        starts = armed.starts(),
        "unserved starts: putting the previous app back"
    );
    Some(revert(armed.clone(), UNSERVED_STARTS, Some(schema)))
}

/// A start armed in this process failed before serving with `reason` (an
/// error code, or [`PANIC`]). With `start_failed` already set nothing is
/// put back (its notice is posted if it wasn't yet). Else, reading
/// `user_version` read-only: can't tell, so record nothing and decide next
/// start; moved, so record `start_failed` and post one notice; unchanged,
/// so put the previous app back.
pub fn after_failure(mut armed: Armed, reason: &str) -> Ended {
    if let Some(failed) = armed.state.start_failed.clone() {
        if !failed.notified {
            report(&mut armed, failed);
        }
        return Ended::Failed;
    }
    let Some(schema) = schema_now(armed.home()) else {
        tracing::warn!(
            code = reason,
            "the schema can't be read; deciding next start"
        );
        return Ended::Failed;
    };
    if Some(schema) != armed.state.from_schema {
        tracing::error!(
            code = reason,
            schema,
            "the update couldn't start and the schema moved"
        );
        let failed = StartFailed {
            reason: reason.to_owned(),
            schema: Some(schema),
            notified: false,
        };
        report(&mut armed, failed);
        return Ended::Failed;
    }
    tracing::warn!(
        code = reason,
        "the update couldn't start: putting the previous app back"
    );
    revert(armed, reason, Some(schema))
}

/// Writes `reverted`, puts the previous app back and removes the failed
/// one. If putting it back fails, clears `reverted`, records `start_failed`
/// (`revert_failed`) and posts the one notice. With no `launchctl` to
/// register it (test hooks without a stand-in), fails closed: nothing is
/// recorded and the app is left alone.
fn revert(mut armed: Armed, reason: &str, schema: Option<u32>) -> Ended {
    let Some(mut launchctl) = launchctl_for(&UpdateConfig::from_env())() else {
        tracing::error!(
            code = "no_launchctl",
            "no launchctl stand-in under test hooks: leaving the app alone"
        );
        return Ended::Failed;
    };
    armed.state.reverted = Some(Reverted {
        reason: reason.to_owned(),
    });
    if let Err(e) = armed.write() {
        // The app matters more than the notice.
        tracing::warn!(kind = ?e.kind(), "writing reverted failed; putting the app back anyway");
    }
    match put_back(&armed.targets, launchctl.as_mut()) {
        Ok(()) => {
            tracing::info!("the previous app is back");
            Ended::Reverted
        }
        Err(e) => {
            tracing::error!(kind = ?e.kind(), code = REVERT_FAILED, "the previous app couldn't be put back");
            armed.state.reverted = None;
            let failed = StartFailed {
                reason: REVERT_FAILED.to_owned(),
                schema,
                notified: false,
            };
            report(&mut armed, failed);
            Ended::Failed
        }
    }
}

/// Records `failed` in the state file, posts "Update couldn't start", and
/// marks it posted.
fn report(armed: &mut Armed, failed: StartFailed) {
    let notifier = notify::notifier_from_env(armed.home());
    report_with(armed, failed, notifier.as_ref());
}

/// [`report`] through `notifier`. The notice is posted only once
/// `start_failed` is recorded, so a state file that can't be written can't
/// post one on every restart.
fn report_with(armed: &mut Armed, failed: StartFailed, notifier: &dyn notify::Notifier) {
    armed.state.start_failed = Some(failed);
    if let Err(e) = armed.write() {
        tracing::error!(kind = ?e.kind(), code = "start_failed_unwritten", "recording start_failed failed; no notice");
        return;
    }
    let to = armed.state.to.clone();
    tracing::info!(notice = "couldnt_start", version = %to, "posting an update notice");
    if let Err(e) = notifier.post_update(
        notice::COULDNT_START_TITLE,
        &notice::couldnt_start_body(&to),
    ) {
        tracing::warn!(kind = ?e.kind(), "notifier helper could not run");
    }
    if let Some(failed) = armed.state.start_failed.as_mut() {
        failed.notified = true;
    }
    if let Err(e) = armed.write() {
        tracing::warn!(kind = ?e.kind(), "marking the notice posted failed");
    }
}

/// Puts the kept app back in the applications folder of `targets`: one
/// swap, or a rename when nothing is installed; when the home is on
/// another volume, a copy to a temp name in the applications folder
/// first, swapped in. Then registers it through `launchctl` (a failure
/// warns), and removes the failed app and the kept folder (failures warn).
/// An error means nothing was put back.
pub fn put_back(targets: &Targets, launchctl: &mut dyn Launchctl) -> io::Result<()> {
    let kept = previous_app(&targets.home);
    let cross = !same_volume(&kept, &targets.applications);
    put_back_with(targets, cross, Some(launchctl))
}

/// [`put_back`], taking the home for another volume (`cross`) or not.
/// `launchctl` is `None` only in unit tests, which register nothing.
pub(crate) fn put_back_with(
    targets: &Targets,
    cross: bool,
    launchctl: Option<&mut dyn Launchctl>,
) -> io::Result<()> {
    let kept = previous_app(&targets.home);
    if !kept.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no kept app to put back",
        ));
    }
    std::fs::create_dir_all(&targets.applications)?;
    let installed = targets.app();
    let failed = if cross {
        let temp = targets
            .applications
            .join(format!(".{APP_NAME}.{}.tmp", std::process::id()));
        launchd::remove_any(&temp)?;
        let placed = launchd::copy_tree(&kept, &temp)
            .and_then(|()| launchd::swap_into_place(&temp, &installed));
        if let Err(e) = placed {
            let _ = launchd::remove_any(&temp);
            return Err(e);
        }
        temp
    } else {
        launchd::swap_into_place(&kept, &installed)?;
        kept
    };
    match launchctl {
        Some(launchctl) => {
            if let Err(e) = launchctl.register_app(&installed) {
                tracing::warn!(exit = ?e.exit, "registering the previous app failed");
            }
        }
        None => tracing::warn!("unit test: the app isn't registered"),
    }
    if let Err(e) = launchd::remove_any(&failed) {
        tracing::warn!(kind = ?e.kind(), "the failed app couldn't be removed");
    }
    remove_previous(&targets.home);
    Ok(())
}

/// Removes `<home>/updates/previous/`, warning on failure.
fn remove_previous(home: &Path) {
    if let Err(e) = launchd::remove_any(&previous_dir(home)) {
        tracing::warn!(kind = ?e.kind(), "the kept app couldn't be removed");
    }
}

/// The start reached serving: from now on a failure is fail-forward, and
/// the kept app goes.
pub fn served(home: &Path) {
    remove_previous(home);
}

/// For `service install`: whether the kept app stays, which it does only
/// when `update-state.json` names this build as `to` with `from_schema`
/// (the CLI's own path running this release's install).
pub fn keeps_previous_for_install(home: &Path) -> bool {
    start::read_state_file(home).is_some_and(|s| s.to == VERSION && s.from_schema.is_some())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn app(path: &Path, info: &str) {
        fs::create_dir_all(path.join("Contents/MacOS")).unwrap();
        fs::write(path.join("Contents/Info.plist"), info).unwrap();
    }

    fn info(path: &Path) -> String {
        fs::read_to_string(path.join("Contents/Info.plist")).unwrap_or_default()
    }

    /// A copy cut short never shows at the kept path, where it would arm
    /// the guard; a temp copy a killed run left is replaced.
    #[test]
    fn copy_to_previous_goes_through_a_temp_name() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let source = dir.path().join("apps").join(APP_NAME);
        app(&source, "old app");
        fs::write(source.join("Contents/MacOS/agent-office"), "binary").unwrap();
        let temp = previous_dir(&home).join(format!(".{APP_NAME}.tmp"));
        app(&temp, "partial");

        copy_to_previous(&source, &home).unwrap();
        assert_eq!(info(&previous_app(&home)), "old app");
        assert_eq!(
            fs::read(previous_app(&home).join("Contents/MacOS/agent-office")).unwrap(),
            b"binary"
        );
        assert!(!temp.exists());

        // A copy that fails part-way leaves nothing at the kept path.
        fs::remove_dir_all(previous_app(&home)).unwrap();
        let unreadable = source.join("Contents/MacOS/agent-office");
        fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
        let copied = copy_to_previous(&source, &home);
        fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(copied.is_err());
        assert!(fs::symlink_metadata(previous_app(&home)).is_err());
        assert!(!temp.exists());
    }

    #[test]
    fn never_arm_drops_from_schema_so_the_guard_stays_off() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let state = StateFile {
            from: "0.0.1".into(),
            to: VERSION.into(),
            from_schema: Some(9),
            ..StateFile::default()
        };
        start::write_state_file(home, &state).unwrap();
        app(&previous_app(home), "left over");
        never_arm(home);
        let after = start::read_state_file(home).unwrap();
        assert_eq!(after.from_schema, None);
        assert_eq!(after.to, VERSION);
        let targets = Targets::for_home(home.to_owned()).unwrap();
        assert!(
            arm(&targets).is_none(),
            "a partial kept copy must never arm"
        );
        never_arm(dir.path().join("missing").as_path());
    }

    #[test]
    fn fail_points_need_test_hooks() {
        let get = |v: &'static str| {
            move |k: &str| (k == "AGENT_OFFICE_TEST_FAIL_START").then(|| v.to_owned())
        };
        assert_eq!(fail_point_from(get("before_open"), false), None);
        assert_eq!(
            fail_point_from(get("before_open"), true),
            Some(FailPoint::BeforeOpen)
        );
        assert_eq!(
            fail_point_from(get("after_migrate"), true),
            Some(FailPoint::AfterMigrate)
        );
        assert_eq!(fail_point_from(get("panic"), true), Some(FailPoint::Panic));
        assert_eq!(fail_point_from(get("other"), true), None);
        assert!(trip(None, FailPoint::BeforeOpen).is_ok());
        assert!(trip(Some(FailPoint::AfterMigrate), FailPoint::BeforeOpen).is_ok());
        assert!(trip(Some(FailPoint::BeforeOpen), FailPoint::BeforeOpen).is_err());
    }

    /// Keeps the update notices posted.
    #[derive(Default)]
    struct Recorder(std::sync::Mutex<Vec<String>>);

    impl notify::Notifier for Recorder {
        fn post(&self, _page: &ao_core::model::PageId, _title: &str) -> io::Result<()> {
            Ok(())
        }

        fn post_update(&self, title: &str, _body: &str) -> io::Result<()> {
            self.0.lock().unwrap().push(title.to_owned());
            Ok(())
        }
    }

    fn armed_on(home: &Path) -> Armed {
        Armed {
            targets: Targets::for_user(&home.join("user"), home.to_owned()),
            state: StateFile {
                to: VERSION.to_owned(),
                from_schema: Some(1),
                starts: 1,
                ..StateFile::default()
            },
        }
    }

    fn failed() -> StartFailed {
        StartFailed {
            reason: "x".to_owned(),
            schema: Some(2),
            notified: false,
        }
    }

    #[test]
    fn report_posts_only_once_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        fs::create_dir_all(&home).unwrap();

        // The state file can't be written: no notice, so a restart loop
        // can't post one each time.
        let recorder = Recorder::default();
        let mut armed = armed_on(&home);
        fs::set_permissions(&home, std::os::unix::fs::PermissionsExt::from_mode(0o500)).unwrap();
        report_with(&mut armed, failed(), &recorder);
        fs::set_permissions(&home, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        assert!(recorder.0.lock().unwrap().is_empty());
        assert!(start::read_state_file(&home).is_none());

        // Written: one notice, marked posted.
        let mut armed = armed_on(&home);
        report_with(&mut armed, failed(), &recorder);
        assert_eq!(*recorder.0.lock().unwrap(), [notice::COULDNT_START_TITLE]);
        let file = start::read_state_file(&home).unwrap();
        assert!(file.start_failed.unwrap().notified);
        assert!(armed.state.start_failed.unwrap().notified);
    }

    #[test]
    fn put_back_swaps_renames_or_copies_across_volumes() {
        for (cross, installed) in [(false, true), (false, false), (true, true), (true, false)] {
            let dir = tempfile::tempdir().unwrap();
            let targets = Targets::for_user(&dir.path().join("user"), dir.path().join("home"));
            app(&previous_app(&targets.home), "previous app\n");
            if installed {
                app(&targets.app(), "failed app\n");
            }
            put_back_with(&targets, cross, None).unwrap();
            let why = format!("cross {cross}, installed {installed}");
            assert_eq!(info(&targets.app()), "previous app\n", "{why}");
            assert!(!previous_dir(&targets.home).exists(), "{why}");
            let apps: Vec<String> = fs::read_dir(&targets.applications)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            assert_eq!(apps, [APP_NAME], "{why}");
        }

        // Nothing kept: nothing changes.
        let dir = tempfile::tempdir().unwrap();
        let targets = Targets::for_user(&dir.path().join("user"), dir.path().join("home"));
        app(&targets.app(), "failed app\n");
        assert!(put_back_with(&targets, false, None).is_err());
        assert_eq!(info(&targets.app()), "failed app\n");
    }
}
