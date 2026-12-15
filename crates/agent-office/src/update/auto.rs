//! Quiet moments (add-self-update D5): the one gate every install passes, and
//! the automatic loop.
//!
//! An install someone asked for waits only for open runs. An automatic one
//! also needs the mode to be `auto`, a version available and not held back,
//! a build that isn't a dev build, a service running as the installed
//! binary (where that is needed), and ten minutes since the last answer a
//! person made. The loop checks the gate from stored state every re-look
//! before it calls the installer, so a deferral takes no lock, makes no
//! request, records nothing and sends no event; the installer checks it
//! again under the run hold.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use ao_core::updates::UpdateMode;

use super::install::Caller;

/// How long after a person's last answer an automatic install waits.
pub const QUIET_WINDOW: Duration = Duration::from_secs(10 * 60);

/// What the gate reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quiet {
    pub mode: UpdateMode,
    /// A newer version is on offer, not set aside or held back.
    pub available: bool,
    pub dev_build: bool,
    /// The service runs as the installed binary, which launchd starts
    /// again after the swap (always true where that isn't needed, as under
    /// test hooks).
    pub installed_run: bool,
    /// An unattended run is open (the store or the runner's map).
    pub run_open: bool,
    /// When a person last made an answer.
    pub last_person_answer_ms: Option<i64>,
    pub now_ms: i64,
}

/// Why an install waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    NotAuto,
    NothingAvailable,
    DevBuild,
    NotInstalledBinary,
    RunOpen,
    RecentAnswer,
}

impl Wait {
    /// One line saying why.
    pub fn detail(self) -> &'static str {
        match self {
            Wait::NotAuto => "automatic installs are off",
            Wait::NothingAvailable => "no newer version is available",
            Wait::DevBuild => "a dev build doesn't install updates on its own",
            Wait::NotInstalledBinary => {
                "the service isn't running as the installed binary, so nothing would start the new one"
            }
            Wait::RunOpen => "an unattended run is open",
            Wait::RecentAnswer => "an answer was made in the last 10 minutes",
        }
    }
}

/// The gate: `Ok` when `caller` may install now.
pub fn gate(caller: Caller, q: &Quiet) -> Result<(), Wait> {
    if caller == Caller::Auto {
        if q.mode != UpdateMode::Auto {
            return Err(Wait::NotAuto);
        }
        if !q.available {
            return Err(Wait::NothingAvailable);
        }
        if q.dev_build {
            return Err(Wait::DevBuild);
        }
        // A setup problem, not the release's fault: wait, before anything
        // is downloaded, and set nothing aside.
        if !q.installed_run {
            return Err(Wait::NotInstalledBinary);
        }
    }
    if q.run_open {
        return Err(Wait::RunOpen);
    }
    if caller == Caller::Auto
        && let Some(last) = q.last_person_answer_ms
        && q.now_ms.saturating_sub(last) < QUIET_WINDOW.as_millis() as i64
    {
        return Err(Wait::RecentAnswer);
    }
    Ok(())
}

/// What the automatic loop drives.
pub trait AutoInstall: Send + Sync + 'static {
    /// The gate's inputs from stored state, or `None` when they can't be
    /// read (the loop looks again later).
    fn quiet(&self) -> impl Future<Output = Option<Quiet>> + Send;
    /// Runs an automatic install to its end.
    fn install(&self) -> impl Future<Output = ()> + Send;
}

