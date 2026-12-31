//! Connected waits: how many `/events?session=` subscribers each session
//! has right now, and since when a session has had none. Kept only in
//! memory, so a restart starts every count at zero, and a `wait` that
//! reconnects counts again.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use ao_core::EventBus;
use ao_core::model::{OwnerStatus, SessionId};

use super::store_thread::now_ms;

/// The connected waits per session id. Cheap to clone.
#[derive(Clone)]
pub struct Waiters {
    /// When the service started: since when a session that has had no wait
    /// yet counts as having none.
    started_ms: i64,
    /// An entry per session that has had a wait since the start.
    sessions: Arc<Mutex<HashMap<String, Waits>>>,
}

/// One session's connected waits.
struct Waits {
    count: usize,
    /// When the last one disconnected. Only means something at a count of
    /// zero.
    ended_ms: i64,
}

impl Waiters {
    /// No waits yet, in a service that started at `started_ms`.
    pub fn new(started_ms: i64) -> Self {
        Self {
            started_ms,
            sessions: Arc::default(),
        }
    }

    /// Counts one more wait for `session` until the returned guard drops.
    /// The first one, and the guard that ends the last one, send
    /// `ListeningChanged` on `bus` once the count has changed.
    pub fn join(&self, session: &SessionId, bus: &EventBus) -> WaitGuard {
        let first = {
            let mut sessions = self.lock();
            let waits = sessions.entry(session.0.clone()).or_insert(Waits {
                count: 0,
                ended_ms: self.started_ms,
            });
            waits.count += 1;
            waits.count == 1
        };
        // The lock is released: whoever reads on the event can count.
        if first {
            bus.listening_changed(session.clone());
        }
        WaitGuard {
            waiters: self.clone(),
            session: session.clone(),
            bus: bus.clone(),
        }
    }

    /// How many waits for `session` are connected.
    pub fn count(&self, session: &str) -> usize {
        self.lock().get(session).map_or(0, |w| w.count)
    }

    /// Since when no wait for `session` has been connected: the moment its
    /// last one ended, or the service's start if it has had none since.
    /// `None` while one is connected.
    pub fn not_listening_since(&self, session: &str) -> Option<i64> {
        match self.lock().get(session) {
            None => Some(self.started_ms),
            Some(waits) => (waits.count == 0).then_some(waits.ended_ms),
        }
    }

    /// Puts [`not_listening_since`](Self::not_listening_since) in
    /// `session`'s owner status. Every reply that carries an owner status
    /// calls this after its store call, so the count is read after the
    /// reply's position and no `ListeningChanged` is missed.
    pub fn fill(&self, session: &SessionId, owner: &mut OwnerStatus) {
        owner.not_listening_since_ms = self.not_listening_since(session.as_str());
    }

    /// The map, even if a thread panicked while holding it: nothing that
    /// changes it can panic halfway, so it is never left half-made.
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Waits>> {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// One connected wait. Dropping it takes the wait off the count; the last
/// one also leaves the time it ended.
pub struct WaitGuard {
    waiters: Waiters,
    session: SessionId,
    bus: EventBus,
}

impl Drop for WaitGuard {
    fn drop(&mut self) {
        let last = {
            let mut sessions = self.waiters.lock();
            let Some(waits) = sessions.get_mut(self.session.as_str()) else {
                return;
            };
            waits.count -= 1;
            if waits.count == 0 {
                waits.ended_ms = now_ms();
            }
            waits.count == 0
        };
        // As in `join`, sent once the lock is released.
        if last {
            self.bus.listening_changed(self.session.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::{Context, Poll, Wake};
    use std::thread;
    use std::time::Duration;

    use ao_core::Store;

    use super::*;

    const STARTED: i64 = 1_000;

    /// A bus of its own; the store it came from isn't needed.
    fn bus() -> EventBus {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("db.sqlite")).unwrap();
        store.bus().clone()
    }

    fn sid(s: &str) -> SessionId {
        SessionId(s.into())
    }

    #[test]
    fn counts_each_guard() {
        let bus = bus();
        let waiters = Waiters::new(STARTED);
        let a1 = waiters.join(&sid("a"), &bus);
        let a2 = waiters.join(&sid("a"), &bus);
        let b = waiters.join(&sid("b"), &bus);
        assert_eq!(waiters.count("a"), 2);
        assert_eq!(waiters.count("b"), 1);
        assert_eq!(waiters.count("c"), 0);
        drop(a1);
        assert_eq!(waiters.count("a"), 1);
        drop(a2);
        assert_eq!(waiters.count("a"), 0);
        assert_eq!(waiters.count("b"), 1);
        drop(b);
        assert_eq!(waiters.count("b"), 0);
    }

    /// Notes session `a`'s count the moment it is woken, or `None` if the
    /// map is locked then. The bus wakes a subscriber from inside the send,
    /// so this sees what holds while the event goes out.
    struct CountAtSend {
        waiters: Waiters,
        seen: Mutex<Vec<Option<usize>>>,
    }

    impl Wake for CountAtSend {
        fn wake(self: Arc<Self>) {
            let sessions = self.waiters.sessions.try_lock().ok();
            let count = sessions.map(|s| s.get("a").map_or(0, |w| w.count));
            self.seen.lock().unwrap().push(count);
        }
    }

    #[test]
    fn event_follows_the_count_and_the_lock() {
        let bus = bus();
        let waiters = Waiters::new(STARTED);
        let at_send = Arc::new(CountAtSend {
            waiters: waiters.clone(),
            seen: Mutex::default(),
        });
        let waker = at_send.clone().into();
        let mut cx = Context::from_waker(&waker);
        let mut rx = bus.subscribe();
        let mut guard = None;
        for connect in [true, false] {
            let mut next = pin!(rx.recv());
            assert!(next.as_mut().poll(&mut cx).is_pending());
            guard = connect.then(|| waiters.join(&sid("a"), &bus));
            assert!(matches!(next.as_mut().poll(&mut cx), Poll::Ready(Ok(_))));
        }
        assert!(guard.is_none());
        assert_eq!(*at_send.seen.lock().unwrap(), [Some(1), Some(0)]);
    }

    #[test]
    fn not_listening_since_is_last_drop_or_start() {
        let bus = bus();
        let waiters = Waiters::new(STARTED);
        let _b = waiters.join(&sid("b"), &bus);
        let c1 = waiters.join(&sid("c"), &bus);
        let c2 = waiters.join(&sid("c"), &bus);
        drop(c1);
        assert_eq!(waiters.not_listening_since("c"), None);
        // So the time of the first drop can't pass for the second's.
        thread::sleep(Duration::from_millis(5));
        let before = now_ms();
        drop(c2);
        let after = now_ms();

        assert_eq!(waiters.not_listening_since("a"), Some(STARTED));
        assert_eq!(waiters.not_listening_since("b"), None);
        let since = waiters.not_listening_since("c").unwrap();
        assert!((before..=after).contains(&since), "{since}");

        // A new wait clears it, and `fill` puts what is known in the field.
        let _c3 = waiters.join(&sid("c"), &bus);
        let mut owner = OwnerStatus {
            label: "project".into(),
            turn: ao_core::Turn::Idle,
            last_hook_ms: None,
            run_open: false,
            open_label: None,
            not_listening_since_ms: None,
            host: None,
            records_dir: None,
            interrupted: false,
            waiting_since_ms: None,
        };
        waiters.fill(&sid("a"), &mut owner);
        assert_eq!(owner.not_listening_since_ms, Some(STARTED));
        waiters.fill(&sid("c"), &mut owner);
        assert_eq!(owner.not_listening_since_ms, None);
    }
}
