//! The single-instance lock on `<home>/service.lock`.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
#[cfg(target_os = "macos")]
use std::os::unix::io::AsRawFd;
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

/// Whether a service holds the lock: asks with `fcntl(F_GETLK)` whether a
/// write lock over the whole of `service.lock` would conflict with one
/// already held. On macOS, F_GETLK also reports `flock` locks such as the
/// service's (on Linux the two kinds are separate, so this check would not
/// see it). Nothing is locked, so a service starting at the same moment is
/// never refused. A missing lock file means no service has started on this
/// home; the check never creates the file.
#[cfg(target_os = "macos")]
pub fn is_held(path: &Path) -> std::io::Result<bool> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    // SAFETY: `flock` is plain data, for which all zeroes is a valid value.
    let mut probe: libc::flock = unsafe { std::mem::zeroed() };
    probe.l_type = libc::F_WRLCK as libc::c_short;
    probe.l_whence = libc::SEEK_SET as libc::c_short;
    probe.l_start = 0;
    probe.l_len = 0; // to the end of the file, however long
    // SAFETY: the descriptor is open for the call, and `probe` is a valid
    // `flock` that F_GETLK reads and overwrites.
    let rc = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &mut probe) };
    if rc == -1 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(probe.l_type != libc::F_UNLCK as libc::c_short)
}

/// The same on Linux, where `F_GETLK` doesn't see `flock` locks: tries a
/// shared lock and lets it go at once. A service starting in that instant
/// would be refused, which the check above never does; only the tests run
/// here, and they can live with it.
#[cfg(not(target_os = "macos"))]
pub fn is_held(path: &Path) -> std::io::Result<bool> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    Ok(!FileExt::try_lock_shared(&file)?)
}
