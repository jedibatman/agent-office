//! Change events and their positions.
//!
//! Every committed change is announced as an [`Event`] wrapped in an
//! [`Envelope`] that carries its position: the `boot` id of this store
//! instance and a `seq` that counts up from 1. A client subscribes first,
//! then reads a snapshot (which carries the position it was read at), and
//! applies only events with a higher `seq`. A new `boot`, or a [`Event::Resync`],
//! means the client reads a fresh snapshot.
//!
//! [`Event::ListeningChanged`] alone follows no commit: whether anything
//! brings a session its answers is for the service to say, and never stored.
//! It is sent after that has changed, and takes its `seq` like any other.

use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::model::{AnswerId, AnswerStatus, PageId, ReplyId, SessionId};
use crate::sessions::Turn;

/// How many envelopes a subscriber may fall behind before it lags.
pub const EVENT_BUFFER: usize = 1024;

/// What changed. On the wire: `{"type": "page_changed", ...}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// A page was published, or its state was patched.
    PageChanged {
        page: PageId,
        version: u32,
        revision: u64,
        session: SessionId,
    },
    /// An answer's status changed, or it moved to a new session at take-over.
    /// `session` is the page's owner when the change committed.
    AnswerChanged {
        answer: AnswerId,
        page: PageId,
        session: SessionId,
        status: AnswerStatus,
    },
    /// A page was deleted. `version` is its last version and `session` the
    /// session that owned it. Answers removed with it send no event.
    PageDeleted {
        page: PageId,
        version: u32,
        session: SessionId,
    },
    /// An unattended run of `session` opened or closed. `run` is its id.
    RunChanged {
        session: SessionId,
        run: String,
        open: bool,
    },
    /// The unattended setting was turned on or off.
    SettingChanged { unattended: bool },
    /// Keep Questions on Pages was turned on or off.
    AskOnPagesChanged { on: bool },
    /// A lifecycle signal changed the session's turn, its agent host or its
    /// host reference, or refreshed a long busy turn. `turn` is the turn
    /// after the signal.
    SessionChanged { session: SessionId, turn: Turn },
    /// A person pinned or unpinned the page.
    PagePinned { page: PageId, pinned: bool },
    /// An agent replied on the page. `thread` is the thread's first entry
    /// and `session` the page's owner. A resend that returns an existing
    /// reply sends none, nor do replies removed with a deleted page.
    ReplyAdded {
        reply: ReplyId,
        page: PageId,
        thread: AnswerId,
        session: SessionId,
    },
    /// The update setting or the update state changed. It carries nothing:
    /// a client reads the update state again.
    UpdateChanged,
    /// Whether anything brings the session its answers may have changed: its
    /// first wait connected, its last one disconnected, or the service, which
    /// wakes it, held its wake back for a reason that doesn't pass by itself
    /// or found an answer stuck. It doesn't say which: a client reads the
    /// owner status again. Nothing is stored for it, so it follows no commit.
    ListeningChanged { session: SessionId },
    /// Sent only to a subscriber that fell behind: read a fresh snapshot.
    Resync,
}

/// An event and its position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    pub boot: ulid::Ulid,
    pub seq: u64,
    pub event: Event,
}

/// The broadcast side of the events. Cloning it shares the same channel and
/// position, so a clone can subscribe or read the position from any thread.
#[derive(Clone)]
pub struct EventBus {
    inner: Arc<Inner>,
}

struct Inner {
    boot: ulid::Ulid,
    /// The last `seq` sent. Held while sending, so the position and the
    /// channel never disagree.
    seq: Mutex<u64>,
    sender: broadcast::Sender<Envelope>,
}

impl EventBus {
    /// A bus with a fresh `boot` id and no events sent yet.
    pub(crate) fn new() -> Self {
        let (sender, _) = broadcast::channel(EVENT_BUFFER);
        Self {
            inner: Arc::new(Inner {
                boot: ulid::Ulid::generate(),
                seq: Mutex::new(0),
                sender,
            }),
        }
    }

    /// A receiver for every envelope sent from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Envelope> {
        self.inner.sender.subscribe()
    }

    /// The `boot` id and the `seq` of the last envelope sent (0 before any).
    pub fn position(&self) -> (ulid::Ulid, u64) {
        (self.inner.boot, *self.lock_seq())
    }

    /// The envelope to hand a subscriber that lagged, in place of what it
    /// missed. It carries the current position and uses up no `seq`.
    pub fn resync(&self) -> Envelope {
        let (boot, seq) = self.position();
        Envelope {
            boot,
            seq,
            event: Event::Resync,
        }
    }

    /// Sends [`Event::ListeningChanged`] for `session`: the only event sent
    /// from outside a store call. Call it after the change, so whoever reads
    /// on the event sees it.
    pub fn listening_changed(&self, session: SessionId) {
        self.send_all(vec![Event::ListeningChanged { session }]);
    }

    /// Numbers and sends `events` in order. Each takes the next `seq`
    /// whether or not anyone is subscribed.
    pub(crate) fn send_all(&self, events: Vec<Event>) {
        if events.is_empty() {
            return;
        }
        let mut seq = self.lock_seq();
        for event in events {
            *seq += 1;
            // An error only means no one is subscribed right now.
            let _ = self.inner.sender.send(Envelope {
                boot: self.inner.boot,
                seq: *seq,
                event,
            });
        }
    }

    fn lock_seq(&self) -> std::sync::MutexGuard<'_, u64> {
        // The counter is a plain number, always valid, so a panic elsewhere
        // while it was held leaves nothing to repair.
        self.inner
            .seq
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
