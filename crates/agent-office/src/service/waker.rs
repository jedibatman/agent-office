//! The wake loop: starts a turn in an idle, open session that has answers
//! waiting, by running its host's wake command, for every host whose
//! sessions the service wakes ([`WakeBy::Service`](crate::host::WakeBy)).
//!
//! One task looks for sessions due a wake: at start, when an answer becomes
//! Held, when a turn ends, and every 30 s while any session of such a host
//! has an answer Held. It wakes one session at a time. Each wake spends some
//! of the owner's usage, so it is recorded before its command starts and is
//! never repeated once the command may have sent it. A session that is busy,
//! interrupted, closed or can't be judged is left alone.
//!
//! It also says when a session has become one that nothing reaches, which no
//! stored change does: when its wake is held back for a reason that doesn't
//! pass by itself (any code not in `PASSING`), and when an answer gets
//! stuck ([`stuck_since`]). Then a page that shows the session reads again.
//!
//! The command gets nothing of the answers, and the logs hold ids and codes
//! only.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
use std::time::Duration;

use ao_core::model::{AnswerStatus, HostId, OwnerStatus, SessionId};
use ao_core::sessions::{Turn, WakeCandidate, WakeMark};
use ao_core::{Envelope, Event, EventBus};
use tokio::process::{Child, Command};
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::process::signal_group;
use super::runner::RunnerHandle;
use super::store_thread::{StoreHandle, now_ms};
use crate::host::{Hosts, Liveness, WakeTarget};
use crate::paths;

/// How long after a session's last signal it is left alone: a turn that just
/// ended may be about to go on, and a one-off run about to exit.
pub const SETTLE_MS: i64 = 3_000;
/// Longest a wake command may take. A locked queue makes it wait 16 s and
/// then fail by itself, which is tried again. A kill before that would count
/// as sent, and never be.
pub const LIMIT_MS: u64 = 20_000;
/// How long a wake counts as out while the session sends no signal, and how
/// long an answer waits before it counts as stuck.
pub const OUT_MS: i64 = 120_000;
/// How often sessions with a Held answer are looked at again, and how long
/// after a wake that failed the next try comes.
pub const RECHECK_MS: u64 = 30_000;
/// How often a wake is tried in all when its command fails.
pub const MAX_TRIES: u32 = 3;
/// How long a running wake command may still take once the service is
/// stopping. One that works is done in well under a tenth of a second.
pub const STOP_GRACE: Duration = Duration::from_secs(2);
/// A held-back line is logged at most this often per session and code.
const HOLD_LOG_EVERY: Duration = Duration::from_secs(60);

/// The codes that say only "not at this moment". Any other may mean that the
/// session no longer reads as reachable.
const PASSING: [&str; 3] = ["update_hold", "wake_out", "settle"];

/// The loop's timings, and where its program is. Only test hooks can change
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeConfig {
    pub settle_ms: i64,
    pub limit: Duration,
    pub out_ms: i64,
    pub recheck: Duration,
    /// The folders a host's wake program is looked for in, and no other;
    /// `None` for the host's own. Always given while test hooks are on, if
    /// only as none at all, so a test can't find a real program.
    pub folders: Option<Vec<PathBuf>>,
}

impl WakeConfig {
    /// From the process environment, with test hooks as the service has
    /// them (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only).
    pub fn from_env() -> Self {
        Self::from_vars(|k| std::env::var(k).ok(), super::hooks_requested())
    }

    /// The defaults, with the overrides `get` gives when `test_hooks` is
    /// on: `AGENT_OFFICE_WAKE_FOLDER` (a folder, without which no program is
    /// found) and the positive millisecond counts
    /// `AGENT_OFFICE_WAKE_SETTLE_MS`, `_LIMIT_MS`, `_OUT_MS` and
    /// `_RECHECK_MS`. With test hooks off, nothing is read.
    pub fn from_vars(get: impl Fn(&str) -> Option<String>, test_hooks: bool) -> Self {
        let given = |var: &str| get(var).filter(|_| test_hooks);
        let ms = |var: &str, default: u64| {
            given(var)
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|n| *n > 0)
                .unwrap_or(default)
        };
        let signed = |var: &str, default: i64| {
            i64::try_from(ms(var, default.unsigned_abs())).unwrap_or(default)
        };
        let folder = given("AGENT_OFFICE_WAKE_FOLDER").filter(|v| !v.is_empty());
        Self {
            settle_ms: signed("AGENT_OFFICE_WAKE_SETTLE_MS", SETTLE_MS),
            limit: Duration::from_millis(ms("AGENT_OFFICE_WAKE_LIMIT_MS", LIMIT_MS)),
            out_ms: signed("AGENT_OFFICE_WAKE_OUT_MS", OUT_MS),
            recheck: Duration::from_millis(ms("AGENT_OFFICE_WAKE_RECHECK_MS", RECHECK_MS)),
            folders: test_hooks.then(|| folder.map(PathBuf::from).into_iter().collect()),
        }
    }
}

