//! Notifications: one native notification for each page that starts
//! waiting on you, posted through the notifier helper app.
//!
//! One task keeps the set of pages known to be waiting. It reads that set
//! once at start, before any request is served, and posts nothing for it.
//! On a page, answer or delete event it waits [`COALESCE`] for more, reads
//! Waiting on You again, posts for each page not in the set, and replaces
//! the set with what it read. So a page notifies again only after it left
//! and came back.
//!
//! Logs hold page ids and exit codes only, never titles.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ao_core::model::{PageId, PageSummary};
use ao_core::{Envelope, Error, Event, EventBus};
use tokio::sync::{broadcast, oneshot};

use super::store_thread::StoreHandle;
use crate::launchd::NOTIFIER_BUNDLE;

/// How long to wait for more changes before reading Waiting on You.
pub const COALESCE: Duration = Duration::from_millis(500);
/// Most characters of a page title a notification shows.
pub const MAX_BODY_CHARS: usize = 120;
/// The helper's executable inside its bundle.
pub const NOTIFIER_EXECUTABLE: &str = "Contents/MacOS/agent-office-notifier";

/// Posts one notification for a page.
pub trait Notifier: Send + Sync {
    fn post(&self, page: &PageId, title: &str) -> io::Result<()>;
}

/// Runs the helper app's executable with argv `post <page-id> <title>`,
/// never through a shell, and waits for it to exit (it caps itself at
/// 10 s). An exit code other than 0 is logged; 3 means notifications are
/// switched off for it in System Settings.
pub struct AppNotifier {
    program: PathBuf,
}

impl AppNotifier {
    pub fn new(program: PathBuf) -> Self {
        Self { program }
    }
}

impl Notifier for AppNotifier {
    fn post(&self, page: &PageId, title: &str) -> io::Result<()> {
        let status = Command::new(&self.program)
            .arg("post")
            .arg(&page.0)
            .arg(title)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if !status.success() {
            match status.code() {
                Some(code) => tracing::warn!(page = %page, code, "notifier helper failed"),
                None => tracing::warn!(page = %page, "notifier helper was killed"),
            }
        }
        Ok(())
    }
}

/// No helper is installed: posts are dropped, with one warning.
#[derive(Default)]
pub struct NoNotifier {
    warned: AtomicBool,
}

impl Notifier for NoNotifier {
    fn post(&self, _page: &PageId, _title: &str) -> io::Result<()> {
        if !self.warned.swap(true, Ordering::SeqCst) {
            tracing::warn!("no notifier helper is installed; notifications are not shown");
        }
        Ok(())
    }
}

/// The notifier for a service on `home`: the `AGENT_OFFICE_NOTIFIER`
/// program when test hooks are on, else the helper installed at
/// `<home>/AgentOfficeNotifier.app`, else [`NoNotifier`].
pub fn notifier_from_env(home: &Path) -> Arc<dyn Notifier> {
    notifier_from_vars(home, |k| std::env::var(k).ok(), super::hooks_requested())
}

/// [`notifier_from_env`] with the variables `get` gives; with test hooks
/// off, nothing is read.
pub fn notifier_from_vars(
    home: &Path,
    get: impl Fn(&str) -> Option<String>,
    test_hooks: bool,
) -> Arc<dyn Notifier> {
    if test_hooks && let Some(program) = get("AGENT_OFFICE_NOTIFIER").filter(|v| !v.is_empty()) {
        return Arc::new(AppNotifier::new(PathBuf::from(program)));
    }
    let installed = home.join(NOTIFIER_BUNDLE).join(NOTIFIER_EXECUTABLE);
    if installed.is_file() {
        Arc::new(AppNotifier::new(installed))
    } else {
        Arc::new(NoNotifier::default())
    }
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

/// Starts the notifier's task. The pages waiting now are read before this
/// returns any later store call a chance to run (the read is queued on the
/// store thread at once), so they never notify.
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
}
