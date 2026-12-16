//! Update notices (add-self-update D8): what to post, and when.
//!
//! - "Update available", in `notify` mode, or in `auto` mode on a dev build
//!   (which never installs on its own): once per version, after a timed
//!   check finds one that is available and not yet noticed. [`Noticed`]
//!   notes it in `notified_version` and posts, so a later check of the same
//!   version posts nothing. A check someone asked for answers them directly
//!   and posts nothing.
//! - "Agent Office updated", at the start an automatic install made
//!   ([`after_restart`]).
//! - "Update held back", when an automatic install fails its preflight
//!   ([`held_back`]).
//! - "Update didn't take", when an automatic install's swap failed
//!   (`swap_failed`) or the start after it still runs the old version
//!   (`not_applied`), either of which also sets the version aside
//!   ([`didnt_take`], [`after_restart`]); and, with its own body, at the
//!   start of the old build after the start guard put it back
//!   ([`reverted_body`]), automatic or asked for.
//! - "Update couldn't start", from the start guard, when the new build
//!   couldn't start and couldn't be put back ([`couldnt_start_body`]).
//!
//! Otherwise an install someone asked for posts nothing: they see its
//! result. A start whose state file records `start_failed` posts no update
//! notice.
//!
//! A click on any of them opens the menu, since they carry no page. Logs
//! name the notice and the version, never its text.

use std::sync::Arc;

use ao_core::updates::{UpdateMode, UpdateState};

use super::check::{Checker, Timed};
use super::http::Http;
use super::manifest;
use super::start::Restarted;
use crate::service::notify::Notifier;
use crate::version::VERSION;

pub const AVAILABLE_TITLE: &str = "Update available";
pub const UPDATED_TITLE: &str = "Agent Office updated";
pub const HELD_BACK_TITLE: &str = "Update held back";
pub const DIDNT_TAKE_TITLE: &str = "Update didn't take";
pub const COULDNT_START_TITLE: &str = "Update couldn't start";

/// The body of "Update available" for `version`.
pub fn available_body(version: &str) -> String {
    format!("Agent Office {version} is out. Run agent-office update to install it.")
}

/// The body of "Update held back" for `version`.
pub fn held_back_body(version: &str) -> String {
    format!("{version} failed its check")
}

/// The body of "Update didn't take" for `to`, with the service still on
/// `running`.
pub fn didnt_take_body(to: &str, running: &str) -> String {
    format!(
        "{to} couldn't be installed; still on {running}. Run agent-office update --to {to} to try again."
    )
}

/// The body of "Update didn't take" after the start guard put `from` back
/// in place of `to`.
pub fn reverted_body(to: &str, from: &str) -> String {
    format!(
        "Update to {to} didn't start, so {from} is back. It won't be installed again automatically; run agent-office update --to {to} to try it again."
    )
}

/// The body of "Update couldn't start" for `to`.
pub fn couldnt_start_body(to: &str) -> String {
    format!(
        "Update to {to} couldn't start and can't be undone automatically. Run agent-office service install from a working release."
    )
}

/// The version an "Update available" notice is due for: in `notify` mode,
/// or `auto` on a dev build, the latest release when it is available
/// (newer than `running` and not set aside) and not yet noticed.
pub fn available_due(
    mode: UpdateMode,
    dev_build: bool,
    state: &UpdateState,
    running: &str,
) -> Option<String> {
    let wanted = match mode {
        UpdateMode::Notify => true,
        UpdateMode::Auto => dev_build,
        UpdateMode::Off => false,
    };
    let latest = state.latest.as_ref().filter(|_| wanted)?;
    let due = manifest::available(&latest.version, running, &state.skipped)
        && state.notified_version.as_deref() != Some(latest.version.as_str());
    due.then(|| latest.version.clone())
}

/// What the check timer drives in the service: each timed check, then
/// "Update available" when one is due.
pub struct Noticed<H: Http> {
    checker: Arc<Checker<H>>,
    notifier: Arc<dyn Notifier>,
    dev_build: bool,
}

impl<H: Http> Noticed<H> {
    pub fn new(checker: Arc<Checker<H>>, notifier: Arc<dyn Notifier>, dev_build: bool) -> Self {
        Self {
            checker,
            notifier,
            dev_build,
        }
    }

