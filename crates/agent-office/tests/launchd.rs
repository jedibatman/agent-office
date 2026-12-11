//! `service install`, `uninstall` and `status`.
//!
//! These tests never call `launchctl` and never write under the real
//! `~/Library` or `~/.local/bin`: the plist is checked through the pure
//! `render_plist`, install and uninstall run against target paths in a
//! temporary folder with a fake `launchctl`, and `status` runs on a
//! temporary home.

mod common;

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::thread;
use std::time::{Duration, Instant};

use agent_office::launchd::{self, Launchctl, LaunchctlError, LinkOutcome, Targets};
use agent_office::paths;
use agent_office::service::lock;
use assert_cmd::Command;
use common::{Service, short_tmp};
use serde_json::{Value, json};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_agent-office");

// ---------------------------------------------------------------------------
// The plist

#[test]
fn plist_has_label_runatload_keepalive_throttle_and_logs() {
    let home = Path::new("/home/a & b/agent-office");
    let logs = Path::new("/logs/agent-office");
    let plist = launchd::render_plist(home, logs, "/opt/tools/bin:/usr/bin");

    // Plain text checks, including XML escaping of the home.
    assert!(plist.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(plist.contains("<string>local.agent-office</string>"));
    assert!(plist.contains("<string>/home/a &amp; b/agent-office/bin/agent-office</string>"));
    assert!(!plist.contains("a & b"));

    // Structural checks: let macOS parse it.
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("local.agent-office.plist");
    fs::write(&file, &plist).unwrap();
    let out = StdCommand::new("plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        parsed,
        json!({
            "Label": "local.agent-office",
            "ProgramArguments": [
                "/home/a & b/agent-office/bin/agent-office",
                "service",
                "run",
            ],
            "EnvironmentVariables": {
                "AGENT_OFFICE_HOME": "/home/a & b/agent-office",
                "PATH": "/opt/tools/bin:/usr/bin",
            },
            "RunAtLoad": true,
            "KeepAlive": true,
            "ThrottleInterval": 10,
            "StandardOutPath": "/logs/agent-office/service.log",
            "StandardErrorPath": "/logs/agent-office/service.log",
        })
    );
}

/// The plist's `EnvironmentVariables`, as macOS parses the file.
fn plist_env(file: &Path) -> Value {
    let out = StdCommand::new("plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(file)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();
    parsed["EnvironmentVariables"].clone()
}

#[test]
fn plist_carries_install_path() {
    let s = Setup::new();
    let t = &s.targets;
    // The fake host program comes first, so refreshing the integration
    // never finds a real one.
    let fake = s.fake_claude(0);
    let path = std::env::join_paths([
        fake.as_path(),
        Path::new("/opt/tools/bin"),
        Path::new("/usr/bin"),
    ])
    .unwrap();
    launchd::install(t, &s.source, Some(&path), &mut FakeLaunchctl::default()).unwrap();
    assert_eq!(plist_env(&t.plist())["PATH"], json!(path.to_str().unwrap()));

    // Without a PATH, the system's folders.
    launchd::install(t, &s.source, None, &mut FakeLaunchctl::default()).unwrap();
    assert_eq!(plist_env(&t.plist())["PATH"], json!(launchd::DEFAULT_PATH));
    assert_eq!(launchd::DEFAULT_PATH, "/usr/bin:/bin:/usr/sbin:/sbin");
}

#[test]
fn service_flags_outdated_plist() {
    let home = Path::new("/home/a/agent-office");
    let logs = Path::new("/logs/agent-office");
    let path = "/opt/tools/bin:/usr/bin";
    let current = launchd::render_plist(home, logs, path);
    assert!(!launchd::plist_outdated(Some(&current), home, logs, path));
    // Missing, written for another PATH, or from a build that wrote none.
    assert!(launchd::plist_outdated(None, home, logs, path));
    let other = launchd::render_plist(home, logs, "/usr/bin");
    assert!(launchd::plist_outdated(Some(&other), home, logs, path));
    let without_path: String = current
        .lines()
        .filter(|l| !l.contains("<key>PATH</key>") && !l.contains(path))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(!without_path.contains("PATH"));
    assert!(launchd::plist_outdated(
        Some(&without_path),
        home,
        logs,
        path
    ));
}

// ---------------------------------------------------------------------------
// Install and uninstall, against temporary targets and a fake launchctl

/// Records every call and wait; never runs `launchctl` and never sleeps.
#[derive(Default)]
struct FakeLaunchctl {
    calls: Vec<String>,
    sleeps: Vec<Duration>,
    fail_bootout: bool,
    /// Exit statuses for the next bootstraps to fail with, in order.
    bootstrap_failures: VecDeque<i32>,
    /// How many `is_loaded` checks say the job is still there.
    loaded_checks: usize,
    /// Whether `register_app` fails.
    fail_register: bool,
}

impl Launchctl for FakeLaunchctl {
    fn bootout(&mut self) -> Result<(), LaunchctlError> {
        self.calls.push("bootout".into());
        if self.fail_bootout {
            return Err(LaunchctlError {
                exit: Some(3),
                detail: "not loaded".into(),
            });
        }
        Ok(())
    }

    fn bootstrap(&mut self, plist: &Path) -> Result<(), LaunchctlError> {
        self.calls.push(format!("bootstrap {}", plist.display()));
        match self.bootstrap_failures.pop_front() {
            Some(exit) => Err(LaunchctlError {
                exit: Some(exit),
                detail: format!("bootstrap failed: {exit}"),
            }),
            None => Ok(()),
        }
    }

    fn is_loaded(&mut self) -> bool {
        self.calls.push("is_loaded".into());
        if self.loaded_checks > 0 {
            self.loaded_checks -= 1;
            return true;
        }
        false
    }

    fn sleep(&mut self, wait: Duration) {
        self.sleeps.push(wait);
    }

    /// Records the bundle and whether it was in place at the time.
    fn register_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError> {
        self.calls
            .push(format!("register {} {}", bundle.display(), present(bundle)));
        if self.fail_register {
            return Err(LaunchctlError {
                exit: Some(1),
                detail: "lsregister failed".into(),
            });
        }
        Ok(())
    }

    fn unregister_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError> {
        self.calls.push(format!(
            "unregister {} {}",
            bundle.display(),
            present(bundle)
        ));
        Ok(())
    }
}

fn present(path: &Path) -> &'static str {
    if path.is_dir() { "present" } else { "absent" }
}

impl FakeLaunchctl {
    fn bootstraps(&self) -> usize {
        self.calls
            .iter()
            .filter(|c| c.starts_with("bootstrap"))
            .count()
    }
}

struct Setup {
    tmp: TempDir,
    targets: Targets,
    source: PathBuf,
}

impl Setup {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let user = tmp.path().join("user");
        let targets = Targets {
            home: user.join("Library/Application Support/agent-office"),
            logs: user.join("Library/Logs/agent-office"),
            launch_agents: user.join("Library/LaunchAgents"),
            local_bin: user.join(".local/bin"),
        };
        let source = tmp.path().join("build/agent-office");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, b"binary v1").unwrap();
        let s = Self {
            tmp,
            targets,
            source,
        };
        s.build_notifier(b"notifier v1");
        s
    }

    /// `<exe dir>/../notifier/AgentOfficeNotifier.app`, beside the source.
    fn notifier_source(&self) -> PathBuf {
        self.tmp.path().join("notifier/AgentOfficeNotifier.app")
    }

    /// A notifier bundle beside the source binary, its executable holding
    /// `bytes`.
    fn build_notifier(&self, bytes: &[u8]) {
        let bundle = self.notifier_source();
        let macos = bundle.join("Contents/MacOS");
        fs::create_dir_all(&macos).unwrap();
        fs::write(bundle.join("Contents/Info.plist"), b"<plist/>").unwrap();
        let exe = macos.join("agent-office-notifier");
        fs::write(&exe, bytes).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A `PATH` value that includes `~/.local/bin` and a fake `claude`.
    fn path_var(&self) -> OsString {
        let fake = self.fake_claude(0);
        std::env::join_paths([Path::new("/usr/bin"), &self.targets.local_bin, &fake]).unwrap()
    }

    /// A folder holding a `claude` script that logs its arguments to
    /// `claude.log` beside the setup and exits with `code`.
    fn fake_claude(&self, code: i32) -> PathBuf {
        let dir = self.tmp.path().join("fakebin");
        fs::create_dir_all(&dir).unwrap();
        let script = dir.join("claude");
        let log = self.tmp.path().join("claude.log");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$@\" >> '{}'\nexit {code}\n",
                log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }

    /// The arguments the fake `claude` was run with, one line per run.
    fn claude_calls(&self) -> Vec<String> {
        fs::read_to_string(self.tmp.path().join("claude.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn install(&self, lc: &mut FakeLaunchctl) -> launchd::InstallReport {
        launchd::install(&self.targets, &self.source, Some(&self.path_var()), lc).unwrap()
    }
}

fn bin_dir_entries(t: &Targets) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(t.bin_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn install_copies_binary_links_writes_plist_and_bootstraps() {
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl::default();
    let report = s.install(&mut lc);

    assert_eq!(fs::read(t.binary()).unwrap(), b"binary v1");
    assert_eq!(fs::metadata(t.binary()).unwrap().mode() & 0o777, 0o755);
    assert_eq!(bin_dir_entries(t), ["agent-office"], "no temp file is left");
    assert_eq!(fs::read_link(t.link()).unwrap(), t.binary());
    assert_eq!(report.link, LinkOutcome::Created);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(
        fs::read_to_string(t.plist()).unwrap(),
        launchd::render_plist(&t.home, &t.logs, s.path_var().to_str().unwrap())
    );
    assert!(t.logs.is_dir());
    assert_eq!(
        fs::metadata(&t.home).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        lc.calls,
        [
            format!("register {} present", t.notifier_bundle().display()),
            "bootout".to_owned(),
            "is_loaded".to_owned(),
            format!("bootstrap {}", t.plist().display())
        ]
    );
    assert!(lc.sleeps.is_empty());
}

#[test]
fn install_replaces_the_binary_by_rename_never_in_place() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());

    // A running service keeps the old file open.
    let mut running = fs::File::open(t.binary()).unwrap();
    let old_inode = running.metadata().unwrap().ino();

    fs::write(&s.source, b"binary v2").unwrap();
    let mut lc = FakeLaunchctl::default();
    let report = s.install(&mut lc);

    assert_eq!(fs::read(t.binary()).unwrap(), b"binary v2");
    assert_ne!(fs::metadata(t.binary()).unwrap().ino(), old_inode);
    let mut old = Vec::new();
    running.read_to_end(&mut old).unwrap();
    assert_eq!(old, b"binary v1", "the open file was not overwritten");
    assert_eq!(bin_dir_entries(t), ["agent-office"]);
    assert_eq!(report.link, LinkOutcome::AlreadyOurs);
    assert_eq!(lc.bootstraps(), 1);
}

#[test]
fn install_ignores_a_failed_bootout() {
    let s = Setup::new();
    let mut lc = FakeLaunchctl {
        fail_bootout: true,
        ..Default::default()
    };
    s.install(&mut lc);
    assert_eq!(lc.bootstraps(), 1);
}

#[test]
fn install_waits_until_the_old_job_is_gone() {
    let s = Setup::new();
    let mut lc = FakeLaunchctl {
        loaded_checks: 3,
        ..Default::default()
    };
    s.install(&mut lc);
    let checks = lc.calls.iter().filter(|c| *c == "is_loaded").count();
    assert_eq!(checks, 4, "polling stops once the job is gone");
    assert_eq!(lc.sleeps, [launchd::UNLOAD_POLL; 3]);
    assert!(lc.calls.last().unwrap().starts_with("bootstrap"));
}

#[test]
fn install_stops_waiting_after_five_seconds() {
    let s = Setup::new();
    let mut lc = FakeLaunchctl {
        loaded_checks: usize::MAX,
        ..Default::default()
    };
    s.install(&mut lc);
    let waited: Duration = lc.sleeps.iter().sum();
    assert_eq!(waited, launchd::UNLOAD_WAIT);
    assert_eq!(lc.bootstraps(), 1, "it still tries to bootstrap");
}

#[test]
fn install_retries_a_busy_bootstrap() {
    let s = Setup::new();
    let mut lc = FakeLaunchctl {
        bootstrap_failures: VecDeque::from([5, 37]),
        ..Default::default()
    };
    s.install(&mut lc);
    assert_eq!(lc.bootstraps(), 3);
    assert_eq!(lc.sleeps, launchd::BOOTSTRAP_BACKOFF[..2]);
}

#[test]
fn install_gives_up_after_four_bootstrap_retries() {
    let s = Setup::new();
    let mut lc = FakeLaunchctl {
        bootstrap_failures: VecDeque::from([36; 5]),
        ..Default::default()
    };
    let err = launchd::install(&s.targets, &s.source, Some(&s.path_var()), &mut lc).unwrap_err();
    assert_eq!(err.code(), "io");
    assert_eq!(lc.bootstraps(), 5);
    assert_eq!(lc.sleeps, launchd::BOOTSTRAP_BACKOFF);
}

#[test]
fn install_fails_at_once_on_a_bootstrap_error_not_worth_retrying() {
    let s = Setup::new();
    let mut lc = FakeLaunchctl {
        bootstrap_failures: VecDeque::from([1]),
        ..Default::default()
    };
    let err = launchd::install(&s.targets, &s.source, Some(&s.path_var()), &mut lc).unwrap_err();
    assert_eq!(err.code(), "io");
    let cause = std::error::Error::source(&err).unwrap().to_string();
    assert!(cause.contains("bootstrap failed: 1"), "{cause}");
    assert_eq!(lc.bootstraps(), 1);
    assert!(lc.sleeps.is_empty());
}

#[test]
fn install_leaves_someone_elses_link_alone_and_warns() {
    let s = Setup::new();
    let t = &s.targets;
    fs::create_dir_all(&t.local_bin).unwrap();
    let other = s.tmp.path().join("other-agent-office");
    symlink(&other, t.link()).unwrap();

    let report = s.install(&mut FakeLaunchctl::default());
    assert_eq!(report.link, LinkOutcome::LeftAlone);
    assert_eq!(fs::read_link(t.link()).unwrap(), other);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains(&format!("a link to {}", other.display())),
        "{:?}",
        report.warnings
    );

    // A regular file is left alone too.
    fs::remove_file(t.link()).unwrap();
    fs::write(t.link(), b"mine").unwrap();
    let report = s.install(&mut FakeLaunchctl::default());
    assert_eq!(report.link, LinkOutcome::LeftAlone);
    assert_eq!(fs::read(t.link()).unwrap(), b"mine");
}

