//! The Claude Code plugin, carried inside the binary.
//!
//! `service install` writes it to `<home>/claude-plugin/` (a local
//! marketplace holding the `plugin/` folder embedded at build time), then
//! asks Claude Code to refresh it. The folder is built beside the old one
//! and swapped in one step, so Claude Code never sees a missing or
//! half-written plugin.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use include_dir::{Dir, DirEntry};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::version::VERSION;

/// The repo's `plugin/` folder, embedded. `build.rs` reruns the build when
/// it changes.
static PLUGIN: Dir<'static> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/../../plugin");

/// The folder in the home holding the marketplace.
pub const FOLDER: &str = "claude-plugin";
/// The marketplace and plugin name.
pub const NAME: &str = "agent-office";
/// How long each `claude` command may run.
pub const REFRESH_LIMIT: Duration = Duration::from_secs(60);

const MANIFEST: &str = ".claude-plugin/plugin.json";
const SKILL: &str = "skills/agent-office/SKILL.md";
/// What the skill's version line starts with; the version follows, then a
/// closing backtick.
const SKILL_VERSION: &str = "Skill version: `";
/// The version in the repo's copy of the skill.
const UNSTAMPED: &str = "unstamped";

/// Writes `<home>/claude-plugin/` for this build, replacing any earlier
/// copy in one step. The folder and everything in it is owner-only.
pub fn write(home: &Path) -> io::Result<()> {
    let dest = home.join(FOLDER);
    let temp = home.join(format!("{FOLDER}.tmp-{}", std::process::id()));
    // Our own folder, if an earlier write in this process left one.
    remove_any(&temp)?;
    // Folders of writes that died mid-way. Another process may be writing
    // right now (its folder is named for its pid and left alone), and one
    // that can't be removed is not worth failing this write: uninstall
    // sweeps it.
    sweep_dead(home);
    let built = build(&temp).and_then(|()| swap_in(&temp, &dest));
    if built.is_err() {
        let _ = remove_any(&temp);
    }
    built
}

/// The version of the plugin installed in `home`: `version` in
/// `<home>/claude-plugin/plugin/.claude-plugin/plugin.json`. `None` when
/// nothing is installed there or the manifest names no version.
pub fn installed_version(home: &Path) -> Option<String> {
    let path = home.join(FOLDER).join("plugin").join(MANIFEST);
    let manifest: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    manifest.get("version")?.as_str().map(str::to_owned)
}

/// The version of the skill installed in `home`: the 8 hex digits in its
/// version line. `None` when no skill is installed there or it carries no
/// such version.
pub fn installed_skill_version(home: &Path) -> Option<String> {
    let path = home.join(FOLDER).join("plugin").join(SKILL);
    let text = fs::read_to_string(path).ok()?;
    let rest = text.lines().find_map(|l| l.strip_prefix(SKILL_VERSION))?;
    let (version, _) = rest.split_once('`')?;
    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    (version.len() == 8 && version.bytes().all(hex)).then(|| version.to_owned())
}

/// The skill as installed: `source` with its version in place of
/// `unstamped`. The version is the start of the SHA-256 of `source`, so it
/// changes only when the text does.
fn stamp_skill(source: &str) -> io::Result<String> {
    let line = |version: &str| format!("\n{SKILL_VERSION}{version}`");
    let marker = line(UNSTAMPED);
    if source.matches(&marker).count() != 1 {
        return Err(io::Error::other("SKILL.md: no single version line"));
    }
    let digest = Sha256::digest(source.as_bytes());
    let version: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
    Ok(source.replace(&marker, &line(&version)))
}

/// Whether `name` is one of the names `write` gives its work folder:
/// `claude-plugin.tmp-<pid>`.
pub fn is_temp(name: &str) -> bool {
    name.strip_prefix(FOLDER)
        .and_then(|rest| rest.strip_prefix(".tmp-"))
        .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
}

/// The pid in a work folder's name.
fn temp_pid(name: &str) -> Option<u32> {
    if !is_temp(name) {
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

/// Best-effort removal of the work folders of processes that are gone.
fn sweep_dead(home: &Path) {
    let Ok(entries) = fs::read_dir(home) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let dead = temp_pid(&name.to_string_lossy()).is_some_and(|pid| !pid_alive(pid));
        if dead {
            let _ = remove_any(&entry.path());
        }
    }
}

/// Removes every work folder `write` left in `home`; returns what it
/// removed, sorted. A missing `home` has none. For uninstall, when no
/// service is running; `write` sweeps only the dead ones.
pub fn remove_temps(home: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(home) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        if is_temp(&entry.file_name().to_string_lossy()) {
            found.push(entry.path());
        }
    }
    found.sort();
    for path in &found {
        remove_any(path)?;
    }
    Ok(found)
}