    /// In one store call: when a notice is due, notes its version in
    /// `notified_version` and answers it.
    async fn claim(&self) -> Option<String> {
        let prerelease_build = self.checker.prerelease_build();
        let dev_build = self.dev_build;
        let claimed = self
            .checker
            .store()
            .run(move |s| {
                let setting = s.update_setting(prerelease_build)?;
                let state = s.update_state()?;
                let Some(version) = available_due(setting.mode, dev_build, &state, VERSION) else {
                    return Ok(None);
                };
                s.set_notified_version(&version)?;
                Ok(Some(version))
            })
            .await;
        claimed.unwrap_or_else(|e| {
            tracing::error!(code = e.code(), "noting the update notice failed");
            None
        })
    }
}

impl<H: Http> Timed for Noticed<H> {
    async fn mode(&self) -> Option<UpdateMode> {
        self.checker.mode().await
    }

    async fn check(&self) {
        self.checker.check().await;
        if let Some(version) = self.claim().await {
            let body = available_body(&version);
            post(&self.notifier, "available", &version, AVAILABLE_TITLE, body).await;
        }
    }
}

/// At start, from the state file `restarted` names: nothing when it
/// records `start_failed`; "Update didn't take" with [`reverted_body`] when
/// the start guard put this build back, automatic or asked for; else, after
/// an automatic install, "Agent Office updated" when this is the version it
/// installed, else "Update didn't take". Nothing after a manual install or
/// none.
pub async fn after_restart(notifier: Arc<dyn Notifier>, restarted: Option<Restarted>) {
    let Some(restarted) = restarted.filter(|r| r.file.start_failed.is_none()) else {
        return;
    };
    if !restarted.installed && restarted.file.reverted.is_some() {
        let (to, from) = (&restarted.file.to, &restarted.file.from);
        let body = reverted_body(to, from);
        post(&notifier, "reverted", to, DIDNT_TAKE_TITLE, body).await;
        return;
    }
    if !restarted.file.auto {
        return;
    }
    let to = restarted.file.to;
    if restarted.installed {
        post(&notifier, "updated", &to, UPDATED_TITLE, to.clone()).await;
    } else {
        didnt_take(&notifier, &to).await;
    }
}

/// Posts "Update didn't take" for `to`, which an automatic install
/// couldn't put in place; the service runs on this build.
pub async fn didnt_take(notifier: &Arc<dyn Notifier>, to: &str) {
    let body = didnt_take_body(to, VERSION);
    post(notifier, "didnt_take", to, DIDNT_TAKE_TITLE, body).await;
}

/// Posts "Update held back" for `version`, whose preflight failed in an
/// automatic install.
pub async fn held_back(notifier: &Arc<dyn Notifier>, version: &str) {
    let body = held_back_body(version);
    post(notifier, "held_back", version, HELD_BACK_TITLE, body).await;
}