#[test]
fn install_warns_when_local_bin_is_not_on_path() {
    let s = Setup::new();
    // The fake `claude` is on PATH, so the only warning is the missing
    // `~/.local/bin`.
    let path = std::env::join_paths([Path::new("/usr/bin"), &s.fake_claude(0)]).unwrap();
    let report = launchd::install(
        &s.targets,
        &s.source,
        Some(&path),
        &mut FakeLaunchctl::default(),
    )
    .unwrap();
    assert_eq!(report.link, LinkOutcome::Created);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(report.warnings[0].contains("PATH"));
}

/// Files a service leaves in its home: none of them belong to install.
fn seed_home(t: &Targets) {
    fs::create_dir_all(&t.home).unwrap();
    fs::write(paths::db_path(&t.home), b"pages").unwrap();
    fs::write(paths::service_json_path(&t.home), b"{}").unwrap();
    fs::write(paths::lock_path(&t.home), b"").unwrap();
}

#[test]
fn uninstall_removes_plist_link_and_bin_but_never_the_database() {
    let s = Setup::new();
    let t = &s.targets;
    seed_home(t);
    s.install(&mut FakeLaunchctl::default());

    let mut lc = FakeLaunchctl {
        fail_bootout: true,
        ..Default::default()
    };
    let report = launchd::uninstall(t, &mut lc).unwrap();

    assert_eq!(
        lc.calls,
        [
            "bootout".to_owned(),
            format!("unregister {} present", t.notifier_bundle().display())
        ]
    );
    assert!(lc.sleeps.is_empty());
    assert!(!t.plist().exists());
    assert!(fs::symlink_metadata(t.link()).is_err());
    assert!(!t.bin_dir().exists());
    assert_eq!(fs::read(paths::db_path(&t.home)).unwrap(), b"pages");
    assert!(paths::service_json_path(&t.home).exists());
    assert!(paths::lock_path(&t.home).exists());
    assert!(t.logs.is_dir(), "logs are kept");
    assert_eq!(
        report.removed,
        [
            t.plist(),
            t.link(),
            t.binary(),
            t.bin_dir(),
            t.notifier_bundle()
        ]
    );
    assert!(report.left_alone.is_empty());
}

