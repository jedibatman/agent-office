//! Where a host's own program is looked for, and the `PATH` it is started
//! with. The service runs under launchd, whose `PATH` is short. A reopened run
//! goes by the `PATH` the session's hooks reported. A wake, which no owner
//! turned on, never does: an agent can report any `PATH` it likes.

use std::path::{Path, PathBuf};

use crate::service::process::is_executable;

/// The usual folders; the first is under the user's home.
const FALLBACK_HOME_DIR: &str = ".local/bin";
const FALLBACK_DIRS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
/// launchd's default `PATH`, after the usual folders.
const LAUNCHD_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// The folders programs are usually installed in: all that a wake searches,
/// and where a reopened run looks after the session's `PATH`.
pub fn usual_folders(home: Option<&Path>) -> Vec<PathBuf> {
    home.map(|h| h.join(FALLBACK_HOME_DIR))
        .into_iter()
        .chain(FALLBACK_DIRS.iter().map(PathBuf::from))
        .collect()
}

/// The first `name` that is an executable file in `path_env`'s folders
/// (absolute ones only), else in the usual folders.
pub fn find(name: &str, path_env: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
    path_env
        .into_iter()
        .flat_map(|p| p.split(':'))
        .map(PathBuf::from)
        .chain(usual_folders(home))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|program| is_executable(program))
}

/// The first `name` that is an executable file in one of `folders` (absolute
/// ones only).
pub fn find_in(name: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let folders = folders.iter().filter(|dir| dir.is_absolute());
    let mut programs = folders.map(|dir| dir.join(name));
    programs.find(|program| is_executable(program))
}

/// The program's `PATH`: the session's, else the usual folders and then
/// launchd's default.
pub fn path(path_env: Option<&str>, home: Option<&Path>) -> String {
    match path_env {
        Some(path) => path.to_owned(),
        None => {
            let mut parts: Vec<String> = usual_folders(home)
                .iter()
                .map(|d| d.to_string_lossy().into_owned())
                .collect();
            parts.push(LAUNCHD_PATH.to_owned());
            parts.join(":")
        }
    }
}