/// Builds the marketplace folder at `root`, which must not exist.
fn build(root: &Path) -> io::Result<()> {
    make_dir(root)?;
    make_dir(&root.join(".claude-plugin"))?;
    let marketplace = json!({
        "name": NAME,
        "owner": {"name": "jedibatman"},
        "description": "The agent-office Claude Code plugin, installed with the service.",
        "plugins": [{
            "name": NAME,
            "source": "./plugin",
            "description": "Hooks that deliver agent-office answers, and a skill for publishing pages and acting on answers.",
        }],
    });
    put(
        &root.join(".claude-plugin/marketplace.json"),
        &pretty(&marketplace)?,
    )?;
    let plugin = root.join("plugin");
    make_dir(&plugin)?;
    copy_embedded(&PLUGIN, &plugin)
}

fn copy_embedded(dir: &Dir<'_>, to: &Path) -> io::Result<()> {
    for entry in dir.entries() {
        let name = entry
            .path()
            .file_name()
            .ok_or_else(|| io::Error::other("an embedded path has no name"))?;
        match entry {
            DirEntry::Dir(sub) => {
                let path = to.join(name);
                make_dir(&path)?;
                copy_embedded(sub, &path)?;
            }
            DirEntry::File(file) => {
                let path = to.join(name);
                if entry.path() == Path::new(MANIFEST) {
                    let mut manifest: Value = serde_json::from_slice(file.contents())
                        .map_err(|e| io::Error::other(format!("plugin.json: {e}")))?;
                    manifest["version"] = Value::String(VERSION.to_owned());
                    put(&path, &pretty(&manifest)?)?;
                } else if entry.path() == Path::new(SKILL) {
                    let source = std::str::from_utf8(file.contents())
                        .map_err(|e| io::Error::other(format!("SKILL.md: {e}")))?;
                    put(&path, stamp_skill(source)?.as_bytes())?;
                } else {
                    put(&path, file.contents())?;
                }
            }
        }
    }
    Ok(())
}

fn pretty(value: &Value) -> io::Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn make_dir(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new().mode(0o700).create(path)
}

fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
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

/// Runs `claude` with arguments.
pub trait ClaudeRunner {
    /// `Err` holds a short reason: an exit status, a spawn error or a
    /// timeout.
    fn run(&mut self, args: &[&str]) -> Result<(), String>;
}

/// The `claude` program found on a `PATH`.
pub struct SystemClaude {
    program: PathBuf,
    /// How long one command may run.
    pub limit: Duration,
}

impl SystemClaude {
    /// The first executable file named `claude` in `path_var`'s folders.
    pub fn find(path_var: Option<&OsStr>) -> Option<Self> {
        use std::os::unix::fs::PermissionsExt;
        // Empty and relative entries mean the current folder: skipped, so
        // a `claude` in whatever folder install runs from is never run.
        std::env::split_paths(path_var?)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join("claude"))
            .find(|p| {
                fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
            .map(|program| Self {
                program,
                limit: REFRESH_LIMIT,
            })
    }
}

impl ClaudeRunner for SystemClaude {
    fn run(&mut self, args: &[&str]) -> Result<(), String> {
        let mut child = Command::new(&self.program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Its own process group, so a timeout can stop whatever it
            // started too.
            .process_group(0)
            .spawn()
            .map_err(|e| format!("it could not start: {e}"))?;
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => return Err(format!("it exited with {status}")),
                Ok(None) if started.elapsed() >= self.limit => {
                    // SAFETY: kill(2) with a pid we spawned and have not
                    // yet waited on, so it can't belong to anyone else.
                    unsafe {
                        libc::killpg(child.id() as libc::pid_t, libc::SIGKILL);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("it timed out after {} s", self.limit.as_secs()));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) => return Err(format!("it could not be waited on: {e}")),
            }
        }
    }
}