#[test]
fn uninstall_removes_only_our_files_from_bin() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    // A temp file from an install that was cut short, and someone's file.
    let temp = t.bin_dir().join(".agent-office.4242.tmp");
    fs::write(&temp, b"partial").unwrap();
    let theirs = t.bin_dir().join("notes.txt");
    fs::write(&theirs, b"keep me").unwrap();

    let report = launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert!(!t.binary().exists());
    assert!(!temp.exists());
    assert_eq!(fs::read(&theirs).unwrap(), b"keep me");
    assert!(
        t.bin_dir().is_dir(),
        "the folder stays while it holds something"
    );
    assert_eq!(
        report.removed,
        [t.plist(), t.link(), t.binary(), temp, t.notifier_bundle()]
    );
    assert_eq!(report.left_alone, [t.bin_dir()]);
}

#[test]
fn uninstall_leaves_a_bin_that_is_not_a_folder() {
    let s = Setup::new();
    let t = &s.targets;
    fs::create_dir_all(&t.home).unwrap();
    let elsewhere = s.tmp.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("agent-office"), b"not ours").unwrap();
    symlink(&elsewhere, t.bin_dir()).unwrap();

    let report = launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert_eq!(report.left_alone, [t.bin_dir()]);
    assert_eq!(
        fs::read(elsewhere.join("agent-office")).unwrap(),
        b"not ours"
    );
}