/// Since when the session has had an answer that nothing brings to it: the
/// latest of the time its oldest Held answer was made, its last wake and its
/// last signal, once that is `out_ms` ago with the turn idle and no
/// unattended run open. The one place this rule is written.
pub fn stuck_since(owner: &OwnerStatus, out_ms: i64, now_ms: i64) -> Option<i64> {
    let since = owner.waiting_since_ms?;
    let idle = owner.turn == Turn::Idle && !owner.run_open;
    (idle && now_ms.saturating_sub(since) >= out_ms).then_some(since)
}

/// The running loop.
pub struct Waker {
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

/// Starts the loop.
pub fn spawn(
    store: StoreHandle,
    bus: &EventBus,
    config: WakeConfig,
    hosts: Arc<Hosts>,
    runner: RunnerHandle,
) -> Waker {
    // Subscribed before the first look, so nothing in between is missed.
    let events = bus.subscribe();
    let (stop, stopped) = watch::channel(false);
    let wakes = Wakes::new(store, bus.clone(), config, hosts, runner);
    let task = tokio::spawn(wakes.run(events, stopped));
    Waker { stop, task }
}

impl Waker {
    /// For service exit: begins no wake from now on, takes back one whose
    /// command hasn't started, and gives a running command [`STOP_GRACE`] to
    /// end before its process group is killed. Returns once nothing is left
    /// running and the store says what was sent.
    pub async fn shutdown(self) {
        // An error means that the loop has ended already.
        let _ = self.stop.send(true);
        let _ = self.task.await;
    }
}

/// Why a session isn't woken now, as logged, and when to look again.
#[derive(Debug, PartialEq, Eq)]
struct Hold {
    code: &'static str,
    again: Duration,
}

/// What one look came to.
#[derive(Debug)]
enum Pick {
    /// This session is to be woken now, with this command.
    Due(SessionId, Box<Command>),
    /// None is. Look again then, or only on an event.
    Wait(Option<Instant>),
}

/// How much longer a session last heard at `last_hook_ms` settles, or `None`
/// when it has. The distance counts, either way: a clock that stepped back
/// a little doesn't skip the time, and one that stepped back far doesn't
/// hold a wake up for as long.
fn settling(last_hook_ms: i64, settle_ms: i64, now_ms: i64) -> Option<Duration> {
    if now_ms.saturating_sub(last_hook_ms).saturating_abs() >= settle_ms {
        return None;
    }
    let left = last_hook_ms
        .saturating_add(settle_ms)
        .saturating_sub(now_ms);
    Some(Duration::from_millis(left.unsigned_abs()))
}

/// Whether an event can make a session due a wake.
fn calls_for_a_look(event: &Event) -> bool {
    matches!(
        event,
        Event::AnswerChanged {
            status: AnswerStatus::Held,
            ..
        } | Event::SessionChanged {
            turn: Turn::Idle,
            ..
        } | Event::Resync
    )
}

/// Resolves once the service is stopping, or the loop's [`Waker`] is gone.
async fn stopping(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|stop| *stop).await;
}

/// The loop's state.
struct Wakes {
    store: StoreHandle,
    bus: EventBus,
    config: WakeConfig,
    user_home: Option<PathBuf>,
    hosts: Arc<Hosts>,
    /// The hosts whose sessions the service wakes.
    woken: Vec<HostId>,
    runner: RunnerHandle,
    /// The sessions whose last try failed, while they have an answer Held.
    failed: HashMap<SessionId, Failed>,
    logged: HashMap<(SessionId, &'static str), Instant>,
    /// The sessions with an answer Held that were last held back with a code
    /// that isn't [`PASSING`]. Each was announced once.
    told: HashSet<SessionId>,
    /// The sessions with a stuck answer, and since when. Each was announced
    /// once, and again only for another time.
    stuck: HashMap<SessionId, i64>,
}

struct Failed {
    tries: u32,
    /// When the next try may come.
    again: Instant,
}

impl Wakes {
    fn new(
        store: StoreHandle,
        bus: EventBus,
        config: WakeConfig,
        hosts: Arc<Hosts>,
        runner: RunnerHandle,
    ) -> Self {
        Self {
            store,
            bus,
            config,
            user_home: paths::user_home().ok(),
            woken: hosts.woken_by_service(),
            hosts,
            runner,
            failed: HashMap::new(),
            logged: HashMap::new(),
            told: HashSet::new(),
            stuck: HashMap::new(),
        }
    }

    /// Looks and wakes until the service stops. Only a look can be dropped
    /// half-way: it writes nothing.
    async fn run(
        mut self,
        mut events: broadcast::Receiver<Envelope>,
        mut stop: watch::Receiver<bool>,
    ) {
        if self.woken.is_empty() {
            return;
        }
        loop {
            let pick = tokio::select! {
                biased;
                () = stopping(&mut stop) => return,
                pick = self.pick() => pick,
            };
            let again = match pick {
                Pick::Due(session, command) => {
                    self.wake(session, *command, &mut stop).await;
                    // It may have taken a while: look afresh.
                    continue;
                }
                Pick::Wait(again) => again,
            };
            loop {
                tokio::select! {
                    biased;
                    () = stopping(&mut stop) => return,
                    event = events.recv() => match event {
                        Ok(envelope) if calls_for_a_look(&envelope.event) => break,
                        Ok(_) => {}
                        Err(broadcast::error::RecvError::Lagged(_)) => break,
                        Err(broadcast::error::RecvError::Closed) => return,
                    },
                    () = tokio::time::sleep_until(again.unwrap_or_else(Instant::now)),
                        if again.is_some() => break,
                }
            }
        }
    }

