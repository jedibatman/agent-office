//! The store thread: the one thread that owns the database connection.
//!
//! Requests reach it over an mpsc channel and get their reply on a oneshot.
//! Jobs run one at a time in the order sent.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ao_core::{Error, EventBus, Store};
use tokio::sync::oneshot;

use crate::host::Hosts;

type Job = Box<dyn FnOnce(&Store) + Send>;

/// A cheap, cloneable way to run calls on the store thread.
#[derive(Clone)]
pub struct StoreHandle {
    jobs: mpsc::Sender<Job>,
    #[cfg(debug_assertions)]
    hooks: std::sync::Arc<hooks::Hooks>,
}

/// Starts the store thread and waits until it is ready to serve. Right
/// after opening the database it gives the store the label rules of `hosts`.
/// Its next actions are ending the processes of open runs left behind by an
/// earlier start, each as its session's own host recognises it (SIGTERM,
/// then SIGKILL after `orphan_grace`), and then closing those runs, so
/// nothing is served, and no sweep runs, before that.
///
/// Returns the handle and the event bus, which callers use off the store
/// thread (subscribing, the position, `Resync`).
pub async fn start(
    db: PathBuf,
    hooks_enabled: bool,
    orphan_grace: Duration,
    hosts: Arc<Hosts>,
) -> Result<(StoreHandle, EventBus), Error> {
    let (store, bus, _ended) = start_counting(db, hooks_enabled, orphan_grace, hosts).await?;
    Ok((store, bus))
}

/// [`start`], also answering how many processes of runs left open it
/// ended. Their SIGKILL comes `orphan_grace` later, from a thread of this
/// process, so a short-lived caller that ended any stays alive that long.
pub async fn start_counting(
    db: PathBuf,
    hooks_enabled: bool,
    orphan_grace: Duration,
    hosts: Arc<Hosts>,
) -> Result<(StoreHandle, EventBus, usize), Error> {
    let (jobs, rx) = mpsc::channel::<Job>();
    let (ready_tx, ready_rx) = oneshot::channel::<Result<(EventBus, usize), Error>>();
    std::thread::Builder::new()
        .name("store".into())
        .spawn(move || {
            let (store, ended) = match Store::open(&db).and_then(|mut s| {
                s.set_label_rule(hosts.label_rule());
                s.set_open_label_rule(hosts.open_label_rule());
                let ended = super::runner::end_orphan_runs(&s, orphan_grace, &hosts)?;
                if ended > 0 {
                    tracing::info!(ended, "ended run processes left by an earlier start");
                }
                let closed = s.close_open_runs(now_ms())?;
                if closed > 0 {
                    tracing::info!(closed, "closed runs left open by an earlier start");
                }
                Ok((s, ended))
            }) {
                Ok(opened) => opened,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            let _ = ready_tx.send(Ok((store.bus().clone(), ended)));
            for job in rx {
                // A panicking call drops its reply sender (the caller sees
                // an internal error) and the thread keeps serving. Its
                // transaction, if any, rolled back as it unwound.
                if catch_unwind(AssertUnwindSafe(|| job(&store))).is_err() {
                    tracing::error!(code = "panic", "a store call panicked");
                }
            }
        })?;
    let (bus, ended) = ready_rx.await.map_err(|_| gone())??;
    #[cfg(not(debug_assertions))]
    let _ = hooks_enabled;
    Ok((
        StoreHandle {
            jobs,
            #[cfg(debug_assertions)]
            hooks: std::sync::Arc::new(hooks::Hooks::new(hooks_enabled)),
        },
        bus,
        ended,
    ))
}

impl StoreHandle {
    /// Runs `f` on the store thread for a request and returns its result.
    /// In debug builds a test hook can make this fail instead.
    pub async fn call<T, F>(&self, f: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&Store) -> Result<T, Error> + Send + 'static,
    {
        #[cfg(debug_assertions)]
        let hooks = self.hooks.clone();
        self.run(move |store| {
            #[cfg(debug_assertions)]
            if hooks.take_fail_next() {
                return Err(Error::Io(std::io::Error::other("failed by a test hook")));
            }
            f(store)
        })
        .await
    }

    /// Queues `f` on the store thread without waiting for it, for a caller
    /// that can't wait (a drop guard).
    pub fn queue<F>(&self, f: F)
    where
        F: FnOnce(&Store) + Send + 'static,
    {
        let _ = self.jobs.send(Box::new(f));
    }

    /// Runs `f` on the store thread for the service itself (the lease sweep
    /// and the prune). Test hooks never touch these.
    pub async fn run<T, F>(&self, f: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&Store) -> Result<T, Error> + Send + 'static,
    {
        let (tx, rx) = oneshot::channel();
        let job: Job = Box::new(move |store| {
            let _ = tx.send(f(store));
        });
        self.jobs.send(job).map_err(|_| gone())?;
        rx.await.map_err(|_| gone())?
    }
}

/// The store thread stopped, or a call on it panicked.
fn gone() -> Error {
    Error::Io(std::io::Error::other("the store thread is not answering"))
}

/// The current time in milliseconds since the Unix epoch, UTC.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Test-only hooks, switched on by `AGENT_OFFICE_TEST_HOOKS=1`. Compiled
/// only into debug builds, so a release binary has none to switch on.
#[cfg(debug_assertions)]
pub mod hooks {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::{Job, StoreHandle};

    /// The longest a test may hold the store thread or delay a request.
    const MAX_HOLD: Duration = Duration::from_secs(30);

    pub struct Hooks {
        pub enabled: bool,
        fail_next: AtomicBool,
        /// How long to delay requests, and to which path (any path if
        /// `None`).
        delay: Mutex<Option<(Duration, Option<String>)>>,
    }

    impl Hooks {
        pub fn new(enabled: bool) -> Self {
            Self {
                enabled,
                fail_next: AtomicBool::new(false),
                delay: Mutex::new(None),
            }
        }

        pub(super) fn take_fail_next(&self) -> bool {
            self.fail_next.swap(false, Ordering::SeqCst)
        }
    }

    impl StoreHandle {
        pub fn hooks_enabled(&self) -> bool {
            self.hooks.enabled
        }

        /// Keeps the store thread busy for `duration`. Returns once the
        /// hold is queued: every store call sent after this waits for it.
        pub fn hold(&self, duration: Duration) {
            let duration = duration.min(MAX_HOLD);
            let job: Job = Box::new(move |_| std::thread::sleep(duration));
            let _ = self.jobs.send(job);
        }

        /// Makes the next request's store call fail with an internal error.
        pub fn fail_next(&self) {
            self.hooks.fail_next.store(true, Ordering::SeqCst);
        }

        /// Delays every later request to `path` (any path if `None`) by
        /// `duration` before it is handled; zero stops delaying.
        pub fn set_delay(&self, duration: Duration, path: Option<String>) {
            let delay = (!duration.is_zero()).then(|| (duration.min(MAX_HOLD), path));
            *self.hooks.delay.lock().unwrap_or_else(|e| e.into_inner()) = delay;
        }

        /// How long to delay a request to `path`, if at all.
        pub fn delay_for(&self, path: &str) -> Option<Duration> {
            let delay = self.hooks.delay.lock().unwrap_or_else(|e| e.into_inner());
            match &*delay {
                Some((duration, None)) => Some(*duration),
                Some((duration, Some(only))) if only == path => Some(*duration),
                _ => None,
            }
        }
    }
}