#[test]
fn uninstall_leaves_a_link_that_points_elsewhere() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    fs::remove_file(t.link()).unwrap();
    // Same file name, different folder.
    let other = s.tmp.path().join("bin/agent-office");
    symlink(&other, t.link()).unwrap();

    let report = launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert_eq!(fs::read_link(t.link()).unwrap(), other);
    assert_eq!(report.left_alone, [t.link()]);
    assert!(!t.bin_dir().exists());

    // A regular file at the link path is left alone too.
    fs::remove_file(t.link()).unwrap();
    fs::write(t.link(), b"mine").unwrap();
    launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert_eq!(fs::read(t.link()).unwrap(), b"mine");
}

#[test]
fn uninstall_removes_a_relative_link_to_our_binary() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    fs::remove_file(t.link()).unwrap();
    // `~/.local/bin` -> `../../Library/Application Support/agent-office/bin/agent-office`
    symlink(
        "../../Library/Application Support/agent-office/bin/agent-office",
        t.link(),
    )
    .unwrap();

    launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert!(fs::symlink_metadata(t.link()).is_err());
}

#[test]
fn uninstall_with_nothing_installed_succeeds() {
    let s = Setup::new();
    let report = launchd::uninstall(&s.targets, &mut FakeLaunchctl::default()).unwrap();
    assert!(report.removed.is_empty());
    assert!(!s.targets.home.exists(), "uninstall creates nothing");
}

