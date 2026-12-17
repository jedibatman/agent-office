//! Notifications: one native notification for each page that starts
//! waiting on you, posted through the installed app's main executable
//! (`Agent Office.app/Contents/MacOS/Agent Office`), the notifier.
//!
//! One task keeps the set of pages known to be waiting. It reads that set
//! once at start, before any request is served, and posts nothing for it.
//! On a page, answer or delete event it waits [`COALESCE`] for more, reads
//! Waiting on You again, posts for each page not in the set, and replaces
//! the set with what it read. So a page notifies again only after it left
//! and came back.
//!
//! Update notices (`post-update`) go through the same helper; what to post
//! is decided in `update::notice`.
//!
//! Logs hold page ids and exit codes only, never titles; an update notice
//! logs only that it is one.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ao_core::model::{PageId, PageSummary};
use ao_core::{Envelope, Error, Event, EventBus};
use tokio::sync::{broadcast, oneshot};

use super::store_thread::StoreHandle;
use crate::launchd::{self, Targets};

/// How long to wait for more changes before reading Waiting on You.
pub const COALESCE: Duration = Duration::from_millis(500);
/// Most characters of a page title a notification shows.
pub const MAX_BODY_CHARS: usize = 120;
/// The notifier inside the app: the app's main executable.
pub const NOTIFIER_EXECUTABLE: &str = crate::launchd::APP_EXECUTABLE;
/// How long a helper may run before the service kills it. The helper caps
/// itself at 10 s; this covers one that hangs before it gets that far.
pub const HELPER_LIMIT: Duration = Duration::from_secs(15);
/// How often a running helper is checked for exit.
const HELPER_POLL: Duration = Duration::from_millis(50);
/// The helper's exit code when notifications are switched off for it.
const EXIT_SWITCHED_OFF: i32 = 3;

/// Posts notifications through the helper.
pub trait Notifier: Send + Sync {
    /// One notification for a page.
    fn post(&self, page: &PageId, title: &str) -> io::Result<()>;
    /// An update notice with the given title and body. A click on it opens
    /// nothing.
    fn post_update(&self, title: &str, body: &str) -> io::Result<()>;
}

/// Runs the helper app's executable with argv `post <page-id> <title>` or
/// `post-update <title> <body>`, never through a shell, and waits for it
/// to exit: it caps itself at 10 s, and is killed if still running after
/// [`HELPER_LIMIT`]. An exit code other than 0 is logged; 3 means
/// notifications are switched off for it in System Settings.
pub struct AppNotifier {
    program: PathBuf,
    limit: Duration,
}

/// How a helper run ended.
enum Ran {
    Posted,
    TimedOut,
    SwitchedOff,
    Failed(i32),
    Killed,
}

impl AppNotifier {
    pub fn new(program: PathBuf) -> Self {
        Self::with_limit(program, HELPER_LIMIT)
    }

    /// A notifier that kills its helper after `limit` instead.
    pub fn with_limit(program: PathBuf, limit: Duration) -> Self {
        Self { program, limit }
    }

    /// Runs the helper with `args` until it exits or its limit passes.
    fn run(&self, args: [&str; 3]) -> io::Result<Ran> {
        let mut child = Command::new(&self.program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let deadline = Instant::now() + self.limit;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(Ran::TimedOut);
            }
            std::thread::sleep(HELPER_POLL);
        };
        Ok(match status.code() {
            Some(0) => Ran::Posted,
            Some(EXIT_SWITCHED_OFF) => Ran::SwitchedOff,
            Some(code) => Ran::Failed(code),
            None => Ran::Killed,
        })
    }
}

impl Notifier for AppNotifier {
    fn post(&self, page: &PageId, title: &str) -> io::Result<()> {
        match self.run(["post", &page.0, title])? {
            Ran::Posted => {}
            Ran::TimedOut => tracing::warn!(page = %page, "notifier helper timed out"),
            Ran::SwitchedOff => tracing::warn!(
                page = %page,
                code = EXIT_SWITCHED_OFF,
                "notifications are switched off for the helper in System Settings"
            ),
            Ran::Failed(code) => tracing::warn!(page = %page, code, "notifier helper failed"),
            Ran::Killed => tracing::warn!(page = %page, "notifier helper was killed"),
        }
        Ok(())
    }

    fn post_update(&self, title: &str, body: &str) -> io::Result<()> {
        match self.run(["post-update", title, body])? {
            Ran::Posted => {}
            Ran::TimedOut => tracing::warn!(kind = "update", "notifier helper timed out"),
            Ran::SwitchedOff => tracing::warn!(
                kind = "update",
                code = EXIT_SWITCHED_OFF,
                "notifications are switched off for the helper in System Settings"
            ),
            Ran::Failed(code) => {
                tracing::warn!(kind = "update", code, "notifier helper failed");
            }
            Ran::Killed => tracing::warn!(kind = "update", "notifier helper was killed"),
        }
        Ok(())
    }
}

