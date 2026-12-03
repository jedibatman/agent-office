//! The single-instance lock on `<home>/service.lock`.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use ao_core::Error;
use fs4::fs_std::FileExt;

/// Holds the exclusive lock until dropped. The operating system releases it
/// when the process exits, however it exits.
pub struct ServiceLock {
    _file: File,
}

/// Takes the lock without waiting, or fails with `AlreadyRunning` when
/// another service holds it.
pub fn acquire(path: &Path) -> Result<ServiceLock, Error> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)?;
    if FileExt::try_lock_exclusive(&file)? {
        Ok(ServiceLock { _file: file })
    } else {
        Err(Error::AlreadyRunning)
    }
}

/// Whether a service holds the lock: a non-blocking shared try-lock on
/// `service.lock` fails while the service holds it exclusively. A missing
/// lock file means no service has started on this home. The probe never
/// creates the file and lets go at once.
pub fn is_held(path: &Path) -> std::io::Result<bool> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    Ok(!FileExt::try_lock_shared(&file)?)
}