/// Asks Claude Code to refresh the marketplace, then the plugin. Returns
/// one warning per step that failed (both steps always run); never an
/// error, since a stale plugin is not worth failing an install over.
pub fn refresh(claude: &mut dyn ClaudeRunner) -> Vec<String> {
    let steps: [&[&str]; 2] = [
        &["plugin", "marketplace", "update", NAME],
        &[
            "plugin",
            "update",
            "agent-office@agent-office",
            "--scope",
            "user",
        ],
    ];
    steps
        .iter()
        .filter_map(|args| {
            claude.run(args).err().map(|why| {
                format!(
                    "`claude {}` failed ({why}); run it yourself to bring Claude Code's plugin up to date, and install went on",
                    args.join(" ")
                )
            })
        })
        .collect()
}

/// Install's write step: [`write()`], with a failure as install's warning.
pub fn install_write(home: &Path) -> Result<(), String> {
    write(home).map_err(|e| {
        format!(
            "the plugin could not be written to {} ({e}); the earlier copy, if any, was kept, and install went on",
            home.join(FOLDER).display()
        )
    })
}

/// Install's refresh step: [`refresh`] through the `claude` on `path_var`,
/// else a warning that none was found.
pub fn install_refresh(path_var: Option<&OsStr>) -> Vec<String> {
    match SystemClaude::find(path_var) {
        Some(mut claude) => refresh(&mut claude),
        None => vec![
            "claude was not found on PATH, so Claude Code was not asked to refresh the plugin; run `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`".to_owned(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::HostTools;
    use crate::host::claude_code::ClaudeCode;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn files(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.extend(files(&path));
            } else {
                out.push(path);
            }
        }
        out.sort();
        out
    }

    #[test]
    fn install_writes_plugin_at_binary_version() {
        let home = tempfile::tempdir().unwrap();
        write(home.path()).unwrap();
        let root = home.path().join("claude-plugin");

        // Every file of the repo's plugin folder is there, byte for byte,
        // except plugin.json, which carries this build's version, and the
        // skill, which carries its own (tested below).
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin");
        for file in files(&source) {
            let rel = file.strip_prefix(&source).unwrap();
            let written = root.join("plugin").join(rel);
            if rel == Path::new(".claude-plugin/plugin.json") {
                // The source's manifest with only `version` replaced.
                let mut expected: serde_json::Value =
                    serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
                expected["version"] = crate::version::VERSION.into();
                let got: serde_json::Value =
                    serde_json::from_slice(&fs::read(&written).unwrap()).unwrap();
                assert_eq!(got, expected);
                continue;
            }
            if rel == Path::new(SKILL) {
                continue;
            }
            assert_eq!(
                fs::read(&written).unwrap(),
                fs::read(&file).unwrap(),
                "{rel:?}"
            );
        }
        assert_eq!(files(&root.join("plugin")).len(), files(&source).len());

        let manifest: serde_json::Value = serde_json::from_slice(
            &fs::read(root.join("plugin/.claude-plugin/plugin.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(manifest["version"], crate::version::VERSION);
        assert_eq!(manifest["name"], "agent-office");

        let market: serde_json::Value = serde_json::from_slice(
            &fs::read(root.join(".claude-plugin/marketplace.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(market["name"], "agent-office");
        assert_eq!(market["owner"]["name"], "jedibatman");
        assert_eq!(market["plugins"].as_array().unwrap().len(), 1);
        assert_eq!(market["plugins"][0]["name"], "agent-office");
        assert_eq!(market["plugins"][0]["source"], "./plugin");

        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&root), 0o700);
        fn walk(dir: &Path, mode: &dyn Fn(&Path) -> u32) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    assert_eq!(mode(&path), 0o700, "{path:?}");
                    walk(&path, mode);
                } else {
                    assert_eq!(mode(&path), 0o600, "{path:?}");
                }
            }
        }
        walk(&root, &mode);
    }

    #[test]
    fn plugin_write_stamps_the_skill_version() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugin")
            .join(SKILL);
        let source = fs::read_to_string(source).unwrap();
        let digest = Sha256::digest(source.as_bytes());
        let version = format!(
            "{:02x}{:02x}{:02x}{:02x}",
            digest[0], digest[1], digest[2], digest[3]
        );

        let home = tempfile::tempdir().unwrap();
        assert_eq!(installed_skill_version(home.path()), None);
        write(home.path()).unwrap();
        let path = home.path().join("claude-plugin/plugin").join(SKILL);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            source.replace(
                "\nSkill version: `unstamped`.",
                &format!("\nSkill version: `{version}`.")
            )
        );
        assert_eq!(
            installed_skill_version(home.path()).as_deref(),
            Some(version.as_str())
        );

        // Only 8 lower-case hex digits on that line read as a version.
        for text in [
            "",
            "Skill version: 0123abcd.",
            "Skill version: `unstamped`.",
            "Skill version: `0123abc`.",
            "Skill version: `0123abcg`.",
            "Skill version: `0123ABCD`.",
            "The Skill version: `0123abcd`.",
        ] {
            fs::write(&path, text).unwrap();
            assert_eq!(installed_skill_version(home.path()), None, "{text}");
        }
    }

    #[test]
    fn temp_names_match_only_our_pattern() {
        assert!(is_temp("claude-plugin.tmp-123"));
        assert!(!is_temp("claude-plugin.tmp-"));
        assert!(!is_temp("claude-plugin.tmp-12a"));
        assert!(!is_temp("claude-plugin"));
        assert!(!is_temp("claude-plugin.tmp-1.keep"));
        assert!(!is_temp(".claude-plugin.tmp-1"));
    }

    /// The pid of a process that has exited and been reaped.
    fn dead_pid() -> u32 {
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        pid
    }

    #[test]
    fn write_sweeps_work_folders_of_dead_processes_only() {
        let home = tempfile::tempdir().unwrap();
        let dead = format!("claude-plugin.tmp-{}", dead_pid());
        let live = format!("claude-plugin.tmp-{}", std::os::unix::process::parent_id());
        fs::create_dir_all(home.path().join(&dead).join("x")).unwrap();
        fs::create_dir_all(home.path().join(&live)).unwrap();
        fs::create_dir(home.path().join("claude-plugin.tmp-1x")).unwrap();
        write(home.path()).unwrap();
        let mut left: Vec<_> = fs::read_dir(home.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        let mut want = vec![
            "claude-plugin".to_owned(),
            live,
            "claude-plugin.tmp-1x".to_owned(),
        ];
        want.sort();
        assert_eq!(
            left, want,
            "the dead process's folder is gone, a live one's stays"
        );
    }

    #[test]
    fn write_ignores_a_stale_work_folder_it_cannot_remove() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let stale = home
            .path()
            .join(format!("claude-plugin.tmp-{}", dead_pid()));
        fs::create_dir_all(stale.join("sub")).unwrap();
        fs::write(stale.join("sub/x"), b"x").unwrap();
        fs::set_permissions(stale.join("sub"), fs::Permissions::from_mode(0o500)).unwrap();
        let written = write(home.path());
        fs::set_permissions(stale.join("sub"), fs::Permissions::from_mode(0o700)).unwrap();
        written.unwrap();
        assert!(
            home.path()
                .join("claude-plugin/plugin/hooks/hooks.json")
                .is_file()
        );
        assert!(stale.exists(), "it was left for uninstall");
    }

    #[test]
    fn remove_temps_removes_every_work_folder() {
        let home = tempfile::tempdir().unwrap();
        let live = home.path().join(format!(
            "claude-plugin.tmp-{}",
            std::os::unix::process::parent_id()
        ));
        fs::create_dir_all(&live).unwrap();
        assert_eq!(
            remove_temps(home.path()).unwrap(),
            std::slice::from_ref(&live)
        );
        assert!(!live.exists());
    }

    /// A folder under the current directory holding an executable `claude`.
    fn relative_claude_dir() -> tempfile::TempDir {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir_in(".").unwrap();
        let script = dir.path().join("claude");
        fs::write(&script, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }

    #[test]
    fn find_skips_empty_and_relative_path_entries() {
        let dir = relative_claude_dir();
        // The same folder by a relative name is skipped. The `name:.` and
        // empty-entry cases below only guard against a crash: nothing
        // named `claude` sits in the current folder to be wrongly found.
        let relative = dir.path().file_name().unwrap().to_owned();
        assert!(SystemClaude::find(Some(&relative)).is_none());
        let with_dot = std::ffi::OsString::from(format!("{}:.", relative.to_string_lossy()));
        assert!(SystemClaude::find(Some(&with_dot)).is_none());
        assert!(SystemClaude::find(Some(std::ffi::OsStr::new(""))).is_none());
        // Control: the same folder by its absolute path is found.
        let absolute = std::fs::canonicalize(dir.path()).unwrap();
        let found = SystemClaude::find(Some(absolute.as_os_str())).unwrap();
        assert_eq!(found.program, absolute.join("claude"));
    }

    #[test]
    fn plugin_write_replaces_earlier_copy_whole() {
        let home = tempfile::tempdir().unwrap();
        write(home.path()).unwrap();
        let root = home.path().join("claude-plugin");
        fs::write(root.join("plugin/stale.txt"), b"old").unwrap();
        fs::write(root.join("stray.txt"), b"old").unwrap();

        write(home.path()).unwrap();
        assert!(!root.join("plugin/stale.txt").exists());
        assert!(!root.join("stray.txt").exists());
        assert!(root.join("plugin/hooks/hooks.json").is_file());
        let left: Vec<_> = fs::read_dir(home.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["claude-plugin"]);
    }

    struct Fake {
        calls: Vec<Vec<String>>,
        fail_on: Option<usize>,
    }

    impl ClaudeRunner for Fake {
        fn run(&mut self, args: &[&str]) -> Result<(), String> {
            self.calls
                .push(args.iter().map(|a| a.to_string()).collect());
            if self.fail_on == Some(self.calls.len()) {
                return Err("exit 1".into());
            }
            Ok(())
        }
    }

    #[test]
    fn refresh_runs_both_steps_and_names_a_failed_one() {
        let mut ok = Fake {
            calls: vec![],
            fail_on: None,
        };
        assert!(refresh(&mut ok).is_empty());
        assert_eq!(
            ok.calls,
            [
                vec!["plugin", "marketplace", "update", "agent-office"],
                vec![
                    "plugin",
                    "update",
                    "agent-office@agent-office",
                    "--scope",
                    "user"
                ],
            ]
        );
        let mut bad = Fake {
            calls: vec![],
            fail_on: Some(1),
        };
        let warnings = refresh(&mut bad);
        assert_eq!(bad.calls.len(), 2, "the second step still runs");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("marketplace update"), "{warnings:?}");
    }

    #[test]
    fn system_claude_gives_up_after_its_limit() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("claude");
        let mark = dir.path().join("mark");
        // A child that outlives the script unless the whole group is killed.
        fs::write(
            &script,
            format!("#!/bin/sh\n(sleep 2; touch '{}') &\nwait\n", mark.display()),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::join_paths([dir.path()]).unwrap();
        let mut claude = SystemClaude::find(Some(&path)).unwrap();
        claude.limit = std::time::Duration::from_millis(300);
        let started = std::time::Instant::now();
        let err = claude.run(&["plugin", "update"]).unwrap_err();
        assert!(err.contains("timed out"), "{err}");
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
        // The child it started was stopped with it.
        std::thread::sleep(std::time::Duration::from_secs(3));
        assert!(!mark.exists(), "the script's child outlived the timeout");
        assert!(SystemClaude::find(Some(std::ffi::OsStr::new("/nonexistent"))).is_none());
    }

    #[test]
    fn installed_version_reads_plugin_json() {
        let home = tempfile::tempdir().unwrap();
        // Nothing installed.
        assert_eq!(installed_version(home.path()), None);
        assert_eq!(ClaudeCode.integration_version(home.path()), None);

        let manifest = home.path().join("claude-plugin/plugin/.claude-plugin");
        fs::create_dir_all(&manifest).unwrap();
        fs::write(
            manifest.join("plugin.json"),
            r#"{"name": "agent-office", "version": "0.1.0-pre.9"}"#,
        )
        .unwrap();
        assert_eq!(
            ClaudeCode.integration_version(home.path()).as_deref(),
            Some("0.1.0-pre.9")
        );
        assert!(ClaudeCode.needs_write(home.path()));

        // A manifest without a version, or that isn't JSON, reads as none.
        fs::write(manifest.join("plugin.json"), r#"{"name": "agent-office"}"#).unwrap();
        assert_eq!(installed_version(home.path()), None);
        fs::write(manifest.join("plugin.json"), "not json").unwrap();
        assert_eq!(installed_version(home.path()), None);

        // What install writes reads back as this build's version.
        write(home.path()).unwrap();
        assert_eq!(
            installed_version(home.path()).as_deref(),
            Some(crate::version::VERSION)
        );
        assert!(!ClaudeCode.needs_write(home.path()));

        fs::remove_dir_all(home.path().join("claude-plugin")).unwrap();
        assert_eq!(ClaudeCode.integration_version(home.path()), None);
    }
}