/// The files under `dir`, relative to it, with their contents.
fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path.strip_prefix(root).unwrap().to_owned();
                out.push((rel, fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// The names in the home that start with a dot (temp names).
fn hidden_in_home(t: &Targets) -> Vec<String> {
    fs::read_dir(&t.home)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect()
}

#[test]
fn install_places_notifier_bundle_by_rename() {
    let s = Setup::new();
    let t = &s.targets;
    let report = s.install(&mut FakeLaunchctl::default());
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let bundle = t.notifier_bundle();
    assert_eq!(bundle, t.home.join("AgentOfficeNotifier.app"));
    assert_eq!(tree(&bundle), tree(&s.notifier_source()));
    let exe = bundle.join("Contents/MacOS/agent-office-notifier");
    assert_eq!(fs::metadata(&exe).unwrap().mode() & 0o777, 0o755);
    assert!(hidden_in_home(t).is_empty(), "no temp copy is left");

    // A newer build replaces it by rename: a helper that is running keeps
    // its old file.
    let mut running = fs::File::open(&exe).unwrap();
    s.build_notifier(b"notifier v2");
    s.install(&mut FakeLaunchctl::default());
    assert_eq!(fs::read(&exe).unwrap(), b"notifier v2");
    let mut old = Vec::new();
    running.read_to_end(&mut old).unwrap();
    assert_eq!(old, b"notifier v1");
    assert!(hidden_in_home(t).is_empty(), "no temp copy is left");

    // With none beside the binary: one warning, and the earlier bundle
    // stays as it was.
    fs::remove_dir_all(s.notifier_source()).unwrap();
    let mut lc = FakeLaunchctl::default();
    let report = s.install(&mut lc);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("AgentOfficeNotifier.app")
            && report.warnings[0].contains("kept"),
        "{:?}",
        report.warnings
    );
    assert_eq!(fs::read(&exe).unwrap(), b"notifier v2");
    assert_eq!(lc.bootstraps(), 1, "install goes on");

    // With none installed either, it says notifications stay off.
    let fresh = Setup::new();
    fs::remove_dir_all(fresh.notifier_source()).unwrap();
    let report = fresh.install(&mut FakeLaunchctl::default());
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("stay off"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn install_goes_on_when_notifier_copy_fails() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    let exe = t
        .notifier_bundle()
        .join("Contents/MacOS/agent-office-notifier");
    // A newer helper that can't be read, so copying it fails part-way.
    s.build_notifier(b"notifier v2");
    let unreadable = s.notifier_source().join("Contents/Info.plist");
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
    fs::write(&s.source, b"binary v2").unwrap();
    let mut lc = FakeLaunchctl::default();
    let result = launchd::install(t, &s.source, Some(&s.path_var()), &mut lc);
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o644)).unwrap();
    let report = result.expect("a failed helper copy doesn't abort install");
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("AgentOfficeNotifier.app"),
        "{:?}",
        report.warnings
    );
    // The rest of install went on, and the earlier helper is kept.
    assert_eq!(fs::read(t.binary()).unwrap(), b"binary v2");
    assert_eq!(lc.bootstraps(), 1);
    assert_eq!(fs::read(&exe).unwrap(), b"notifier v1");
    assert!(hidden_in_home(t).is_empty(), "no temp copy is left");

    // With no earlier helper, the warning doesn't say one was kept.
    let fresh = Setup::new();
    let unreadable = fresh.notifier_source().join("Contents/Info.plist");
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
    let result = launchd::install(
        &fresh.targets,
        &fresh.source,
        Some(&fresh.path_var()),
        &mut FakeLaunchctl::default(),
    );
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o644)).unwrap();
    let report = result.unwrap();
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("AgentOfficeNotifier.app")
            && !report.warnings[0].contains("kept"),
        "{:?}",
        report.warnings
    );
    assert!(fs::symlink_metadata(fresh.targets.notifier_bundle()).is_err());
    assert!(
        hidden_in_home(&fresh.targets).is_empty(),
        "no temp copy is left"
    );
}

/// Clears the immutable flag when dropped, so the temp dir can be removed
/// even if the test fails.
struct Unlock(PathBuf);

impl Drop for Unlock {
    fn drop(&mut self) {
        let _ = StdCommand::new("/usr/bin/chflags")
            .arg("nouchg")
            .arg(&self.0)
            .status();
    }
}

#[test]
fn install_removes_its_copy_when_the_earlier_helper_cannot_move() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    let exe = t
        .notifier_bundle()
        .join("Contents/MacOS/agent-office-notifier");
    s.build_notifier(b"notifier v2");
    // An immutable bundle can't be renamed aside.
    let unlock = Unlock(t.notifier_bundle());
    let locked = StdCommand::new("/usr/bin/chflags")
        .arg("uchg")
        .arg(t.notifier_bundle())
        .status()
        .unwrap();
    assert!(locked.success());
    let mut lc = FakeLaunchctl::default();
    let result = launchd::install(t, &s.source, Some(&s.path_var()), &mut lc);
    drop(unlock);
    let report = result.expect("a helper that can't move doesn't abort install");
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("AgentOfficeNotifier.app")
            && report.warnings[0].contains("kept"),
        "{:?}",
        report.warnings
    );
    assert_eq!(lc.bootstraps(), 1);
    assert_eq!(fs::read(&exe).unwrap(), b"notifier v1");
    assert!(hidden_in_home(t).is_empty(), "no temp copy is left");
}