/// The automatic loop: every `relook`, checks the gate and, when it
/// passes, installs. It never ends.
pub async fn run_loop<T: AutoInstall>(target: Arc<T>, relook: Duration) {
    loop {
        tokio::time::sleep(relook).await;
        if let Some(quiet) = target.quiet().await
            && gate(Caller::Auto, &quiet).is_ok()
        {
            target.install().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use super::super::Updates;
    use super::super::install::tests::{FakeCodesign, NEW, home, release_config, update_events};
    use super::super::install::{Restart, lock_path};
    use super::*;

    const MINUTE_MS: i64 = 60_000;

    /// A loop target with inputs the test sets and an installer that only
    /// counts. Its clock is tokio's, so a paused clock drives it.
    struct FakeTarget {
        run_open: AtomicBool,
        last_answer_ms: Mutex<Option<i64>>,
        looks: AtomicU32,
        installs: AtomicU32,
        started: tokio::time::Instant,
    }

    /// The fake clock's time at the start.
    const BASE_MS: i64 = 1_800_000_000_000;

    impl FakeTarget {
        fn new() -> Self {
            Self {
                run_open: AtomicBool::new(false),
                last_answer_ms: Mutex::new(None),
                looks: AtomicU32::new(0),
                installs: AtomicU32::new(0),
                started: tokio::time::Instant::now(),
            }
        }

        fn installs(&self) -> u32 {
            self.installs.load(Ordering::SeqCst)
        }
    }

    impl AutoInstall for FakeTarget {
        async fn quiet(&self) -> Option<Quiet> {
            self.looks.fetch_add(1, Ordering::SeqCst);
            Some(Quiet {
                mode: UpdateMode::Auto,
                available: true,
                dev_build: false,
                installed_run: true,
                run_open: self.run_open.load(Ordering::SeqCst),
                last_person_answer_ms: *self.last_answer_ms.lock().unwrap(),
                now_ms: BASE_MS + self.started.elapsed().as_millis() as i64,
            })
        }

        async fn install(&self) {
            self.installs.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Moves the paused clock on by `by` and lets the loop run.
    async fn tick(by: Duration) {
        tokio::time::advance(by).await;
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
    }

    fn quiet(last_answer_ms: Option<i64>, now_ms: i64) -> Quiet {
        Quiet {
            mode: UpdateMode::Auto,
            available: true,
            dev_build: false,
            installed_run: true,
            run_open: false,
            last_person_answer_ms: last_answer_ms,
            now_ms,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn auto_install_waits_for_open_run() {
        let target = Arc::new(FakeTarget::new());
        target.run_open.store(true, Ordering::SeqCst);
        let relook = Duration::from_secs(5 * 60);
        let task = tokio::spawn(run_loop(Arc::clone(&target), relook));
        // Let the loop start its first wait.
        tick(Duration::ZERO).await;
        for n in 1..=3 {
            tick(relook).await;
            assert_eq!(target.looks.load(Ordering::SeqCst), n);
            assert_eq!(target.installs(), 0, "installed while a run was open");
        }
        // The first re-look after the run closes installs.
        target.run_open.store(false, Ordering::SeqCst);
        tick(relook / 2).await;
        assert_eq!(target.installs(), 0);
        tick(relook / 2).await;
        assert_eq!(target.installs(), 1);
        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn auto_gate_waits_ten_quiet_minutes() {
        let now = BASE_MS;
        assert_eq!(
            gate(Caller::Auto, &quiet(Some(now - 9 * MINUTE_MS), now)),
            Err(Wait::RecentAnswer)
        );
        assert_eq!(
            gate(Caller::Auto, &quiet(Some(now - 10 * MINUTE_MS), now)),
            Ok(())
        );
        assert_eq!(gate(Caller::Auto, &quiet(None, now)), Ok(()));
        // Someone asked: the answer window doesn't apply.
        assert_eq!(gate(Caller::Asked, &quiet(Some(now - 1), now)), Ok(()));

        // Each other condition of an automatic install.
        let base = quiet(None, now);
        let refused = |q: Quiet| gate(Caller::Auto, &q);
        assert_eq!(
            refused(Quiet {
                mode: UpdateMode::Notify,
                ..base
            }),
            Err(Wait::NotAuto)
        );
        assert_eq!(
            refused(Quiet {
                available: false,
                ..base
            }),
            Err(Wait::NothingAvailable)
        );
        assert_eq!(
            refused(Quiet {
                dev_build: true,
                ..base
            }),
            Err(Wait::DevBuild)
        );
        assert_eq!(
            refused(Quiet {
                installed_run: false,
                ..base
            }),
            Err(Wait::NotInstalledBinary)
        );
        assert_eq!(
            refused(Quiet {
                run_open: true,
                ..base
            }),
            Err(Wait::RunOpen)
        );
        // An asked install minds only the runs (its swap refuses when the
        // service isn't the installed binary).
        let asked = Quiet {
            mode: UpdateMode::Off,
            available: false,
            dev_build: true,
            installed_run: false,
            ..base
        };
        assert_eq!(gate(Caller::Asked, &asked), Ok(()));
        assert_eq!(
            gate(
                Caller::Asked,
                &Quiet {
                    run_open: true,
                    ..asked
                }
            ),
            Err(Wait::RunOpen)
        );

        // Through the loop: an answer 9 minutes before the start holds the
        // look at 30 s back; the look at 60 s, 10 minutes on, installs.
        let target = Arc::new(FakeTarget::new());
        *target.last_answer_ms.lock().unwrap() = Some(BASE_MS - 9 * MINUTE_MS);
        let relook = Duration::from_secs(30);
        let task = tokio::spawn(run_loop(Arc::clone(&target), relook));
        // Let the loop start its first wait.
        tick(Duration::ZERO).await;
        tick(relook).await;
        assert_eq!(target.installs(), 0);
        tick(relook).await;
        assert_eq!(target.installs(), 1);
        task.abort();
    }

    #[tokio::test]
    async fn auto_install_deferred_records_nothing() {
        // The service's own loop target, on a real store, with a release
        // found and the mode `auto`, while a run is open.
        let h = home().await;
        h.set_mode(UpdateMode::Auto).await;
        let config = release_config();
        let http = h.feed(&config, NEW, &h.good_archive(), |_| {});
        let installer = Arc::new(h.installer(config, http, FakeCodesign::default()));
        installer.checker().check_now().await.unwrap();
        let requests = installer.checker().http().requests();
        let restart = Restart::default();
        let updates = Arc::new(Updates::new(Arc::clone(&installer), restart.clone()));
        h.runs.in_flight.store(true, Ordering::SeqCst);
        let mut events = h.bus.subscribe();
        let before = h.state().await;

        let task = tokio::spawn(run_loop(Arc::clone(&updates), Duration::from_millis(10)));
        for _ in 0..500 {
            if h.runs.looks.load(Ordering::SeqCst) >= 3 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(h.runs.looks.load(Ordering::SeqCst) >= 3, "three re-looks");
        // Nothing recorded, no event, no lock and no request.
        assert_eq!(h.state().await, before);
        assert_eq!(update_events(&mut events), 0);
        assert!(!lock_path(&h.home).exists());
        assert_eq!(installer.checker().http().requests(), requests);
        assert_eq!(h.runs.holds(), 0);

        // Once the run closes, a re-look installs.
        h.runs.in_flight.store(false, Ordering::SeqCst);
        for _ in 0..500 {
            if restart.requested() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(restart.requested());
        task.abort();
    }
}