    /// One look: the first session that is due a wake and that nothing holds
    /// back, or when to look again.
    async fn pick(&mut self) -> Pick {
        let recheck = Instant::now() + self.config.recheck;
        let hosts = self.woken.clone();
        let read = self
            .store
            .run(move |s| {
                let holding = s.sessions_holding(&hosts)?;
                let owners = s.owner_statuses(&holding, now_ms())?;
                Ok((s.wake_candidates(&hosts)?, holding, owners))
            })
            .await;
        let (candidates, holding, owners) = match read {
            Ok(read) => read,
            Err(e) => {
                tracing::error!(code = e.code(), "sessions due a wake could not be read");
                return Pick::Wait(Some(recheck));
            }
        };
        self.failed.retain(|session, _| holding.contains(session));
        self.logged.retain(|_, at| at.elapsed() < HOLD_LOG_EVERY);
        self.told.retain(|session| holding.contains(session));
        self.announce_stuck(owners);
        let mut again = (!holding.is_empty()).then_some(recheck);
        for candidate in candidates {
            let tried = self.failed.get(&candidate.session).map(|f| f.again);
            if let Some(at) = tried.filter(|at| *at > Instant::now()) {
                again = again.min(Some(at));
                continue;
            }
            match self.ready(&candidate).await {
                Ok(command) => {
                    self.told.remove(&candidate.session);
                    return Pick::Due(candidate.session, Box::new(command));
                }
                Err(hold) => {
                    again = again.min(Some(Instant::now() + hold.again));
                    if !PASSING.contains(&hold.code) && self.told.insert(candidate.session.clone())
                    {
                        self.bus.listening_changed(candidate.session.clone());
                    }
                    self.log_hold(candidate.session, hold.code);
                }
            }
        }
        Pick::Wait(again)
    }

    /// Says once for each session whose answer got stuck that it no longer
    /// reads as reachable.
    fn announce_stuck(&mut self, owners: BTreeMap<SessionId, OwnerStatus>) {
        let now = now_ms();
        let stuck: HashMap<_, _> = owners
            .into_iter()
            .filter_map(|(id, owner)| Some((id, stuck_since(&owner, self.config.out_ms, now)?)))
            .collect();
        for (session, since) in &stuck {
            if self.stuck.get(session) != Some(since) {
                self.bus.listening_changed(session.clone());
            }
        }
        self.stuck = stuck;
    }

    /// The candidate's command, if nothing holds the wake back. Whether the
    /// session is open is asked last, just before the wake.
    async fn ready(&self, candidate: &WakeCandidate) -> Result<Command, Hold> {
        let later = |code| Hold {
            code,
            again: self.config.recheck,
        };
        if self.runner.holding_new_runs() {
            return Err(later("update_hold"));
        }
        let now = now_ms();
        if candidate.wake_out(self.config.out_ms, now) {
            return Err(later("wake_out"));
        }
        if let Some(again) = settling(candidate.last_hook_ms, self.config.settle_ms, now) {
            return Err(Hold {
                code: "settle",
                again,
            });
        }
        let folders = self.config.folders.clone();
        let home = self.user_home.clone().ok_or_else(|| later("no_home"))?;
        // The candidates are of these hosts only.
        let host = self.hosts.get(&candidate.host).cloned();
        let host = host.ok_or_else(|| later("no_host"))?;
        let candidate = candidate.clone();
        // The checks read files: off the async threads.
        let checks = tokio::task::spawn_blocking(move || {
            let mut command = host.wake_command(&WakeTarget {
                session: &candidate.session,
                records_dir: &candidate.records_dir,
                home: &home,
                folders: folders.as_deref(),
            })?;
            command.current_dir(&home);
            match host.liveness(&candidate.records_dir, &candidate.session) {
                Liveness::Open => Ok(command),
                Liveness::Closed => Err("closed"),
                Liveness::NoRecords => Err("no_session_records"),
                Liveness::Unknown | Liveness::OpenUnknownRecord => Err("liveness_unknown"),
            }
        });
        let mut command = checks
            .await
            .unwrap_or(Err("liveness_unknown"))
            .map_err(later)?;
        command
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // The service may have been started by hand inside a session.
        for var in self.hosts.session_vars(None) {
            command.env_remove(var);
        }
        Ok(command)
    }

