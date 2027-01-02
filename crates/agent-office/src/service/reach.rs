//! Whether anything brings a session its answers, in one place for every
//! host: a `wait` its agent keeps connected, or the service waking it. This
//! is the only code besides [`waiters`](super::waiters) that reads the wait
//! counts; what they mean is the session's host's to say.

use std::path::PathBuf;
use std::sync::Arc;

use ao_core::model::{HostId, OwnerStatus, SessionId};

use super::store_thread::now_ms;
use super::waiters::Waiters;
use super::waker::stuck_since;
use crate::host::{Hosts, ReachFacts, WakeBy};

/// Answers it for a session. Cheap to clone.
#[derive(Clone)]
pub struct Reach {
    waiters: Waiters,
    hosts: Arc<Hosts>,
    user_home: Option<PathBuf>,
    /// How long an answer waits before it counts as stuck.
    out_ms: i64,
}

impl Reach {
    pub fn new(
        waiters: Waiters,
        hosts: Arc<Hosts>,
        user_home: Option<PathBuf>,
        out_ms: i64,
    ) -> Self {
        Self {
            waiters,
            hosts,
            user_home,
            out_ms,
        }
    }

    /// Puts since when nothing can reach `session` in its owner status, as
    /// its host sees it; for a host this service doesn't have, since when it
    /// has had no wait. Every reply that carries an owner status calls this
    /// after its store call, so the waits are counted after the reply's
    /// position and no `ListeningChanged` is missed. It may open a file.
    pub fn fill(&self, session: &SessionId, owner: &mut OwnerStatus) {
        let no_wait_since_ms = self.waiters.not_listening_since(session.as_str());
        let host = owner.host.as_ref().and_then(|id| self.hosts.get(id));
        owner.not_listening_since_ms = match host {
            None => no_wait_since_ms,
            Some(host) => host.unreachable_since(&ReachFacts {
                session,
                records_dir: owner.records_dir.as_deref(),
                home: self.user_home.as_deref(),
                no_wait_since_ms,
                last_hook_ms: owner.last_hook_ms,
                interrupted: owner.interrupted,
                stuck_since_ms: stuck_since(owner, self.out_ms, now_ms()),
                started_ms: self.waiters.started_ms(),
            }),
        };
    }

    /// Whether a wait for the session is connected.
    pub fn has_wait(&self, session: &SessionId) -> bool {
        self.waiters.count(session.as_str()) > 0
    }

    /// Whether the session needs a wait and has none. One of a host whose
    /// sessions the service wakes needs none.
    pub fn lacks_a_wait(&self, session: &SessionId, host: Option<&HostId>) -> bool {
        let host = host.and_then(|id| self.hosts.get(id));
        host.is_none_or(|host| host.woken_by() == WakeBy::Agent) && !self.has_wait(session)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ao_core::sessions::Turn;
    use ao_core::{EventBus, Store};

    use super::*;
    use crate::host::fake::FakeHost;

    const STARTED: i64 = 1_000;
    const OUT: i64 = 120_000;

    fn bus() -> EventBus {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("db.sqlite")).unwrap();
        store.bus().clone()
    }

    fn session(id: &str) -> SessionId {
        SessionId(id.into())
    }

    /// An idle session of `host` whose answer has been stuck for a while.
    fn owner(host: Option<&str>) -> OwnerStatus {
        OwnerStatus {
            label: "project".into(),
            turn: Turn::Idle,
            last_hook_ms: Some(7_000),
            run_open: false,
            open_label: None,
            not_listening_since_ms: None,
            host: host.map(|id| HostId::parse(id).unwrap()),
            records_dir: Some(PathBuf::from("/work/records")),
            interrupted: true,
            waiting_since_ms: Some(8_000),
        }
    }

    /// Two hosts are asked with the same facts, and each one's own answer is
    /// what goes out. A session with no host, or one this service doesn't
    /// have, goes by its waits.
    #[test]
    fn each_host_answers_for_its_own_sessions() {
        let waiters = Waiters::new(STARTED);
        let mut by_wait = FakeHost::new("by-wait");
        by_wait.unreachable_since = |facts| facts.no_wait_since_ms;
        let mut by_facts = FakeHost::new("by-facts");
        by_facts.unreachable_since = |facts| {
            assert_eq!(facts.session.as_str(), "s1");
            assert_eq!(facts.records_dir, Some(Path::new("/work/records")));
            assert_eq!(facts.home, Some(Path::new("/home/owner")));
            assert_eq!(facts.last_hook_ms, Some(7_000));
            assert!(facts.interrupted);
            assert_eq!(facts.started_ms, STARTED);
            facts.stuck_since_ms
        };
        let hosts = Hosts::of(vec![Arc::new(by_wait), Arc::new(by_facts)]);
        let reach = Reach::new(waiters.clone(), hosts, Some("/home/owner".into()), OUT);
        let id = session("s1");
        let since = |host| {
            let mut owner = owner(host);
            reach.fill(&id, &mut owner);
            owner.not_listening_since_ms
        };
        assert_eq!(since(Some("by-wait")), Some(STARTED));
        assert_eq!(since(Some("by-facts")), Some(8_000));
        assert_eq!(since(Some("gone")), Some(STARTED));
        assert_eq!(since(None), Some(STARTED));

        let _wait = waiters.join(&id, &bus());
        assert_eq!(since(Some("by-wait")), None);
        assert_eq!(since(Some("by-facts")), Some(8_000));
        assert_eq!(since(Some("gone")), None);
        assert_eq!(since(None), None);

        // An answer that came just now isn't stuck yet.
        let mut fresh = owner(Some("by-facts"));
        fresh.waiting_since_ms = Some(now_ms());
        reach.fill(&id, &mut fresh);
        assert_eq!(fresh.not_listening_since_ms, None);
    }

    #[test]
    fn only_a_session_that_wakes_itself_lacks_a_wait() {
        let waiters = Waiters::new(STARTED);
        let mut woken = FakeHost::new("woken");
        woken.woken_by = WakeBy::Service;
        let hosts = Hosts::of(vec![Arc::new(FakeHost::new("own-wait")), Arc::new(woken)]);
        let reach = Reach::new(waiters.clone(), hosts, Some("/home/owner".into()), OUT);
        let id = session("s1");
        let lacks = |host: Option<&str>| {
            let host = host.map(|id| HostId::parse(id).unwrap());
            reach.lacks_a_wait(&id, host.as_ref())
        };
        assert!(!reach.has_wait(&id));
        assert!(lacks(Some("own-wait")) && lacks(Some("gone")) && lacks(None));
        assert!(!lacks(Some("woken")));
        let _wait = waiters.join(&id, &bus());
        assert!(reach.has_wait(&id));
        assert!(!lacks(Some("own-wait")) && !lacks(Some("gone")) && !lacks(None));
    }
}
