//! Where the service keeps its files, and owner-only atomic writes.
//!
//! Everything lives in one home folder (mode 0700): the database, the lock,
//! the socket, the per-start socket token and `service.json`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use ao_core::Error;
use serde::{Deserialize, Serialize};

/// The longest socket path macOS accepts, not counting the terminator.
pub const SOCKET_PATH_MAX: usize = 103;

const SOCKET_NAME: &str = "agent-office.sock";

/// The home folder: `AGENT_OFFICE_HOME`, else
/// `~/Library/Application Support/agent-office`. A relative
/// `AGENT_OFFICE_HOME` is refused, since the service, the CLI and launchd
/// may each run from a different directory.
pub fn home() -> Result<PathBuf, Error> {
    if let Some(home) = std::env::var_os("AGENT_OFFICE_HOME").filter(|h| !h.is_empty()) {
        let home = PathBuf::from(home);
        if home.is_relative() {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "AGENT_OFFICE_HOME must be an absolute path, not {}",
                    home.display()
                ),
            )));
        }
        return Ok(home);
    }
    Ok(user_home()?.join("Library/Application Support/agent-office"))
}

/// The user's own home folder, from `HOME`.
pub fn user_home() -> Result<PathBuf, Error> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| Error::Io(std::io::Error::other("HOME is not set")))
}

/// The socket path, refused with `SocketPathTooLong` when it is longer than
/// macOS allows.
pub fn socket_path(home: &Path) -> Result<PathBuf, Error> {
    let path = home.join(SOCKET_NAME);
    let len = path.as_os_str().len();
    if len > SOCKET_PATH_MAX {
        return Err(Error::SocketPathTooLong {
            len,
            max: SOCKET_PATH_MAX,
        });
    }
    Ok(path)
}

pub fn db_path(home: &Path) -> PathBuf {
    home.join("agent-office.sqlite")
}

pub fn lock_path(home: &Path) -> PathBuf {
    home.join("service.lock")
}

pub fn token_path(home: &Path) -> PathBuf {
    home.join("socket-token")
}

pub fn service_json_path(home: &Path) -> PathBuf {
    home.join("service.json")
}

/// What `service.json` holds: the port actually bound and the pid (for
/// display only; liveness comes from the lock).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceInfo {
    pub port: u16,
    pub pid: u32,
}

/// Writes `bytes` to `path` with mode 0600: to a temp file in the same
/// folder first, then renamed into place, so a reader never sees a partial
/// file.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic(path, bytes, 0o600)
}

/// Writes `bytes` to `path` with `mode`, through a temp file in the same
/// folder that is renamed into place.
pub fn write_atomic(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    let name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("path has no file name"))?;
    let tmp = path.with_file_name(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let _ = fs::remove_file(&tmp);
    let written = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&tmp)?;
        // The mode given to open is narrowed by the umask; set it exactly.
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// Makes `a` and `b` trade places in one step (`renamex_np` with
/// `RENAME_SWAP`): both must exist, on the same volume.
#[cfg(target_os = "macos")]
pub fn rename_swap(a: &Path, b: &Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| {
        CString::new(p.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path holds a NUL"))
    };
    let (a, b) = (c(a)?, c(b)?);
    // SAFETY: both are valid NUL-terminated paths for the call.
    let rc = unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// No atomic swap here: moves `b` aside, then `a` in, then the old `b` to
/// `a`.
#[cfg(not(target_os = "macos"))]
pub fn rename_swap(a: &Path, b: &Path) -> io::Result<()> {
    let aside = b.with_extension("old");
    fs::rename(b, &aside)?;
    fs::rename(a, b)?;
    fs::rename(&aside, a)
}