    /// Records the wake and runs its command to its end. It is taken back
    /// when the command failed, and stays recorded when the message was sent
    /// or may have been. Never dropped half-way, so what is recorded holds.
    async fn wake(
        &mut self,
        session: SessionId,
        mut command: Command,
        stop: &mut watch::Receiver<bool>,
    ) {
        let (id, out_ms) = (session.clone(), self.config.out_ms);
        let begun = self
            .store
            .run(move |s| s.begin_wake(&id, out_ms, now_ms()))
            .await;
        let mark = match begun {
            Ok(Some(mark)) => mark,
            // A hook took the answers, or a turn began.
            Ok(None) => return,
            Err(e) => {
                tracing::error!(session = %session, code = e.code(), "wake not recorded");
                let tries = self.failed.get(&session).map_or(0, |f| f.tries);
                self.try_later(session, tries);
                return;
            }
        };
        // From a stop, or an update's gate, on nothing starts.
        if *stop.borrow() || self.runner.holding_new_runs() {
            self.take_back(&session, mark).await;
            return;
        }
        let ended = match command.spawn() {
            Ok(child) => self.end_of(child, stop).await,
            Err(_) => Ended::Failed,
        };
        match ended {
            Ended::Sent => tracing::info!(session = %session, code = "woken", "session woken"),
            Ended::Unknown(code) => {
                tracing::warn!(session = %session, code, "wake cut off, and counted as sent");
            }
            Ended::Failed => {
                let tries = self.failed.get(&session).map_or(0, |f| f.tries) + 1;
                tracing::warn!(session = %session, code = "wake_failed", tries, "wake failed");
                if tries < MAX_TRIES {
                    self.take_back(&session, mark).await;
                    self.try_later(session, tries);
                    return;
                }
            }
        }
        self.failed.remove(&session);
    }

    /// Waits for the command to end, up to the limit, or [`STOP_GRACE`] once
    /// the service is stopping, and kills its process group then.
    async fn end_of(&self, mut child: Child, stop: &mut watch::Receiver<bool>) -> Ended {
        let pid = child.id();
        let limit = async {
            let stopped = async {
                stopping(stop).await;
                tokio::time::sleep(STOP_GRACE).await;
            };
            tokio::select! {
                () = tokio::time::sleep(self.config.limit) => {}
                () = stopped => {}
            }
        };
        let status: Option<std::io::Result<ExitStatus>> = tokio::select! {
            biased;
            status = child.wait() => Some(status),
            () = limit => None,
        };
        match status {
            Some(Ok(status)) if status.success() => Ended::Sent,
            Some(Ok(status)) if status.code().is_some() => Ended::Failed,
            // A signal ended it, so nobody can tell how far it got.
            Some(_) => Ended::Unknown("wake_failed"),
            None => {
                if let Some(pid) = pid {
                    signal_group(pid, libc::SIGKILL);
                }
                let _ = child.wait().await;
                Ended::Unknown("wake_timeout")
            }
        }
    }

    /// Takes back a wake that never ran or failed. If that fails it stays
    /// recorded, and the answers wait for the session's next hook.
    async fn take_back(&self, session: &SessionId, mark: WakeMark) {
        let id = session.clone();
        if let Err(e) = self.store.run(move |s| s.cancel_wake(&id, &mark)).await {
            tracing::error!(session = %session, code = e.code(), "wake not taken back");
        }
    }

    fn try_later(&mut self, session: SessionId, tries: u32) {
        let again = Instant::now() + self.config.recheck;
        self.failed.insert(session, Failed { tries, again });
    }

    /// Logs a session held back, at most once per session and code a
    /// minute.
    fn log_hold(&mut self, session: SessionId, code: &'static str) {
        if let Entry::Vacant(entry) = self.logged.entry((session, code)) {
            tracing::info!(session = %entry.key().0, reason = code, "wake held back");
            entry.insert(Instant::now());
        }
    }
}

/// How a wake command ended.
enum Ended {
    /// The host has the message.
    Sent,
    /// It never started, or ended with an error, which almost always means
    /// that nothing was sent. So it is tried again, at the risk of one more
    /// short turn (the design's D8 names the case).
    Failed,
    /// It was cut off, so it may have been sent. The code says by what.
    Unknown(&'static str),
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use ao_core::Store;
    use ao_core::answers::SubmitInput;
    use ao_core::model::{AnswerId, AnswerKind, PageId, PageType};
    use ao_core::pages::PublishInput;
    use ao_core::sessions::Signal;
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::host::WakeBy;
    use crate::host::fake::FakeHost;
    use crate::service::runner::{self, RunnerConfig};
    use crate::service::store_thread;

    const HOST: &str = "woken";
    const MINUTE: i64 = 60_000;

    fn session(id: &str) -> SessionId {
        SessionId(id.into())
    }

    /// The loop's state over a real store and one host the service wakes,
    /// whose sessions are open and whose program notes each session it was
    /// run for.
    struct Rig {
        dir: TempDir,
        host: Arc<FakeHost>,
        bus: EventBus,
        wakes: Wakes,
        /// Never sent to, unless a test stops the loop.
        stop: watch::Sender<bool>,
        stopped: watch::Receiver<bool>,
    }

    impl Rig {
        async fn new() -> Self {
            Self::with(|_| {}, |_| {}).await
        }

        async fn with(
            set_host: impl FnOnce(&mut FakeHost),
            set_config: impl FnOnce(&mut WakeConfig),
        ) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let mut host = FakeHost::new(HOST);
            host.woken_by = WakeBy::Service;
            *host.liveness.get_mut().unwrap() = Liveness::Open;
            *host.program.get_mut().unwrap() = Some(program(dir.path(), "exit 0"));
            set_host(&mut host);
            let host = Arc::new(host);
            let hosts = Hosts::of(vec![host.clone()]);
            let grace = Duration::from_millis(10);
            let db = dir.path().join("db.sqlite");
            let (store, bus) = store_thread::start(db, false, grace, Arc::clone(&hosts))
                .await
                .unwrap();
            let runs = RunnerConfig::from_vars(|_| None, false);
            let runner = runner::spawn(store.clone(), bus.clone(), runs, Arc::clone(&hosts));
            let mut config = WakeConfig::from_vars(|_| None, false);
            set_config(&mut config);
            let mut wakes = Wakes::new(store, bus.clone(), config, hosts, runner);
            wakes.user_home = Some(dir.path().to_owned());
            let (stop, stopped) = watch::channel(false);
            Self {
                dir,
                host,
                bus,
                wakes,
                stop,
                stopped,
            }
        }

        async fn store<T: Send + 'static>(
            &self,
            f: impl FnOnce(&Store) -> Result<T, ao_core::Error> + Send + 'static,
        ) -> T {
            self.wakes.store.run(f).await.unwrap()
        }