/// No helper is installed: posts are dropped, with one warning.
#[derive(Default)]
pub struct NoNotifier {
    warned: AtomicBool,
}

impl NoNotifier {
    fn drop_post(&self) -> io::Result<()> {
        if !self.warned.swap(true, Ordering::SeqCst) {
            tracing::warn!(
                "notifications are off: no installed app, or the installed service is on another home"
            );
        }
        Ok(())
    }
}

impl Notifier for NoNotifier {
    fn post(&self, _page: &PageId, _title: &str) -> io::Result<()> {
        self.drop_post()
    }

    fn post_update(&self, _title: &str, _body: &str) -> io::Result<()> {
        self.drop_post()
    }
}

/// The notifier for a service on `home`: the `AGENT_OFFICE_NOTIFIER`
/// program when test hooks are on, else the installed app's main
/// executable when the installed service runs on `home`
/// ([`installed_notifier`]), else [`NoNotifier`].
pub fn notifier_from_env(home: &Path) -> Arc<dyn Notifier> {
    let installed = Targets::for_home(home.to_owned())
        .ok()
        .and_then(|t| installed_notifier(&t));
    notifier_from_vars(
        installed.as_deref(),
        |k| std::env::var(k).ok(),
        super::hooks_requested(),
    )
}

/// The installed app's main executable, for a service on `t`'s home only
/// when the service's plist names that home
/// ([`launchd::service_installed`]): a dev or test service on another
/// home never posts through the owner's app, whose clicks open pages on
/// the installed home.
pub fn installed_notifier(t: &Targets) -> Option<PathBuf> {
    launchd::service_installed(t).then(|| t.app_executable())
}

/// [`notifier_from_env`] with the installed app's main executable
/// `installed` and the variables `get` gives; with test hooks off, nothing
/// is read.
pub fn notifier_from_vars(
    installed: Option<&Path>,
    get: impl Fn(&str) -> Option<String>,
    test_hooks: bool,
) -> Arc<dyn Notifier> {
    match notifier_program(installed, get, test_hooks) {
        Some(program) => Arc::new(AppNotifier::new(program)),
        None => Arc::new(NoNotifier::default()),
    }
}

/// The helper program [`notifier_from_vars`] runs: `AGENT_OFFICE_NOTIFIER`
/// when test hooks are on and it is set, else `installed` when it is a
/// file, else none.
pub fn notifier_program(
    installed: Option<&Path>,
    get: impl Fn(&str) -> Option<String>,
    test_hooks: bool,
) -> Option<PathBuf> {
    if test_hooks && let Some(program) = get("AGENT_OFFICE_NOTIFIER").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(program));
    }
    installed.filter(|p| p.is_file()).map(Path::to_owned)
}

/// The notification body for `title`: its first 120 characters.
pub fn body(title: &str) -> String {
    title.chars().take(MAX_BODY_CHARS).collect()
}

/// Whether an event can change Waiting on You.
fn wakes(event: &Event) -> bool {
    matches!(
        event,
        Event::PageChanged { .. } | Event::AnswerChanged { .. } | Event::PageDeleted { .. }
    )
}

/// Starts the notifier's task. The read of the pages waiting now is queued
/// on the store thread before this returns, so it runs ahead of any later
/// store call, and those pages never notify.
pub fn spawn_notifier(store: StoreHandle, bus: EventBus, notifier: Arc<dyn Notifier>) {
    // Subscribed before the first read, so nothing in between is missed.
    let events = bus.subscribe();
    let (tx, rx) = oneshot::channel();
    store.queue(move |s| {
        let _ = tx.send(s.waiting_on_you());
    });
    tokio::spawn(async move {
        let first = rx.await.unwrap_or_else(|_| Err(gone()));
        notify_loop(store, events, notifier, first).await;
    });
}

