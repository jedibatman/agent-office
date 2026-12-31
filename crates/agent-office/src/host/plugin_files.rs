//! Writes a host's plugin folder from what the binary carries. The folder is
//! built beside the old one and swapped in one step, so the host never sees
//! a missing or half-written plugin.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use include_dir::{Dir, DirEntry};
use serde_json::Value;

/// Writes `<home>/<folder>/`, replacing any earlier copy in one step.
/// `build` makes the whole folder at the path it gets, which doesn't exist
/// yet. A write that fails leaves the earlier copy as it was.
pub fn write(
    home: &Path,
    folder: &str,
    build: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let dest = home.join(folder);
    let temp = home.join(format!("{folder}.tmp-{}", std::process::id()));
    // Our own folder, if an earlier write in this process left one.
    remove_any(&temp)?;
    // Folders of writes that died mid-way. Another process may be writing
    // right now (its folder is named for its pid and left alone), and one
    // that can't be removed is not worth failing this write: uninstall
    // sweeps it.
    sweep_dead(home, folder);
    let built = build(&temp).and_then(|()| swap_in(&temp, &dest));
    if built.is_err() {
        let _ = remove_any(&temp);
    }
    built
}

/// The `version` in the plugin manifest at `path`. `None` when there is no
/// such file or it names no version.
pub fn version(path: &Path) -> Option<String> {
    let manifest: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    manifest.get("version")?.as_str().map(str::to_owned)
}

/// Whether `name` is one of the names [`write()`] gives the work folder of
/// `folder`: `<folder>.tmp-<pid>`.
pub fn is_temp(folder: &str, name: &str) -> bool {
    name.strip_prefix(folder)
        .and_then(|rest| rest.strip_prefix(".tmp-"))
        .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
}

/// The pid in a work folder's name.
fn temp_pid(folder: &str, name: &str) -> Option<u32> {
    if !is_temp(folder, name) {
        return None;
    }
    name.rsplit('-').next()?.parse().ok()
}

/// Whether a process with this pid exists (one we may not signal still
/// counts).
fn pid_alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return true;
    };
    // SAFETY: signal 0 only checks that the process exists.
    let rc = unsafe { libc::kill(pid, 0) };
    rc == 0 || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// Best-effort removal of `folder`'s work folders of processes that are gone.
fn sweep_dead(home: &Path, folder: &str) {
    let Ok(entries) = fs::read_dir(home) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let dead = temp_pid(folder, &name.to_string_lossy()).is_some_and(|pid| !pid_alive(pid));
        if dead {
            let _ = remove_any(&entry.path());
        }
    }
}

/// Removes every work folder that writes of `folder` left in `home`;
/// returns what it removed, sorted. A missing `home` has none. For
/// uninstall, when no service is running; [`write()`] sweeps only the dead
/// ones.
pub fn remove_temps(home: &Path, folder: &str) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(home) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        if is_temp(folder, &entry.file_name().to_string_lossy()) {
            found.push(entry.path());
        }
    }
    found.sort();
    for path in &found {
        remove_any(path)?;
    }
    Ok(found)
}

/// Gets an embedded file's path and bytes, and gives the bytes to write.
pub type Edit<'a> = dyn Fn(&Path, &'a [u8]) -> io::Result<Cow<'a, [u8]>>;

/// Copies an embedded folder's contents into `to`, which exists, each file
/// through `edit`.
pub fn copy_embedded<'a>(dir: &Dir<'a>, to: &Path, edit: &Edit<'a>) -> io::Result<()> {
    for entry in dir.entries() {
        let name = entry
            .path()
            .file_name()
            .ok_or_else(|| io::Error::other("an embedded path has no name"))?;
        let path = to.join(name);
        match entry {
            DirEntry::Dir(sub) => {
                make_dir(&path)?;
                copy_embedded(sub, &path, edit)?;
            }
            DirEntry::File(file) => put(&path, &edit(file.path(), file.contents())?)?,
        }
    }
    Ok(())
}

/// `value` as an indented JSON file.
pub fn pretty(value: &Value) -> io::Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Makes a folder only its owner can use.
pub fn make_dir(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new().mode(0o700).create(path)
}

/// Writes a new file only its owner can use.
pub fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)
}

fn remove_any(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Puts `temp` at `dest`. With an earlier `dest`, the two trade places in
/// one step (`renamex_np` with `RENAME_SWAP`) and the old copy, now at
/// `temp`, is removed; with none, a plain rename.
fn swap_in(temp: &Path, dest: &Path) -> io::Result<()> {
    match fs::symlink_metadata(dest) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => fs::rename(temp, dest),
        Err(e) => Err(e),
        Ok(_) => {
            crate::paths::rename_swap(temp, dest)?;
            // The new copy is in place; a leftover old one is not worth
            // failing the install over; the next write or an uninstall
            // sweeps it.
            let _ = remove_any(temp);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_that_fails_half_way_keeps_the_earlier_copy() {
        let home = tempfile::tempdir().unwrap();
        write(home.path(), "plugins", |root| {
            make_dir(root)?;
            put(&root.join("a"), b"old")
        })
        .unwrap();
        let failed = write(home.path(), "plugins", |root| {
            make_dir(root)?;
            put(&root.join("a"), b"new")?;
            Err(io::Error::other("the rest"))
        });
        assert_eq!(failed.unwrap_err().to_string(), "the rest");
        assert_eq!(fs::read(home.path().join("plugins/a")).unwrap(), b"old");
        let left: Vec<_> = fs::read_dir(home.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["plugins"], "no work folder is left");
    }
}