        /// An idle session that was last heard 10 s ago, with one answer
        /// Held on a page named after it.
        async fn answered(&self, id: &str) -> AnswerId {
            let (id, dir) = (id.to_owned(), self.dir.path().to_owned());
            self.store(move |s| hold_answer(s, &id, &dir)).await
        }

        /// The session the loop would wake now.
        async fn picks(&mut self) -> Option<SessionId> {
            match self.wakes.pick().await {
                Pick::Due(session, _) => Some(session),
                Pick::Wait(_) => None,
            }
        }

        /// One look, and the wake it asks for.
        async fn step(&mut self) {
            if let Pick::Due(session, command) = self.wakes.pick().await {
                self.wakes.wake(session, *command, &mut self.stopped).await;
            }
        }

        /// The codes sessions were held back with, in order of the alphabet.
        fn codes(&self) -> Vec<&'static str> {
            let mut codes: Vec<_> = self.wakes.logged.keys().map(|(_, code)| *code).collect();
            codes.sort_unstable();
            codes
        }

        /// The sessions the program was run for.
        fn ran(&self) -> Vec<String> {
            let ran = fs::read_to_string(self.dir.path().join("ran")).unwrap_or_default();
            ran.lines().map(str::to_owned).collect()
        }

        /// The sessions due a wake, whatever else holds them back.
        async fn due(&self) -> Vec<String> {
            let hosts = [HostId::parse(HOST).unwrap()];
            let due = self.store(move |s| s.wake_candidates(&hosts)).await;
            due.into_iter().map(|c| c.session.0).collect()
        }
    }

    /// A program in `dir` that notes its first argument in `<dir>/ran`, and
    /// then does `end`.
    fn program(dir: &Path, end: &str) -> PathBuf {
        let path = dir.join("wake-program");
        let ran = dir.join("ran");
        let script = format!("#!/bin/sh\necho \"$1\" >> '{}'\n{end}\n", ran.display());
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn hold_answer(store: &Store, id: &str, dir: &Path) -> Result<AnswerId, ao_core::Error> {
        let (session, host) = (session(id), HostId::parse(HOST)?);
        let heard = now_ms() - 10_000;
        store.record_signal(
            &session,
            &host,
            dir,
            dir,
            Signal::StopIdle,
            false,
            None,
            None,
            None,
            heard,
        )?;
        let page = PageId::parse(id)?;
        let published = store.publish(PublishInput {
            id: page.clone(),
            page_type: PageType::Checks,
            title: "A Page".into(),
            data: json!({}),
            state: None,
            create_only: false,
            unattended_requested: false,
            session,
            folder: dir.to_owned(),
            records_dir: dir.to_owned(),
            host,
        })?;
        let answer = store.submit_answer(SubmitInput {
            page,
            version: published.version,
            kind: AnswerKind::Message,
            client_id: ulid::Ulid::generate().to_string(),
            data: json!({"text": "hello"}),
            anchor: None,
            made_by_person: true,
        })?;
        Ok(answer)
    }

    #[test]
    fn wake_overrides_need_test_hooks() {
        let vars: HashMap<&str, &str> = [
            ("AGENT_OFFICE_WAKE_FOLDER", "/elsewhere"),
            ("AGENT_OFFICE_WAKE_SETTLE_MS", "1"),
            ("AGENT_OFFICE_WAKE_LIMIT_MS", "2"),
            ("AGENT_OFFICE_WAKE_OUT_MS", "3"),
            ("AGENT_OFFICE_WAKE_RECHECK_MS", "4"),
        ]
        .into();
        let get = |k: &str| vars.get(k).map(|v| (*v).to_owned());
        let usual = WakeConfig {
            settle_ms: 3_000,
            limit: Duration::from_secs(20),
            out_ms: 120_000,
            recheck: Duration::from_secs(30),
            folders: None,
        };
        assert_eq!(WakeConfig::from_vars(get, false), usual);
        let given = WakeConfig {
            settle_ms: 1,
            limit: Duration::from_millis(2),
            out_ms: 3,
            recheck: Duration::from_millis(4),
            folders: Some(vec!["/elsewhere".into()]),
        };
        assert_eq!(WakeConfig::from_vars(get, true), given);
        // With test hooks on, the folder is the only one that must be given.
        for empty in [None, Some(String::new())] {
            let config = WakeConfig::from_vars(|k| get(k).and(empty.clone()), true);
            let folders = Some(Vec::new());
            assert_eq!(
                config,
                WakeConfig {
                    folders,
                    ..usual.clone()
                }
            );
        }
    }

    /// The host here has a program of its own, as a real one would.
    #[tokio::test]
    async fn test_hooks_without_wake_folder_run_nothing() {
        let mut rig = Rig::with(
            |_| {},
            |config| *config = WakeConfig::from_vars(|_| None, true),
        )
        .await;
        rig.answered("s1").await;
        rig.step().await;
        assert_eq!(rig.codes(), ["no_program"]);
        assert!(rig.ran().is_empty());
        assert_eq!(rig.due().await, ["s1"], "nothing was recorded");

        // Only the missing name held it back.
        rig.wakes.config.folders = Some(vec![rig.dir.path().to_owned()]);
        rig.step().await;
        assert_eq!(rig.ran(), ["s1"]);
    }

    /// What a wake is given comes from its host alone, so nothing of the
    /// answer or the page can be in it.
    #[tokio::test]
    async fn the_loop_adds_nothing_to_the_hosts_command() {
        let mut rig = Rig::with(|host| host.session_vars = &["SESSION_OF_THE_HOST"], |_| {}).await;
        rig.answered("s1").await;
        let Pick::Due(_, command) = rig.wakes.pick().await else {
            panic!("not picked: {:?}", rig.codes());
        };
        let command = command.as_std();
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["s1"]);
        assert_eq!(command.get_current_dir(), Some(rig.dir.path()));
        // The host here sets none, and its session's is taken away.
        let changed: Vec<_> = command.get_envs().collect();
        assert_eq!(changed, [("SESSION_OF_THE_HOST".as_ref(), None)]);
    }

    #[tokio::test]
    async fn no_wake_once_a_hook_has_claimed() {
        let mut rig = Rig::new().await;
        rig.answered("s1").await;
        let Pick::Due(id, command) = rig.wakes.pick().await else {
            panic!("not picked: {:?}", rig.codes());
        };
        let claimed = rig.store(|s| s.claim(&session("s1"), 8, now_ms())).await;
        assert_eq!(claimed.len(), 1);
        rig.wakes.wake(id, *command, &mut rig.stopped).await;
        assert!(rig.ran().is_empty());

        // Let go of, the answer shows that nothing was recorded.
        let hosts = [HostId::parse(HOST).unwrap()];
        let due = rig
            .store(move |s| {
                s.release(&[(claimed[0].id, claimed[0].token.clone())])?;
                s.wake_candidates(&hosts)
            })
            .await;
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].woken_ms, None);
    }

    #[tokio::test]
    async fn unknown_liveness_never_wakes() {
        let mut rig = Rig::new().await;
        rig.answered("s1").await;
        for (liveness, code) in [
            (Liveness::Closed, "closed"),
            (Liveness::NoRecords, "no_session_records"),
            (Liveness::Unknown, "liveness_unknown"),
            (Liveness::OpenUnknownRecord, "liveness_unknown"),
        ] {
            *rig.host.liveness.lock().unwrap() = liveness;
            rig.wakes.logged.clear();
            rig.step().await;
            assert_eq!(rig.codes(), [code], "{liveness:?}");
        }
        assert!(rig.ran().is_empty());
        *rig.host.liveness.lock().unwrap() = Liveness::Open;
        rig.step().await;
        assert_eq!(rig.ran(), ["s1"]);
    }

    /// Each time a session is found that can't be woken as it is, whatever the
    /// reason, and once each time.
    #[tokio::test]
    async fn each_closing_is_announced_once() {
        /// How many announcements came since the last time it was asked.
        fn told(events: &mut broadcast::Receiver<Envelope>) -> usize {
            let id = session("s1");
            std::iter::from_fn(|| events.try_recv().ok())
                .filter(
                    |e| matches!(&e.event, Event::ListeningChanged { session } if *session == id),
                )
                .count()
        }
        let mut rig = Rig::new().await;
        let mut events = rig.bus.subscribe();
        rig.answered("s1").await;
        for liveness in [
            Liveness::Closed,
            Liveness::NoRecords,
            Liveness::Unknown,
            Liveness::OpenUnknownRecord,
            Liveness::Closed,
        ] {
            *rig.host.liveness.lock().unwrap() = liveness;
            assert_eq!(rig.picks().await, None);
            assert_eq!(told(&mut events), 1, "{liveness:?}");
            assert_eq!(rig.picks().await, None);
            assert_eq!(told(&mut events), 0, "{liveness:?} again");
            // Found open, it may close again.
            *rig.host.liveness.lock().unwrap() = Liveness::Open;
            assert_eq!(rig.picks().await, Some(session("s1")));
            assert_eq!(told(&mut events), 0, "open");
        }

        // So is a reason of the host's own.
        let program = rig.host.program.lock().unwrap().take();
        assert_eq!(rig.picks().await, None);
        assert_eq!(told(&mut events), 1, "refused by its host");
        assert_eq!(rig.picks().await, None);
        assert_eq!(told(&mut events), 0, "refused again");
        *rig.host.program.lock().unwrap() = program;
        assert_eq!(rig.picks().await, Some(session("s1")));

        // Nothing is said of a reason that passes by itself.
        rig.wakes.runner.hold_new_runs();
        assert_eq!(rig.picks().await, None);
        assert_eq!(told(&mut events), 0, "an update");
        rig.wakes.runner.release_new_runs();

        // One that held nothing in between may close again.
        *rig.host.liveness.lock().unwrap() = Liveness::Closed;
        assert_eq!(rig.picks().await, None);
        assert_eq!(told(&mut events), 1);
        rig.store(|s| s.claim(&session("s1"), 8, now_ms())).await;
        assert_eq!(rig.picks().await, None);
        rig.answered("s1").await;
        assert_eq!(rig.picks().await, None);
        assert_eq!(told(&mut events), 1, "a new answer");
    }

    #[tokio::test]
    async fn no_wake_while_an_update_holds_runs() {
        let mut rig = Rig::new().await;
        rig.answered("s1").await;
        rig.wakes.runner.hold_new_runs();
        rig.step().await;
        assert_eq!(rig.codes(), ["update_hold"]);

        // The hold comes once the session is picked: the wake is taken back.
        rig.wakes.runner.release_new_runs();
        let Pick::Due(id, command) = rig.wakes.pick().await else {
            panic!("not picked: {:?}", rig.codes());
        };
        rig.wakes.runner.hold_new_runs();
        rig.wakes.wake(id, *command, &mut rig.stopped).await;
        assert!(rig.ran().is_empty());
        assert_eq!(rig.due().await, ["s1"]);

        rig.wakes.runner.release_new_runs();
        rig.step().await;
        assert_eq!(rig.ran(), ["s1"]);
    }

    #[test]
    fn stuck_since_needs_an_idle_turn_and_two_minutes() {
        let owner = |turn, run_open, waiting_since_ms| OwnerStatus {
            label: "a".into(),
            turn,
            last_hook_ms: Some(0),
            run_open,
            open_label: None,
            not_listening_since_ms: None,
            host: None,
            records_dir: None,
            interrupted: false,
            waiting_since_ms,
        };
        let now = 10 * MINUTE;
        let two_ago = now - 2 * MINUTE;
        for (turn, run_open, waiting, want) in [
            (Turn::Idle, false, Some(two_ago), Some(two_ago)),
            (Turn::Idle, false, Some(MINUTE), Some(MINUTE)),
            (Turn::Idle, false, Some(two_ago + 1), None),
            (Turn::Idle, false, Some(now + MINUTE), None),
            (Turn::Idle, false, None, None),
            (Turn::Busy, false, Some(MINUTE), None),
            (Turn::Idle, true, Some(MINUTE), None),
        ] {
            let owner = owner(turn, run_open, waiting);
            assert_eq!(stuck_since(&owner, OUT_MS, now), want, "{owner:?}");
        }
    }

    #[tokio::test]
    async fn settling_survives_a_small_step_of_the_clock() {
        let now = 1_000_000;
        let left = |last| settling(last, SETTLE_MS, now).map(|left| left.as_millis());
        assert_eq!(left(now), Some(3_000));
        assert_eq!(left(now - 2_999), Some(1));
        assert_eq!(left(now - 3_000), None);
        // The clock stepped back by 1 s, and by an hour.
        assert_eq!(left(now + 1_000), Some(4_000));
        assert_eq!(left(now + 60 * MINUTE), None);

        // The loop looks again as soon as the time is over.
        let mut rig = Rig::new().await;
        rig.answered("s1").await;
        let dir = rig.dir.path().to_owned();
        rig.store(move |s| {
            let host = HostId::parse(HOST)?;
            let (id, now) = (session("s1"), now_ms());
            let stop = Signal::StopIdle;
            s.record_signal(&id, &host, &dir, &dir, stop, false, None, None, None, now)
        })
        .await;
        let Pick::Wait(Some(again)) = rig.wakes.pick().await else {
            panic!("not held back");
        };
        assert_eq!(rig.codes(), ["settle"]);
        assert!(again <= Instant::now() + Duration::from_millis(3_000));
    }

    /// The timer runs while an answer is Held, for a session no event led to
    /// and one mid-turn alike, and not otherwise.
    #[tokio::test]
    async fn the_timer_runs_only_while_an_answer_is_held() {
        let mut rig = Rig::new().await;
        let again = async |rig: &mut Rig| match rig.wakes.pick().await {
            Pick::Wait(again) => again,
            Pick::Due(session, _) => panic!("{session} was picked"),
        };
        assert_eq!(again(&mut rig).await, None);

        rig.answered("s1").await;
        let dir = rig.dir.path().to_owned();
        rig.store(move |s| {
            let host = HostId::parse(HOST)?;
            let (id, now) = (session("s1"), now_ms());
            let step = Signal::Step;
            s.record_signal(&id, &host, &dir, &dir, step, false, None, None, None, now)
        })
        .await;
        let at = again(&mut rig).await.expect("a timer");
        let left = at - Instant::now();
        assert!(left <= Duration::from_secs(30) && left > Duration::from_secs(20));
        assert!(rig.codes().is_empty(), "a busy session is no candidate");

        rig.store(|s| s.claim(&session("s1"), 8, now_ms())).await;
        assert_eq!(again(&mut rig).await, None);
    }

    #[tokio::test]
    async fn a_failed_wake_waits_before_the_next_try() {
        let mut rig = Rig::new().await;
        program(rig.dir.path(), "exit 1");
        rig.answered("s1").await;
        rig.step().await;
        assert_eq!(rig.ran(), ["s1"]);
        assert_eq!(rig.due().await, ["s1"], "it was taken back");
        // Neither an event nor another session's answer brings it forward.
        rig.answered("s2").await;
        assert_eq!(rig.picks().await, Some(session("s2")));
        rig.step().await;
        assert_eq!(rig.ran(), ["s1", "s2"]);
        assert_eq!(rig.picks().await, None);

        // The third try is the last, and its marks stay.
        for tries in 2..=3 {
            let failed = rig.wakes.failed.get_mut(&session("s1")).unwrap();
            assert_eq!(failed.tries, tries - 1);
            failed.again = Instant::now();
            rig.step().await;
        }
        assert_eq!(rig.ran(), ["s1", "s2", "s1", "s1"]);
        assert_eq!(rig.due().await, ["s2"]);
    }

    /// Nobody can tell how far a command got that a signal ended.
    #[tokio::test]
    async fn a_wake_ended_by_a_signal_counts_as_sent() {
        let mut rig = Rig::new().await;
        program(rig.dir.path(), "kill -9 $$");
        rig.answered("s1").await;
        rig.step().await;
        assert_eq!(rig.ran(), ["s1"]);
        assert!(rig.due().await.is_empty());
        assert!(rig.wakes.failed.is_empty());
    }

    /// The stop comes while the loop asks the host, just before it would
    /// record the wake.
    #[tokio::test]
    async fn a_stop_begins_no_wake() {
        let (stop, stopped) = watch::channel(false);
        let on_liveness = Box::new(move || {
            stop.send(true).unwrap();
        });
        let rig = Rig::with(|host| host.on_liveness = Some(on_liveness), |_| {}).await;
        rig.answered("s1").await;
        let (store, dir) = (rig.wakes.store.clone(), rig.dir);
        let run = rig.wakes.run(rig.bus.subscribe(), stopped.clone());
        tokio::time::timeout(Duration::from_secs(20), run)
            .await
            .expect("the loop ends");
        assert!(*stopped.borrow(), "the host was never asked");
        assert!(!dir.path().join("ran").exists());
        let hosts = [HostId::parse(HOST).unwrap()];
        let due = store.run(move |s| s.wake_candidates(&hosts)).await.unwrap();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].woken_ms, None, "nothing was recorded");
    }

    #[tokio::test]
    async fn a_stop_takes_back_a_wake_not_started() {
        let mut rig = Rig::new().await;
        rig.answered("s1").await;
        let Pick::Due(id, command) = rig.wakes.pick().await else {
            panic!("not picked: {:?}", rig.codes());
        };
        rig.stop.send(true).unwrap();
        rig.wakes.wake(id, *command, &mut rig.stopped).await;
        assert!(rig.ran().is_empty());
        let hosts = [HostId::parse(HOST).unwrap()];
        let due = rig.store(move |s| s.wake_candidates(&hosts)).await;
        assert_eq!(due.len(), 1, "it is due again");
        assert_eq!(due[0].woken_ms, None);
    }

    #[test]
    fn only_a_held_answer_and_an_ended_turn_call_for_a_look() {
        let id = session("s1");
        let page = PageId::parse("p1").unwrap();
        let answer = |status| Event::AnswerChanged {
            answer: AnswerId(ulid::Ulid::generate()),
            page: page.clone(),
            session: id.clone(),
            status,
        };
        let turn = |turn| Event::SessionChanged {
            session: id.clone(),
            turn,
        };
        for event in [answer(AnswerStatus::Held), turn(Turn::Idle), Event::Resync] {
            assert!(calls_for_a_look(&event), "{event:?}");
        }
        for event in [
            answer(AnswerStatus::Claimed),
            answer(AnswerStatus::Taken),
            turn(Turn::Busy),
            Event::ListeningChanged {
                session: id.clone(),
            },
            Event::UpdateChanged,
        ] {
            assert!(!calls_for_a_look(&event), "{event:?}");
        }
    }
}
