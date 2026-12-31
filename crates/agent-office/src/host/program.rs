//! Where a host's own program is looked for, and the `PATH` it is started
//! with. The service runs under launchd, whose `PATH` is short, so both go by
//! the `PATH` the session's hooks reported.

use std::path::{Path, PathBuf};

use crate::service::process::is_executable;

/// Folders searched after the session's `PATH`; the first is under the
/// user's home.
const FALLBACK_HOME_DIR: &str = ".local/bin";
const FALLBACK_DIRS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
/// launchd's default `PATH`, after the fallback folders when the session
/// reported none.
const LAUNCHD_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// The folders searched after the session's `PATH`.
fn fallback_dirs(home: Option<&Path>) -> Vec<PathBuf> {
    home.map(|h| h.join(FALLBACK_HOME_DIR))
        .into_iter()
        .chain(FALLBACK_DIRS.iter().map(PathBuf::from))
        .collect()
}

/// The first `name` that is an executable file in `path_env`'s folders
/// (absolute ones only), else in the fallback folders.
pub fn find(name: &str, path_env: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
    path_env
        .into_iter()
        .flat_map(|p| p.split(':'))
        .map(PathBuf::from)
        .chain(fallback_dirs(home))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|program| is_executable(program))
}

/// The program's `PATH`: the session's, else the fallback folders and then
/// launchd's default.
pub fn path(path_env: Option<&str>, home: Option<&Path>) -> String {
    match path_env {
        Some(path) => path.to_owned(),
        None => {
            let mut parts: Vec<String> = fallback_dirs(home)
                .iter()
                .map(|d| d.to_string_lossy().into_owned())
                .collect();
            parts.push(LAUNCHD_PATH.to_owned());
            parts.join(":")
        }
    }
}