async fn notify_loop(
    store: StoreHandle,
    mut events: broadcast::Receiver<Envelope>,
    notifier: Arc<dyn Notifier>,
    first: Result<Vec<PageSummary>, Error>,
) {
    // `None` until a read succeeds: the first good read only sets it.
    let mut known: Option<HashSet<PageId>> = match first {
        Ok(pages) => Some(pages.into_iter().map(|p| p.id).collect()),
        Err(e) => {
            tracing::error!(code = e.code(), "could not read the pages waiting on you");
            None
        }
    };
    loop {
        match events.recv().await {
            Ok(envelope) if wakes(&envelope.event) => {}
            Ok(_) => continue,
            Err(broadcast::error::RecvError::Lagged(_)) => {}
            Err(broadcast::error::RecvError::Closed) => return,
        }
        tokio::time::sleep(COALESCE).await;
        // What came in meanwhile is covered by the read below.
        loop {
            match events.try_recv() {
                Ok(_) | Err(broadcast::error::TryRecvError::Lagged(_)) => {}
                Err(broadcast::error::TryRecvError::Empty) => break,
                Err(broadcast::error::TryRecvError::Closed) => return,
            }
        }
        let current = match store.run(|s| s.waiting_on_you()).await {
            Ok(pages) => pages,
            Err(e) => {
                tracing::error!(code = e.code(), "could not read the pages waiting on you");
                continue;
            }
        };
        let entered: Vec<(PageId, String)> = match &known {
            Some(known) => current
                .iter()
                .filter(|p| !known.contains(&p.id))
                .map(|p| (p.id.clone(), body(&p.title)))
                .collect(),
            None => Vec::new(),
        };
        known = Some(current.into_iter().map(|p| p.id).collect());
        if entered.is_empty() {
            continue;
        }
        let notifier = Arc::clone(&notifier);
        // The helper is waited on off the async workers, one post at a time.
        let posted = tokio::task::spawn_blocking(move || {
            for (page, body) in entered {
                tracing::info!(page = %page, "page entered waiting on you");
                if let Err(e) = notifier.post(&page, &body) {
                    tracing::warn!(page = %page, kind = ?e.kind(), "notifier helper could not run");
                }
            }
        })
        .await;
        if posted.is_err() {
            tracing::error!(code = "panic", "a notification post panicked");
        }
    }
}

fn gone() -> Error {
    Error::Io(io::Error::other("the store thread is not answering"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_counts_characters_not_bytes() {
        let title: String = "é".repeat(130);
        assert_eq!(body(&title), "é".repeat(120));
        assert_eq!(body("short"), "short");
    }

    #[test]
    fn hung_helper_is_killed_after_limit() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let program = tmp.path().join("hung-helper");
        std::fs::write(&program, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

        let notifier = AppNotifier::with_limit(program, Duration::from_millis(200));
        let started = Instant::now();
        assert!(notifier.post(&PageId("p".into()), "t").is_ok());
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "returned after {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn notifier_override_needs_test_hooks() {
        let tmp = tempfile::tempdir().unwrap();
        let t = Targets::for_user(&tmp.path().join("user"), tmp.path().join("home"));
        let installed = t.app_executable();
        assert_eq!(
            installed,
            tmp.path()
                .join("user/Applications/Agent Office.app/Contents/MacOS/Agent Office")
        );
        let app = Some(installed.as_path());
        let get = |k: &str| (k == "AGENT_OFFICE_NOTIFIER").then(|| "/fake/notifier".to_owned());
        let none = |_: &str| None;

        // No app installed: only test hooks bring in the override.
        assert_eq!(notifier_program(app, get, false), None);
        assert_eq!(notifier_program(None, get, false), None);
        assert_eq!(
            notifier_program(app, get, true),
            Some(PathBuf::from("/fake/notifier"))
        );

        // With the app installed, it is used unless test hooks override it.
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, b"").unwrap();
        assert_eq!(notifier_program(app, get, false), Some(installed.clone()));
        assert_eq!(notifier_program(app, none, true), Some(installed.clone()));
        assert_eq!(
            notifier_program(app, get, true),
            Some(PathBuf::from("/fake/notifier"))
        );
    }

    /// A service on another home than the installed service's (a dev or
    /// test service) never posts through the owner's app.
    #[test]
    fn installed_app_notifies_only_for_the_installed_home() {
        let tmp = tempfile::tempdir().unwrap();
        let user = tmp.path().join("user");
        let t = Targets::for_user(&user, tmp.path().join("home"));
        let installed = t.app_executable();
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, b"").unwrap();
        std::fs::create_dir_all(&t.launch_agents).unwrap();

        // No service plist at all.
        assert_eq!(installed_notifier(&t), None);

        // The plist names another home.
        let other = Targets::for_user(&user, tmp.path().join("other"));
        std::fs::write(t.plist(), crate::launchd::render_plist(&other, "/usr/bin")).unwrap();
        assert_eq!(installed_notifier(&t), None);

        // The plist names this home.
        std::fs::write(t.plist(), crate::launchd::render_plist(&t, "/usr/bin")).unwrap();
        assert_eq!(installed_notifier(&t), Some(installed));
    }
}