#[test]
fn uninstall_removes_notifier_bundle_only() {
    let s = Setup::new();
    let t = &s.targets;
    seed_home(t);
    s.install(&mut FakeLaunchctl::default());
    assert!(t.notifier_bundle().is_dir());
    // Someone's file in the home.
    fs::write(t.home.join("notes.txt"), b"keep me").unwrap();

    let report = launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert!(fs::symlink_metadata(t.notifier_bundle()).is_err());
    assert!(report.removed.contains(&t.notifier_bundle()));
    assert_eq!(fs::read(paths::db_path(&t.home)).unwrap(), b"pages");
    assert!(paths::service_json_path(&t.home).exists());
    assert!(paths::lock_path(&t.home).exists());
    assert_eq!(fs::read(t.home.join("notes.txt")).unwrap(), b"keep me");
    assert!(s.notifier_source().is_dir(), "the build is untouched");

    // A bundle path that is a link is left alone.
    let elsewhere = s.tmp.path().join("elsewhere.app");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, t.notifier_bundle()).unwrap();
    let mut lc = FakeLaunchctl::default();
    let report = launchd::uninstall(t, &mut lc).unwrap();
    assert_eq!(report.left_alone, [t.notifier_bundle()]);
    assert!(elsewhere.is_dir());
    assert!(
        !lc.calls.iter().any(|c| c.starts_with("unregister")),
        "a link is never unregistered: {:?}",
        lc.calls
    );
}

#[test]
fn install_registers_the_new_notifier_with_launchservices() {
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl::default();
    s.install(&mut lc);
    let register = format!("register {} present", t.notifier_bundle().display());
    let at = lc.calls.iter().position(|c| *c == register);
    let bootstrap = lc.calls.iter().position(|c| c.starts_with("bootstrap"));
    assert!(
        matches!((at, bootstrap), (Some(r), Some(b)) if r < b),
        "registered once the copy is in place, before the bootstrap: {:?}",
        lc.calls
    );
    assert_eq!(
        lc.calls
            .iter()
            .filter(|c| c.starts_with("register"))
            .count(),
        1
    );
}

#[test]
fn install_warns_and_goes_on_when_registration_fails() {
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl {
        fail_register: true,
        ..Default::default()
    };
    let report = s.install(&mut lc);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("LaunchServices"),
        "{:?}",
        report.warnings
    );
    assert!(t.notifier_bundle().is_dir(), "the new helper is kept");
    assert_eq!(lc.bootstraps(), 1, "install goes on");
}

#[test]
fn install_without_a_notifier_registers_nothing() {
    let s = Setup::new();
    fs::remove_dir_all(s.notifier_source()).unwrap();
    let mut lc = FakeLaunchctl::default();
    s.install(&mut lc);
    assert!(
        !lc.calls.iter().any(|c| c.starts_with("register")),
        "{:?}",
        lc.calls
    );
    assert_eq!(lc.bootstraps(), 1);
}

#[test]
fn uninstall_unregisters_the_notifier_before_removing_it() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    let mut lc = FakeLaunchctl::default();
    launchd::uninstall(t, &mut lc).unwrap();
    assert!(
        lc.calls.contains(&format!(
            "unregister {} present",
            t.notifier_bundle().display()
        )),
        "{:?}",
        lc.calls
    );
    assert!(fs::symlink_metadata(t.notifier_bundle()).is_err());

    // Nothing installed: nothing to unregister.
    let mut lc = FakeLaunchctl::default();
    launchd::uninstall(t, &mut lc).unwrap();
    assert!(
        !lc.calls.iter().any(|c| c.starts_with("unregister")),
        "{:?}",
        lc.calls
    );
}

#[test]
fn uninstall_removes_leftover_notifier_temp_copies() {
    let s = Setup::new();
    let t = &s.targets;
    seed_home(t);
    s.install(&mut FakeLaunchctl::default());
    // Copies an install that was cut short left behind, and look-alikes.
    let tmp_copy = t.home.join(".AgentOfficeNotifier.app.4242.tmp");
    let old_copy = t.home.join(".AgentOfficeNotifier.app.4243.old");
    for dir in [&tmp_copy, &old_copy] {
        fs::create_dir_all(dir.join("Contents/MacOS")).unwrap();
        fs::write(dir.join("Contents/Info.plist"), b"<plist/>").unwrap();
    }
    let not_a_pid = t.home.join(".AgentOfficeNotifier.app.12a.tmp");
    fs::create_dir_all(&not_a_pid).unwrap();
    let a_file = t.home.join(".AgentOfficeNotifier.app.4244.tmp");
    fs::write(&a_file, b"not a folder").unwrap();

    let report = launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert!(!tmp_copy.exists() && !old_copy.exists());
    assert!(report.removed.contains(&tmp_copy), "{:?}", report.removed);
    assert!(report.removed.contains(&old_copy), "{:?}", report.removed);
    assert!(not_a_pid.is_dir());
    assert_eq!(fs::read(&a_file).unwrap(), b"not a folder");
    assert_eq!(fs::read(paths::db_path(&t.home)).unwrap(), b"pages");
}

// ---------------------------------------------------------------------------
// Status

