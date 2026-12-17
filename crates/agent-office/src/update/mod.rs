//! Self-update: finding a newer release on the signed update feed and
//! installing it.
//!
//! The feed is one GitHub release, `update-feed`, holding a minisign-signed
//! manifest per channel. [`check`] fetches the channel's manifest and its
//! signature over HTTPS ([`http`]), verifies the signature against the
//! built-in keys before parsing anything ([`manifest`]), and records what
//! it found in the store. [`install`] verifies a release and checks it
//! against a copy of the database before anything is replaced, stopping
//! with an [`error::UpdateError`], then swaps it in at a quiet moment
//! ([`auto`]) and has the service restart. [`notice`] decides which update
//! notifications to post. [`start`] is what every start does about
//! updates, and [`guard`] puts the previous app back when a new build can't
//! start. [`config`] holds the timings and the test hooks.
//! [`Updates`] is the service's handle on all of it.

pub mod auto;
pub mod check;
pub mod config;
pub mod error;
pub mod guard;
pub mod http;
pub mod install;
pub mod manifest;
pub mod notice;
pub mod start;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ao_core::updates::{Installing, LastError, LastInstall, UpdateChannel, UpdateMode};
use serde::Serialize;

use self::auto::{AutoInstall, Quiet};
use self::error::UpdateError;
use self::http::{Http, ReqwestHttp};
use self::install::{Caller, Codesign, Installer, ProgramCodesign, Request, Restart, Ticket};
use crate::service::notify::{NoNotifier, Notifier};
use crate::service::store_thread::now_ms;
use crate::version::VERSION;

/// The GitHub repo whose releases and update feed this build follows,
/// stamped by `build.rs` from `AGENT_OFFICE_REPO`.
pub const REPO: &str = env!("AO_REPO");

/// The one architecture releases are built for.
pub const ARCH: &str = "aarch64-apple-darwin";

/// The tag of the release that holds the manifests.
pub const FEED_TAG: &str = "update-feed";

/// `https://github.com/<repo>/releases/download/`: every URL the update
/// code fetches starts with this.
pub fn download_prefix() -> String {
    format!("https://github.com/{REPO}/releases/download/")
}

/// The release page for `tag`, built from the repo constant, never taken
/// from a manifest.
pub fn release_page(tag: &str) -> String {
    format!("https://github.com/{REPO}/releases/tag/{tag}")
}

/// Whether `version` has a prerelease part (a prerelease or a dev build).
/// A version that isn't semver counts as one, so it never reads as stable.
pub fn is_prerelease(version: &str) -> bool {
    semver::Version::parse(version).map_or(true, |v| !v.pre.is_empty())
}

/// Whether the running build is a prerelease or dev build, which decides
/// the channel until the owner picks one.
pub fn prerelease_build() -> bool {
    is_prerelease(VERSION)
}

/// Whether `version` is a dev build's (`0.0.0-dev+<commit>`): its
/// prerelease part starts with `dev`.
pub fn is_dev(version: &str) -> bool {
    semver::Version::parse(version).is_ok_and(|v| v.pre.as_str().starts_with("dev"))
}

/// Whether the running build is a dev build, which never installs on its
/// own.
pub fn dev_build() -> bool {
    is_dev(VERSION)
}

/// The newest release found, as the browser shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LatestView {
    pub version: String,
    /// Its release page.
    pub url: String,
}

/// The update state the browser reads (`GET /api/updates`, add-self-update D6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdatesView {
    pub version: &'static str,
    pub dev: bool,
    pub mode: UpdateMode,
    pub channel: UpdateChannel,
    pub channel_picked: bool,
    pub last_check_ms: Option<i64>,
    pub last_error: Option<LastError>,
    pub latest: Option<LatestView>,
    /// The latest release is newer than this build and not set aside.
    pub available: bool,
    pub installing: Option<Installing>,
    pub last_install: Option<LastInstall>,
    pub plist_outdated: bool,
}

