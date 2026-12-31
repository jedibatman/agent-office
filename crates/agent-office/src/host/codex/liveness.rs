//! Whether a Codex session is open, read from the lock its writer holds.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use ao_core::model::SessionId;

use crate::host::Liveness;
use crate::service::lock::is_held;

/// Whether a process has the session open. Every Codex process that writes a
/// session holds a lock on `<records_dir>/thread-writer-locks/<session>.lock`
/// while it does. No such folder gives [`Liveness::NoRecords`], and an error
/// [`Liveness::Unknown`]. The check creates, changes and locks nothing there.
pub fn session_liveness(records_dir: &Path, session: &SessionId) -> Liveness {
    let locks = records_dir.join("thread-writer-locks");
    match fs::metadata(&locks) {
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Liveness::NoRecords,
        Err(_) => return Liveness::Unknown,
    }
    match is_held(&locks.join(format!("{session}.lock"))) {
        Ok(true) => Liveness::Open,
        Ok(false) => Liveness::Closed,
        Err(_) => Liveness::Unknown,
    }
}