/// `agent-office service status` on `home`, with `HOME` pointed at a
/// temporary folder too.
fn status(home: &Path, ping_timeout_ms: Option<u64>) -> (Value, Duration) {
    let fake_user = home.parent().unwrap().join("user");
    let mut cmd = Command::new(BIN);
    cmd.args(["service", "status"])
        .env("AGENT_OFFICE_HOME", home)
        .env("HOME", &fake_user)
        .env_remove("AGENT_OFFICE_PING_TIMEOUT_MS");
    if let Some(ms) = ping_timeout_ms {
        cmd.env("AGENT_OFFICE_PING_TIMEOUT_MS", ms.to_string());
    }
    let started = Instant::now();
    let out = cmd.output().unwrap();
    let took = started.elapsed();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let line = String::from_utf8(out.stdout).unwrap();
    assert_eq!(line.lines().count(), 1, "{line}");
    (serde_json::from_str(&line).unwrap(), took)
}

#[test]
fn status_without_lock_holder_is_not_running() {
    let tmp = short_tmp();
    let home = tmp.path().join("h");

    // No home at all.
    let (reply, _) = status(&home, None);
    assert_eq!(reply, json!({"state": "not running", "pid": null}));
    assert!(!home.exists(), "status creates nothing");

    // A stale service.json whose pid now belongs to a live process (this
    // test), and a lock file nobody holds.
    fs::create_dir_all(&home).unwrap();
    let stale = json!({"port": 1, "pid": std::process::id()});
    fs::write(paths::service_json_path(&home), stale.to_string()).unwrap();
    fs::write(paths::lock_path(&home), b"").unwrap();
    let (reply, _) = status(&home, None);
    assert_eq!(reply, json!({"state": "not running", "pid": null}));

    // Status only peeked: a service can still take the lock.
    drop(lock::acquire(&paths::lock_path(&home)).unwrap());
}

#[test]
fn status_with_lock_and_ping_ok_is_running() {
    let svc = Service::start();
    let (reply, _) = status(&svc.home, None);
    assert_eq!(
        reply,
        json!({
            "state": "running",
            "pid": svc.pid(),
            "version": agent_office::version::VERSION,
        })
    );
}

/// A home whose lock is held by this test and whose socket accepts
/// connections but never replies, like a service that has stalled.
struct StalledService {
    _tmp: TempDir,
    home: PathBuf,
    _lock: lock::ServiceLock,
}

impl StalledService {
    fn new(with_socket: bool) -> Self {
        let tmp = short_tmp();
        let home = tmp.path().join("h");
        fs::create_dir_all(&home).unwrap();
        let held = lock::acquire(&paths::lock_path(&home)).unwrap();
        let info = json!({"port": 1, "pid": 4242});
        fs::write(paths::service_json_path(&home), info.to_string()).unwrap();
        if with_socket {
            fs::write(paths::token_path(&home), "token").unwrap();
            let listener = UnixListener::bind(paths::socket_path(&home).unwrap()).unwrap();
            thread::spawn(move || {
                let mut open = Vec::new();
                for stream in listener.incoming() {
                    open.push(stream);
                }
            });
        }
        Self {
            _tmp: tmp,
            home,
            _lock: held,
        }
    }
}

#[test]
fn status_with_lock_and_slow_ping_is_running_slow() {
    let stalled = StalledService::new(true);
    let (reply, took) = status(&stalled.home, Some(300));
    assert_eq!(reply, json!({"state": "running (slow)", "pid": 4242}));
    assert!(took >= Duration::from_millis(300), "{took:?}");
    assert!(took < Duration::from_secs(8), "{took:?}");
}

#[test]
fn status_with_lock_but_no_socket_is_never_not_running() {
    let stalled = StalledService::new(false);
    let (reply, _) = status(&stalled.home, Some(300));
    assert_eq!(reply, json!({"state": "running (slow)", "pid": 4242}));
}

/// A home whose lock this test holds and whose socket answers `/ping`
/// with a version of its own, so `status` can't be reporting its own.
#[test]
fn status_reports_the_version_the_ping_answers() {
    let stalled = StalledService::new(false);
    fs::write(paths::token_path(&stalled.home), "token").unwrap();
    let listener = UnixListener::bind(paths::socket_path(&stalled.home).unwrap()).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buf = [0u8; 4096];
            let _ = std::io::Read::read(&mut stream, &mut buf);
            let body = r#"{"ok":true,"version":"9.9.9-fake"}"#;
            let _ = std::io::Write::write_all(
                &mut stream,
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
        }
    });
    let (reply, _) = status(&stalled.home, None);
    assert_eq!(
        reply,
        json!({"state": "running", "pid": 4242, "version": "9.9.9-fake"})
    );
}

// ---------------------------------------------------------------------------
// The plugin