/// The service's handle on updates: the installer, the restart it asks
/// for, what posts its notices, and whether the plist is out of date.
pub struct Updates<H: Http = ReqwestHttp, C: Codesign = ProgramCodesign> {
    installer: Arc<Installer<H, C>>,
    restart: Restart,
    notifier: Arc<dyn Notifier>,
    /// Set at start when the plist differs from what install would write;
    /// only a reinstall clears it.
    plist_outdated: AtomicBool,
}

impl<H: Http, C: Codesign> Updates<H, C> {
    pub fn new(installer: Arc<Installer<H, C>>, restart: Restart) -> Self {
        Self {
            installer,
            restart,
            notifier: Arc::new(NoNotifier::default()),
            plist_outdated: AtomicBool::new(false),
        }
    }

    /// Posts its notices through `notifier` (none are posted without one).
    pub fn with_notifier(mut self, notifier: Arc<dyn Notifier>) -> Self {
        self.notifier = notifier;
        self
    }

    pub fn notifier(&self) -> &Arc<dyn Notifier> {
        &self.notifier
    }

    pub fn installer(&self) -> &Arc<Installer<H, C>> {
        &self.installer
    }

    /// What an install asks for once its files are in place.
    pub fn restart(&self) -> &Restart {
        &self.restart
    }

    pub fn set_plist_outdated(&self, outdated: bool) {
        self.plist_outdated.store(outdated, Ordering::SeqCst);
    }

    /// Starts an install in its own task.
    pub fn install(&self, request: Request) -> Ticket {
        install::spawn(Arc::clone(&self.installer), request, self.restart.clone())
    }

    /// Runs a check now (as Check Now does) and answers the new state.
    pub async fn check_now(&self) -> Result<UpdatesView, ao_core::Error> {
        self.installer.checker().check_now().await?;
        self.view().await
    }

    /// The stored state as the browser reads it.
    pub async fn view(&self) -> Result<UpdatesView, ao_core::Error> {
        let prerelease_build = self.installer.checker().prerelease_build();
        let (setting, state) = self
            .installer
            .checker()
            .store()
            .run(move |s| Ok((s.update_setting(prerelease_build)?, s.update_state()?)))
            .await?;
        let available = state
            .latest
            .as_ref()
            .is_some_and(|l| manifest::available(&l.version, VERSION, &state.skipped));
        Ok(UpdatesView {
            version: VERSION,
            dev: self.installer.dev_build(),
            mode: setting.mode,
            channel: setting.channel,
            channel_picked: setting.channel_picked,
            last_check_ms: state.last_check_ms,
            last_error: state.last_error,
            latest: state.latest.map(|l| LatestView {
                version: l.version,
                url: l.url,
            }),
            available,
            installing: state.installing,
            last_install: state.last_install,
            plist_outdated: self.plist_outdated.load(Ordering::SeqCst),
        })
    }
}

impl<H: Http, C: Codesign> AutoInstall for Updates<H, C> {
    /// Outside `auto` mode, only the mode is read: the gate refuses on it
    /// alone, so the other reads would run every re-look for nothing.
    async fn quiet(&self) -> Option<Quiet> {
        let checker = self.installer.checker();
        let prerelease_build = checker.prerelease_build();
        let read = checker
            .store()
            .run(move |s| {
                let setting = s.update_setting(prerelease_build)?;
                if setting.mode != UpdateMode::Auto {
                    return Ok((setting, None));
                }
                Ok((
                    setting,
                    Some((s.update_state()?, s.last_person_answer_ms()?)),
                ))
            })
            .await;
        let (setting, state, last_person_answer_ms) = match read {
            Ok((setting, Some((state, last)))) => (setting, state, last),
            Ok((setting, None)) => {
                return Some(Quiet {
                    mode: setting.mode,
                    available: false,
                    dev_build: self.installer.dev_build(),
                    installed_run: false,
                    run_open: false,
                    last_person_answer_ms: None,
                    now_ms: now_ms(),
                });
            }
            Err(e) => {
                tracing::error!(code = e.code(), "reading the update state failed");
                return None;
            }
        };
        let run_open =
            match install::run_open(self.installer.runs().as_ref(), checker.store()).await {
                Ok(open) => open,
                Err(e) => {
                    tracing::error!(code = e.code(), "reading the open runs failed");
                    return None;
                }
            };
        let available = state.latest.as_ref().is_some_and(|l| {
            manifest::available(&l.version, VERSION, &state.skipped)
                && !checker.held_back().is_held(&l.version)
        });
        Some(Quiet {
            mode: setting.mode,
            available,
            dev_build: self.installer.dev_build(),
            installed_run: self.installer.installed_run(),
            run_open,
            last_person_answer_ms,
            now_ms: now_ms(),
        })
    }