/// Posts one update notice off the async workers and waits for it.
async fn post(
    notifier: &Arc<dyn Notifier>,
    notice: &'static str,
    version: &str,
    title: &'static str,
    body: String,
) {
    tracing::info!(notice, version = %version, "posting an update notice");
    let notifier = Arc::clone(notifier);
    match tokio::task::spawn_blocking(move || notifier.post_update(title, &body)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!(notice, kind = ?e.kind(), "notifier helper could not run"),
        Err(_) => tracing::error!(code = "panic", "an update notice panicked"),
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::{Arc, Mutex};

    use ao_core::model::PageId;
    use ao_core::updates::{UpdateMode, UpdateState};

    use std::os::unix::fs::PermissionsExt;

    use super::super::Updates;
    use super::super::auto::AutoInstall;
    use super::super::auto::{Wait, gate};
    use super::super::install::tests::{FakeCodesign, NEW, Twist, home, release_config};
    use super::super::install::{Caller, Request, Restart};
    use super::super::start::{Restarted, StateFile};
    use super::{after_restart, didnt_take_body};
    use crate::service::notify::Notifier;
    use crate::version::VERSION;

    /// A notifier that keeps each update notice's title and body.
    #[derive(Default)]
    struct Recorder(Mutex<Vec<(String, String)>>);

    impl Recorder {
        fn posts(&self) -> Vec<(String, String)> {
            self.0.lock().unwrap().clone()
        }
    }

    impl Notifier for Recorder {
        fn post(&self, _page: &PageId, _title: &str) -> io::Result<()> {
            Ok(())
        }

        fn post_update(&self, title: &str, body: &str) -> io::Result<()> {
            self.0
                .lock()
                .unwrap()
                .push((title.to_owned(), body.to_owned()));
            Ok(())
        }
    }

    #[test]
    fn available_notice_is_due_once_per_version() {
        use ao_core::updates::LatestRelease;

        use super::available_due;

        let running = "0.1.0";
        let mut state = UpdateState {
            latest: Some(LatestRelease {
                version: "0.2.0".into(),
                tag: "v0.2.0".into(),
                url: "https://example.invalid/v0.2.0".into(),
            }),
            ..UpdateState::default()
        };
        let due = |mode, dev, state: &UpdateState| available_due(mode, dev, state, running);
        assert_eq!(
            due(UpdateMode::Notify, false, &state).as_deref(),
            Some("0.2.0")
        );
        // Auto mode only on a dev build, which never installs on its own.
        assert_eq!(
            due(UpdateMode::Auto, true, &state).as_deref(),
            Some("0.2.0")
        );
        assert_eq!(due(UpdateMode::Auto, false, &state), None);
        assert_eq!(due(UpdateMode::Off, true, &state), None);
        // Not again for a version already noticed, nor one set aside.
        state.notified_version = Some("0.2.0".into());
        assert_eq!(due(UpdateMode::Notify, false, &state), None);
        state.notified_version = None;
        state.skipped = vec!["0.2.0".into()];
        assert_eq!(due(UpdateMode::Notify, false, &state), None);
        // Nothing newer than the running build.
        state.skipped.clear();
        assert_eq!(
            available_due(UpdateMode::Notify, false, &state, "0.2.0"),
            None
        );
    }

    #[tokio::test]
    async fn auto_swap_failed_sets_aside_and_notifies() {
        let h = home().await;
        h.set_mode(UpdateMode::Auto).await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let recorder = Arc::new(Recorder::default());
        let restart = Restart::default();
        let updates = Updates::new(Arc::clone(&installer), restart.clone())
            .with_notifier(Arc::clone(&recorder) as Arc<dyn Notifier>);

        // The applications folder can't take the new app, so the swap fails.
        let apps = h.targets.applications.clone();
        std::fs::set_permissions(&apps, std::fs::Permissions::from_mode(0o555)).unwrap();
        AutoInstall::install(&updates).await;
        std::fs::set_permissions(&apps, std::fs::Permissions::from_mode(0o755)).unwrap();
        let notice = (
            "Update didn't take".to_owned(),
            format!(
                "{NEW} couldn't be installed; still on {VERSION}. Run agent-office update --to {NEW} to try again."
            ),
        );
        assert_eq!(recorder.posts(), std::slice::from_ref(&notice));
        let state = h.state().await;
        assert_eq!(state.skipped, [NEW.to_owned()]);
        assert_eq!(state.last_install.unwrap().outcome, "swap_failed");
        assert_eq!(state.installing, None);
        assert!(!restart.requested());

        // The next re-look doesn't try it again.
        let downloads = installer.checker().http().downloads();
        AutoInstall::install(&updates).await;
        assert_eq!(installer.checker().http().downloads(), downloads);
        assert_eq!(recorder.posts(), [notice]);
    }

    #[tokio::test]
    async fn auto_install_waits_when_not_running_installed() {
        // Not running as the installed binary is a setup problem, not the
        // release's fault: the automatic gate waits before downloading, and
        // nothing is set aside, recorded or posted.
        let h = home().await;
        h.set_mode(UpdateMode::Auto).await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = Arc::new(
            h.installer(config, http, FakeCodesign::default())
                .with_needs_installed_run(true),
        );
        installer.checker().check_now().await.unwrap();
        let recorder = Arc::new(Recorder::default());
        let updates = Updates::new(Arc::clone(&installer), Restart::default())
            .with_notifier(Arc::clone(&recorder) as Arc<dyn Notifier>);
        let quiet = AutoInstall::quiet(&updates).await.unwrap();
        assert_eq!(gate(Caller::Auto, &quiet), Err(Wait::NotInstalledBinary));

        // Should an automatic install get past the loop anyway, the gate
        // under the hold stops it the same way.
        let before = h.state().await;
        AutoInstall::install(&updates).await;
        let after = h.state().await;
        assert!(after.skipped.is_empty());
        assert_eq!(after.last_install, before.last_install);
        assert_eq!(after.installing, None);
        assert!(recorder.posts().is_empty());
    }

    #[tokio::test]
    async fn after_restart_notices_only_automatic_installs() {
        let file = |to: &str, auto: bool| StateFile {
            from: "0.1.0".into(),
            to: to.into(),
            started_ms: 5,
            auto,
            ..StateFile::default()
        };
        let recorder = Arc::new(Recorder::default());
        let notifier = Arc::clone(&recorder) as Arc<dyn Notifier>;
        // No state file, or a manual install that took or didn't: nothing.
        after_restart(Arc::clone(&notifier), None).await;
        for installed in [true, false] {
            let restarted = Restarted {
                file: file(if installed { VERSION } else { NEW }, false),
                installed,
            };
            after_restart(Arc::clone(&notifier), Some(restarted)).await;
        }
        assert!(recorder.posts().is_empty());

        // An automatic install: updated, or didn't take.
        let took = Restarted {
            file: file(VERSION, true),
            installed: true,
        };
        after_restart(Arc::clone(&notifier), Some(took)).await;
        let missed = Restarted {
            file: file(NEW, true),
            installed: false,
        };
        after_restart(notifier, Some(missed)).await;
        assert_eq!(
            recorder.posts(),
            [
                ("Agent Office updated".to_owned(), VERSION.to_owned()),
                (
                    "Update didn't take".to_owned(),
                    didnt_take_body(NEW, VERSION)
                ),
            ]
        );
    }

    #[tokio::test]
    async fn after_restart_follows_the_start_guard() {
        use super::super::start::{Reverted, StartFailed};

        let recorder = Arc::new(Recorder::default());
        let notifier = Arc::clone(&recorder) as Arc<dyn Notifier>;
        let file = |auto: bool| StateFile {
            from: VERSION.into(),
            to: NEW.into(),
            started_ms: 5,
            auto,
            from_schema: Some(9),
            starts: 1,
            ..StateFile::default()
        };
        // Put back by the guard: one "Update didn't take" with its own
        // body, for an asked install and an automatic one alike.
        for auto in [false, true] {
            let restarted = Restarted {
                file: StateFile {
                    reverted: Some(Reverted {
                        reason: "io".into(),
                    }),
                    ..file(auto)
                },
                installed: false,
            };
            after_restart(Arc::clone(&notifier), Some(restarted)).await;
        }
        let reverted = (
            "Update didn't take".to_owned(),
            format!(
                "Update to {NEW} didn't start, so {VERSION} is back. It won't be installed again automatically; run agent-office update --to {NEW} to try it again."
            ),
        );
        assert_eq!(recorder.posts(), [reverted.clone(), reverted]);

        // With `start_failed`, nothing, whatever else the file says.
        let failed = StartFailed {
            reason: "revert_failed".into(),
            schema: Some(9),
            notified: true,
        };
        for installed in [false, true] {
            let restarted = Restarted {
                file: StateFile {
                    start_failed: Some(failed.clone()),
                    ..file(true)
                },
                installed,
            };
            after_restart(Arc::clone(&notifier), Some(restarted)).await;
        }
        assert_eq!(recorder.posts().len(), 2);
    }

    #[tokio::test]
    async fn failed_preflight_notifies_in_auto_mode() {
        let h = home().await;
        h.set_mode(UpdateMode::Auto).await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.archive(NEW, NEW, 1, Twist::None), |_| {});
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let recorder = Arc::new(Recorder::default());
        let updates = Updates::new(installer, Restart::default())
            .with_notifier(Arc::clone(&recorder) as Arc<dyn Notifier>);

        AutoInstall::install(&updates).await;
        let held_back = (
            "Update held back".to_owned(),
            format!("{NEW} failed its check"),
        );
        assert_eq!(recorder.posts(), std::slice::from_ref(&held_back));
        assert_eq!(h.state().await.skipped, [NEW.to_owned()]);

        // The version is set aside: the next automatic try stops early and
        // posts nothing more.
        AutoInstall::install(&updates).await;
        assert_eq!(recorder.posts(), [held_back]);

        // An install someone asked for that fails its preflight posts
        // nothing: whoever asked hears from it directly.
        let h = home().await;
        h.set_mode(UpdateMode::Auto).await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.archive(NEW, NEW, 1, Twist::None), |_| {});
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        let recorder = Arc::new(Recorder::default());
        let updates = Updates::new(installer, Restart::default())
            .with_notifier(Arc::clone(&recorder) as Arc<dyn Notifier>);
        let ticket = updates.install(Request {
            to: None,
            caller: Caller::Asked,
        });
        let ended = ticket.done.await.unwrap();
        assert_eq!(ended.unwrap_err().code(), "preflight_failed");
        assert!(recorder.posts().is_empty());
    }
}
