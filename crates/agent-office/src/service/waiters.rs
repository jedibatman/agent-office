//! Connected waits: how many `/events?session=` subscribers each session
//! has right now. Kept only in memory, so a restart starts every count at
//! zero, and a `wait` that reconnects counts again.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// The count of connected waits per session id. Cheap to clone.
#[derive(Clone, Default)]
pub struct Waiters {
    counts: Arc<Mutex<HashMap<String, usize>>>,
}

impl Waiters {
    /// Counts one more wait for `session` until the returned guard drops.
    pub fn join(&self, session: &str) -> WaitGuard {
        *self.lock().entry(session.to_owned()).or_insert(0) += 1;
        WaitGuard {
            waiters: self.clone(),
            session: session.to_owned(),
        }
    }

    /// How many waits for `session` are connected.
    pub fn count(&self, session: &str) -> usize {
        self.lock().get(session).copied().unwrap_or(0)
    }

    /// The map, even if a thread panicked while holding it: every change
    /// to it is a single step, so it is never left half-made.
    fn lock(&self) -> MutexGuard<'_, HashMap<String, usize>> {
        self.counts.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// One connected wait. Dropping it takes the wait off the count, and
/// removes the session's entry when the count reaches zero.
pub struct WaitGuard {
    waiters: Waiters,
    session: String,
}

impl Drop for WaitGuard {
    fn drop(&mut self) {
        let mut counts = self.waiters.lock();
        if let Some(n) = counts.get_mut(&self.session) {
            *n -= 1;
            if *n == 0 {
                counts.remove(&self.session);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_each_guard_and_removes_the_key_at_zero() {
        let waiters = Waiters::default();
        let a1 = waiters.join("a");
        let a2 = waiters.join("a");
        let b = waiters.join("b");
        assert_eq!(waiters.count("a"), 2);
        assert_eq!(waiters.count("b"), 1);
        assert_eq!(waiters.count("c"), 0);
        drop(a1);
        assert_eq!(waiters.count("a"), 1);
        drop(a2);
        assert_eq!(waiters.count("a"), 0);
        assert!(!waiters.lock().contains_key("a"));
        drop(b);
        assert!(waiters.lock().is_empty());
    }
}