    /// Runs an automatic install; when it fails its preflight, posts
    /// "Update held back", and when its swap fails, "Update didn't take".
    async fn install(&self) {
        let Ticket { started, done, .. } = self.install(Request {
            to: None,
            caller: Caller::Auto,
        });
        // Closed without a version when the install stopped early; either
        // way it is settled before `done`.
        let version = started.await.ok();
        match done.await {
            Ok(Ok(to)) => tracing::info!(to = %to, "automatic install swapped in"),
            Ok(Err(e)) => {
                tracing::info!(code = e.code(), "automatic install stopped");
                match (&e, version) {
                    (UpdateError::PreflightFailed, Some(version)) => {
                        notice::held_back(&self.notifier, &version).await;
                    }
                    (UpdateError::SwapFailed(_), Some(version)) => {
                        notice::didnt_take(&self.notifier, &version).await;
                    }
                    _ => {}
                }
            }
            Err(_) => tracing::warn!("automatic install task ended without an answer"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn plist_outdated_survives_a_check() {
        let h = install::tests::home().await;
        let config = install::tests::release_config();
        let http = h.feed(&config, install::tests::NEW, &h.good_archive(), |_| {});
        let installer =
            std::sync::Arc::new(h.installer(config, http, install::tests::FakeCodesign::default()));
        let updates = Updates::new(installer, install::Restart::default());
        assert!(!updates.view().await.unwrap().plist_outdated);
        updates.set_plist_outdated(true);
        let view = updates.check_now().await.unwrap();
        assert_eq!(view.latest.unwrap().version, install::tests::NEW);
        assert!(view.plist_outdated, "a check cleared it");
        assert!(updates.view().await.unwrap().plist_outdated);
    }

    #[tokio::test]
    async fn quiet_reads_only_the_mode_unless_auto() {
        use std::sync::atomic::Ordering;

        let h = install::tests::home().await;
        let config = install::tests::release_config();
        let http = h.feed(&config, install::tests::NEW, &h.good_archive(), |_| {});
        let installer =
            std::sync::Arc::new(h.installer(config, http, install::tests::FakeCodesign::default()));
        let updates = Updates::new(installer, install::Restart::default());
        for mode in [UpdateMode::Off, UpdateMode::Notify] {
            h.set_mode(mode).await;
            let quiet = updates.quiet().await.unwrap();
            assert_eq!(quiet.mode, mode);
            assert_eq!(auto::gate(Caller::Auto, &quiet), Err(auto::Wait::NotAuto));
        }
        assert_eq!(h.runs.looks.load(Ordering::SeqCst), 0, "the runs were read");
        h.set_mode(UpdateMode::Auto).await;
        assert_eq!(updates.quiet().await.unwrap().mode, UpdateMode::Auto);
        assert_eq!(h.runs.looks.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn dev_builds_are_told_apart() {
        assert!(is_dev("0.0.0-dev+abc1234"));
        assert!(is_dev("0.0.0-dev"));
        assert!(!is_dev("0.1.0-pre.3"));
        assert!(!is_dev("0.1.0"));
    }

    #[test]
    fn dev_and_prerelease_builds_read_as_prerelease() {
        assert!(is_prerelease("0.0.0-dev+abc1234"));
        assert!(is_prerelease("0.0.0-dev"));
        assert!(is_prerelease("0.1.0-pre.3"));
        assert!(!is_prerelease("0.1.0"));
        assert!(is_prerelease("not a version"));
    }
}
