//! Update notices (design D8): what to post, and when.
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
//!
//! A click on any of them opens nothing. Logs name the notice and the
//! version, never its text.

use std::sync::Arc;

use ao_core::updates::{UpdateMode, UpdateState};

use super::check::{Checker, Timed};
use super::http::Http;
use super::manifest;
use super::start::StateFile;
use crate::service::notify::Notifier;
use crate::version::VERSION;

pub const AVAILABLE_TITLE: &str = "Update available";
pub const UPDATED_TITLE: &str = "Agent Office updated";
pub const HELD_BACK_TITLE: &str = "Update held back";

/// The body of "Update available" for `version`.
pub fn available_body(version: &str) -> String {
    format!("Agent Office {version} is out. Run agent-office update to install it.")
}

/// The body of "Update held back" for `version`.
pub fn held_back_body(version: &str) -> String {
    format!("{version} failed its check")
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

/// At start: when an automatic install made this start (`restarted` is
/// the state file naming this version), posts "Agent Office updated" in
/// the background.
pub fn after_restart(notifier: &Arc<dyn Notifier>, restarted: Option<StateFile>) {
    let Some(state) = restarted.filter(|s| s.auto) else {
        return;
    };
    let notifier = Arc::clone(notifier);
    tokio::spawn(async move {
        let version = state.to;
        post(
            &notifier,
            "updated",
            &version,
            UPDATED_TITLE,
            version.clone(),
        )
        .await;
    });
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

    use super::super::Updates;
    use super::super::auto::AutoInstall;
    use super::super::install::tests::{FakeCodesign, NEW, Twist, home, release_config};
    use super::super::install::{Caller, Request, Restart};
    use crate::service::notify::Notifier;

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