#[test]
fn install_warns_when_plugin_refresh_fails() {
    // A `claude` that exits 1.
    let s = Setup::new();
    let path = std::env::join_paths([
        Path::new("/usr/bin"),
        &s.targets.local_bin,
        &s.fake_claude(1),
    ])
    .unwrap();
    let mut lc = FakeLaunchctl::default();
    let report = launchd::install(&s.targets, &s.source, Some(&path), &mut lc).unwrap();
    assert_eq!(lc.bootstraps(), 1, "install went on");
    assert!(s.targets.home.join("claude-plugin/plugin").is_dir());
    let text = report.warnings.join("\n");
    assert!(text.contains("marketplace update"), "{text}");
    assert!(text.contains("plugin update"), "{text}");
    assert_eq!(s.claude_calls().len(), 2, "both steps ran");
}

#[test]
fn install_warns_when_the_refresh_program_is_missing() {
    // No `claude` on PATH at all.
    let s = Setup::new();
    let path = std::env::join_paths([Path::new("/usr/bin"), &s.targets.local_bin]).unwrap();
    let mut lc = FakeLaunchctl::default();
    let report = launchd::install(&s.targets, &s.source, Some(&path), &mut lc).unwrap();
    assert_eq!(lc.bootstraps(), 1, "install went on");
    assert!(s.targets.home.join("claude-plugin/plugin").is_dir());
    assert_eq!(
        report.warnings,
        [
            "claude was not found on PATH, so Claude Code was not asked to refresh the plugin; \
             run `claude plugin marketplace update agent-office` and \
             `claude plugin update agent-office@agent-office --scope user`"
        ]
    );
}

#[test]
fn install_refreshes_the_plugin_through_claude() {
    let s = Setup::new();
    let report = s.install(&mut FakeLaunchctl::default());
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(
        s.claude_calls(),
        [
            "plugin marketplace update agent-office",
            "plugin update agent-office@agent-office --scope user",
        ]
    );
}

#[test]
fn install_from_release_layout() {
    // The tarball's layout: <tmp>/bin/agent-office, <tmp>/notifier/...
    let s = Setup::new();
    let root = s.tmp.path().join("agent-office-9.9.9");
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::rename(s.tmp.path().join("notifier"), root.join("notifier")).unwrap();
    let source = root.join("bin/agent-office");
    fs::write(&source, b"release binary").unwrap();

    let mut lc = FakeLaunchctl::default();
    let report = launchd::install(&s.targets, &source, Some(&s.path_var()), &mut lc).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(fs::read(s.targets.binary()).unwrap(), b"release binary");
    assert!(s.targets.notifier_bundle().is_dir());
    assert!(
        s.targets
            .home
            .join("claude-plugin/plugin/hooks/hooks.json")
            .is_file()
    );
    assert_eq!(lc.bootstraps(), 1, "the service started");
}

#[test]
fn install_warns_when_plugin_write_fails() {
    let s = Setup::new();
    s.install(&mut FakeLaunchctl::default());
    let plugin = s.targets.home.join("claude-plugin");
    let earlier = tree(&plugin);
    fs::write(s.tmp.path().join("claude.log"), b"").unwrap();

    // A work folder this process would use, in a folder that can't be
    // emptied: the write can't clear the way.
    let work = s
        .targets
        .home
        .join(format!("claude-plugin.tmp-{}", std::process::id()));
    fs::create_dir_all(work.join("sub")).unwrap();
    fs::write(work.join("sub/x"), b"x").unwrap();
    fs::set_permissions(work.join("sub"), fs::Permissions::from_mode(0o500)).unwrap();

    let mut lc = FakeLaunchctl::default();
    let report = launchd::install(&s.targets, &s.source, Some(&s.path_var()), &mut lc).unwrap();
    fs::set_permissions(work.join("sub"), fs::Permissions::from_mode(0o700)).unwrap();

    assert_eq!(lc.bootstraps(), 1, "install went on");
    assert_eq!(
        report.warnings,
        [format!(
            "the plugin could not be written to {} (Permission denied (os error 13)); \
             the earlier copy, if any, was kept, and install went on",
            plugin.display()
        )]
    );
    assert_eq!(tree(&plugin), earlier, "the earlier copy was kept");
    assert!(s.claude_calls().is_empty(), "refresh was skipped");
}

#[test]
fn uninstall_sweeps_plugin_work_folders() {
    let s = Setup::new();
    s.install(&mut FakeLaunchctl::default());
    let work = s.targets.home.join("claude-plugin.tmp-4242");
    fs::create_dir_all(work.join("sub")).unwrap();
    let report = launchd::uninstall(&s.targets, &mut FakeLaunchctl::default()).unwrap();
    assert!(report.removed.contains(&work), "{:?}", report.removed);
    assert!(!work.exists());
}

#[test]
fn install_refreshes_the_plugin_only_after_the_service_started() {
    // The plugin is written, but a bootstrap that fails stops install
    // before any `claude` call can delay it.
    let s = Setup::new();
    let mut lc = FakeLaunchctl {
        bootstrap_failures: VecDeque::from([1]),
        ..Default::default()
    };
    let err = launchd::install(&s.targets, &s.source, Some(&s.path_var()), &mut lc);
    assert!(err.is_err());
    assert!(s.targets.home.join("claude-plugin/plugin").is_dir());
    assert!(s.claude_calls().is_empty(), "{:?}", s.claude_calls());
}
