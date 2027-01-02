//! `service install`, `uninstall` and `status`.
//!
//! These tests never call `launchctl` or `lsregister` and never write under
//! the real `~/Library`, `~/Applications` or `~/.local/bin`: the plist is
//! checked through the pure `render_plist`, install and uninstall run
//! against target paths in a temporary folder with a fake `launchctl` and a
//! fake app tree, and `status` runs on a temporary home.

mod common;

use std::collections::{HashMap, VecDeque};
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
/// The menu's plist file name.
const MENU_PLIST: &str = "local.agent-office.menu.plist";

// ---------------------------------------------------------------------------
// The targets and the plist

/// Targets for a user folder `user`, with the home in its usual place.
fn targets_for(user: &Path) -> Targets {
    Targets::for_user(user, user.join("Library/Application Support/agent-office"))
}

#[test]
fn installed_binary_is_inside_the_app() {
    let user = Path::new("/u/a b");
    let t = targets_for(user);
    assert_eq!(t.applications, user.join("Applications"));
    assert_eq!(t.app(), user.join("Applications/Agent Office.app"));
    assert_eq!(
        t.installed_binary(),
        user.join("Applications/Agent Office.app/Contents/MacOS/agent-office")
    );
    assert_eq!(
        t.app_executable(),
        user.join("Applications/Agent Office.app/Contents/MacOS/Agent Office")
    );
    assert_eq!(
        t.home,
        user.join("Library/Application Support/agent-office")
    );
    assert_eq!(t.logs, user.join("Library/Logs/agent-office"));
    assert_eq!(t.launch_agents, user.join("Library/LaunchAgents"));
    assert_eq!(t.local_bin, user.join(".local/bin"));
    assert_eq!(t.link(), user.join(".local/bin/agent-office"));
    // The older layout, which install moves.
    assert_eq!(t.legacy_bin(), t.home.join("bin/agent-office"));
    assert_eq!(t.legacy_bundle(), t.home.join("AgentOfficeNotifier.app"));
    // No target lies under `<home>/bin`, or in the home at all.
    for target in [
        t.app(),
        t.installed_binary(),
        t.app_executable(),
        t.plist(),
        t.link(),
    ] {
        assert!(!target.starts_with(&t.home), "{}", target.display());
    }
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's plutil")]
fn plist_has_label_runatload_keepalive_throttle_and_logs() {
    let user = Path::new("/home/a & b");
    let t = Targets {
        logs: PathBuf::from("/logs/agent-office"),
        ..targets_for(user)
    };
    let plist = launchd::render_plist(&t, "/opt/tools/bin:/usr/bin");

    // Plain text checks, including XML escaping of the paths.
    assert!(plist.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(plist.contains("<string>local.agent-office</string>"));
    assert!(plist.contains(
        "<string>/home/a &amp; b/Applications/Agent Office.app/Contents/MacOS/agent-office</string>"
    ));
    assert!(!plist.contains("a & b"));

    // Structural checks: let macOS parse it.
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("local.agent-office.plist");
    fs::write(&file, &plist).unwrap();
    assert_eq!(
        parse_plist(&file),
        json!({
            "Label": "local.agent-office",
            "ProgramArguments": [
                "/home/a & b/Applications/Agent Office.app/Contents/MacOS/agent-office",
                "service",
                "run",
            ],
            "AssociatedBundleIdentifiers": ["local.agent-office.notify"],
            "EnvironmentVariables": {
                "AGENT_OFFICE_HOME": "/home/a & b/Library/Application Support/agent-office",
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

/// The plist at `file`, as macOS parses it.
fn parse_plist(file: &Path) -> Value {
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
    serde_json::from_slice(&out.stdout).unwrap()
}

/// The plist's `EnvironmentVariables`, as macOS parses the file.
fn plist_env(file: &Path) -> Value {
    parse_plist(file)["EnvironmentVariables"].clone()
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's plutil")]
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
    let t = targets_for(Path::new("/home/a"));
    let path = "/opt/tools/bin:/usr/bin";
    let current = launchd::render_plist(&t, path);
    assert!(!launchd::plist_outdated(Some(&current), &t, path));
    // Missing, written for another PATH, or from a build that wrote none.
    assert!(launchd::plist_outdated(None, &t, path));
    let other = launchd::render_plist(&t, "/usr/bin");
    assert!(launchd::plist_outdated(Some(&other), &t, path));
    let without_path: String = current
        .lines()
        .filter(|l| !l.contains("<key>PATH</key>") && !l.contains(path))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(!without_path.contains("PATH"));
    assert!(launchd::plist_outdated(Some(&without_path), &t, path));
    // One that ran the binary from the older layout.
    let older = current.replace(
        &t.installed_binary().display().to_string(),
        &t.legacy_bin().display().to_string(),
    );
    assert_ne!(older, current);
    assert!(launchd::plist_outdated(Some(&older), &t, path));
}

// ---------------------------------------------------------------------------
// Install and uninstall, against temporary targets and a fake launchctl

/// Records every call and wait; never runs `launchctl` or `lsregister` and
/// never sleeps.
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
    /// How many `is_label_loaded` checks say each label's job is still
    /// there (`usize::MAX`: always); a label not named is not loaded.
    label_checks: HashMap<String, usize>,
    /// Plists whose bootstrap fails with exit 1.
    fail_bootstrap_of: Vec<PathBuf>,
    /// Labels whose job is not loaded for that many `is_label_loaded`
    /// checks, then loaded (someone else loaded it meanwhile).
    label_loaded_after: HashMap<String, usize>,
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
        if self.fail_bootstrap_of.iter().any(|p| p == plist) {
            return Err(LaunchctlError {
                exit: Some(1),
                detail: "bootstrap failed: 1".into(),
            });
        }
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

    fn bootout_label(&mut self, label: &str) -> Result<(), LaunchctlError> {
        self.calls.push(format!("bootout_label {label}"));
        if self.fail_bootout {
            return Err(LaunchctlError {
                exit: Some(3),
                detail: "not loaded".into(),
            });
        }
        Ok(())
    }

    fn is_label_loaded(&mut self, label: &str) -> bool {
        self.calls.push(format!("is_label_loaded {label}"));
        if let Some(n) = self.label_loaded_after.get_mut(label) {
            if *n == 0 {
                return true;
            }
            *n -= 1;
            return false;
        }
        match self.label_checks.get_mut(label) {
            Some(n) if *n == usize::MAX => true,
            Some(n) if *n > 0 => {
                *n -= 1;
                true
            }
            _ => false,
        }
    }

    fn kickstart(&mut self, label: &str, kill: bool) -> Result<(), LaunchctlError> {
        let k = if kill { "-k " } else { "" };
        self.calls.push(format!("kickstart {k}{label}"));
        Ok(())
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
    /// A fake whose job for `label` is loaded for every check.
    fn with_loaded(label: &str) -> Self {
        Self {
            label_checks: HashMap::from([(label.to_owned(), usize::MAX)]),
            ..Default::default()
        }
    }

    /// The bootstraps of the service's plist (the menu's are left out).
    fn bootstraps(&self) -> usize {
        self.calls
            .iter()
            .filter(|c| c.starts_with("bootstrap") && !c.ends_with(MENU_PLIST))
            .count()
    }

    fn position(&self, call: &str) -> Option<usize> {
        self.calls.iter().position(|c| c == call)
    }
}

struct Setup {
    tmp: TempDir,
    targets: Targets,
    /// A built app, as `build.sh` leaves it.
    source_app: PathBuf,
    /// Its `Contents/MacOS/agent-office`, the binary install runs as.
    source: PathBuf,
}

/// Writes a fake app at `app`: its `Info.plist`, the main executable
/// holding `menu`, and the `agent-office` binary holding `binary`.
fn build_app(app: &Path, binary: &[u8], menu: &[u8]) {
    let macos = app.join("Contents/MacOS");
    fs::create_dir_all(&macos).unwrap();
    fs::create_dir_all(app.join("Contents/Resources")).unwrap();
    fs::write(app.join("Contents/Info.plist"), info_plist(launchd::APP_ID)).unwrap();
    fs::write(app.join("Contents/Resources/AppIcon.icns"), b"icns").unwrap();
    for (name, bytes) in [("agent-office", binary), ("Agent Office", menu)] {
        let exe = macos.join(name);
        fs::write(&exe, bytes).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// An app's `Info.plist` naming `id`, as `build.sh` leaves it.
fn info_plist(id: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n\
         \t<key>CFBundleExecutable</key>\n\t<string>Agent Office</string>\n\
         \t<key>CFBundleIdentifier</key>\n\t<string>{id}</string>\n</dict>\n</plist>\n"
    )
}

/// Writes an app at `app` that is not ours: `Info.plist` names another id
/// (or, with `None`, there is none).
fn foreign_app(app: &Path, id: Option<&str>) {
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::write(app.join("Contents/MacOS/Agent Office"), b"someone else's").unwrap();
    if let Some(id) = id {
        fs::write(app.join("Contents/Info.plist"), info_plist(id)).unwrap();
    }
}

impl Setup {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let targets = targets_for(&tmp.path().join("user"));
        let source_app = tmp.path().join("build/Agent Office.app");
        build_app(&source_app, b"binary v1", b"menu v1");
        let source = source_app.join("Contents/MacOS/agent-office");
        Self {
            tmp,
            targets,
            source_app,
            source,
        }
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
        self.install_from(&self.source, lc)
    }

    fn install_from(&self, source: &Path, lc: &mut FakeLaunchctl) -> launchd::InstallReport {
        launchd::install(&self.targets, source, Some(&self.path_var()), lc).unwrap()
    }

    /// The older layout: `<home>/bin/agent-office`, an install's temp
    /// file beside it, `<home>/AgentOfficeNotifier.app` and a temp copy of
    /// it.
    fn legacy_layout(&self) {
        let t = &self.targets;
        let bin = t.legacy_bin();
        fs::create_dir_all(bin.parent().unwrap()).unwrap();
        fs::write(&bin, b"old binary").unwrap();
        fs::write(bin.with_file_name(".agent-office.4242.tmp"), b"partial").unwrap();
        for bundle in [
            t.legacy_bundle(),
            t.home.join(".AgentOfficeNotifier.app.4242.tmp"),
        ] {
            fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
            fs::write(bundle.join("Contents/Info.plist"), b"<plist/>").unwrap();
        }
    }
}

/// The names in `dir` that start with a dot (temp names).
fn hidden_in(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect()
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

#[test]
fn install_copies_app_into_applications() {
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl::default();
    let report = s.install(&mut lc);

    assert_eq!(tree(&t.app()), tree(&s.source_app));
    assert_eq!(report.app, t.app());
    assert_eq!(report.binary, t.installed_binary());
    for exe in [t.installed_binary(), t.app_executable()] {
        assert_eq!(fs::metadata(&exe).unwrap().mode() & 0o777, 0o755);
    }
    assert!(
        hidden_in(&t.applications).is_empty(),
        "no temp copy is left"
    );
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(s.source_app.is_dir(), "the build is untouched");
    // Registered once in place, before the service was bootstrapped, and
    // the menu's job after it.
    assert_eq!(
        lc.calls,
        [
            format!("register {} present", t.app().display()),
            "bootout".to_owned(),
            "is_loaded".to_owned(),
            format!("bootstrap {}", t.plist().display()),
            format!("bootout_label {}", launchd::MENU_LABEL),
            format!("is_label_loaded {}", launchd::MENU_LABEL),
            format!("bootstrap {}", t.menu_plist().display()),
        ]
    );

    // A newer build replaces it by rename: a running service keeps its
    // open file, and no temp copy is left.
    let mut running = fs::File::open(t.installed_binary()).unwrap();
    let old_inode = running.metadata().unwrap().ino();
    build_app(&s.source_app, b"binary v2", b"menu v2");
    s.install(&mut FakeLaunchctl::default());
    assert_eq!(fs::read(t.installed_binary()).unwrap(), b"binary v2");
    assert_eq!(fs::read(t.app_executable()).unwrap(), b"menu v2");
    assert_ne!(fs::metadata(t.installed_binary()).unwrap().ino(), old_inode);
    let mut old = Vec::new();
    running.read_to_end(&mut old).unwrap();
    assert_eq!(old, b"binary v1", "the open file was not overwritten");
    assert!(
        hidden_in(&t.applications).is_empty(),
        "no temp copy is left"
    );

    // Leftover temp copies from a cut-short install are swept; look-alikes
    // stay, and so does the copy of a process still running (a service
    // staging an update).
    let leftover = t
        .applications
        .join(format!(".Agent Office.app.{}.tmp", dead_pid()));
    build_app(&leftover, b"partial", b"partial");
    let not_a_pid = t.applications.join(".Agent Office.app.12a.tmp");
    fs::create_dir_all(&not_a_pid).unwrap();
    // SAFETY: getppid has no preconditions and cannot fail.
    let alive = unsafe { libc::getppid() };
    let staging = t
        .applications
        .join(format!(".Agent Office.app.{alive}.tmp"));
    build_app(&staging, b"staging", b"staging");
    s.install(&mut FakeLaunchctl::default());
    assert!(!leftover.exists());
    assert!(not_a_pid.is_dir());
    assert!(staging.is_dir(), "a live process's copy is left alone");
    fs::remove_dir_all(&staging).unwrap();

    // A failed registration warns, and install goes on.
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
    assert_eq!(lc.bootstraps(), 1, "install goes on");
}

/// The pid of a process that has exited.
fn dead_pid() -> u32 {
    let mut child = StdCommand::new("/usr/bin/true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

#[test]
fn install_in_place_copies_nothing() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    let inode = fs::metadata(t.installed_binary()).unwrap().ino();
    fs::remove_file(t.plist()).unwrap();
    fs::remove_file(t.link()).unwrap();

    let mut lc = FakeLaunchctl::default();
    let report = s.install_from(&t.installed_binary(), &mut lc);
    assert_eq!(fs::metadata(t.installed_binary()).unwrap().ino(), inode);
    assert!(hidden_in(&t.applications).is_empty());
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    // The plist, link and job, as usual.
    assert!(t.plist().is_file());
    assert_eq!(fs::read_link(t.link()).unwrap(), t.installed_binary());
    assert_eq!(report.link, LinkOutcome::Created);
    assert!(
        lc.position(&format!("register {} present", t.app().display()))
            < lc.position(&format!("bootstrap {}", t.plist().display()))
    );
    assert_eq!(lc.bootstraps(), 1);
}

#[test]
fn install_via_link_uses_installed_app() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    let inode = fs::metadata(t.installed_binary()).unwrap().ino();

    // `agent-office service install` run through `~/.local/bin`.
    let mut lc = FakeLaunchctl::default();
    let report = s.install_from(&t.link(), &mut lc);
    assert_eq!(fs::metadata(t.installed_binary()).unwrap().ino(), inode);
    assert!(hidden_in(&t.applications).is_empty());
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.link, LinkOutcome::AlreadyOurs);
    assert_eq!(lc.bootstraps(), 1);
}

#[test]
fn install_from_bare_binary_exits_1() {
    let s = Setup::new();
    let t = &s.targets;
    let bare = s.tmp.path().join("target/release/agent-office");
    fs::create_dir_all(bare.parent().unwrap()).unwrap();
    fs::write(&bare, b"binary").unwrap();
    // Not in `Contents/MacOS/` of an app, nor in an app at all.
    let resources = s.source_app.join("Contents/Resources/agent-office");
    fs::write(&resources, b"binary").unwrap();
    let not_an_app = s
        .tmp
        .path()
        .join("build/Agent Office/Contents/MacOS/agent-office");
    fs::create_dir_all(not_an_app.parent().unwrap()).unwrap();
    fs::write(&not_an_app, b"binary").unwrap();

    for source in [&bare, &resources, &not_an_app] {
        let mut lc = FakeLaunchctl::default();
        let err = launchd::install(t, source, Some(&s.path_var()), &mut lc).unwrap_err();
        // The CLI prints it as `{code, detail}` and exits 1.
        assert_eq!(err.code(), "io");
        let detail =
            std::error::Error::source(&err).map_or_else(|| err.to_string(), |c| c.to_string());
        assert!(detail.contains("macos/notifier/build.sh"), "{detail}");
        // Nothing written, nothing run.
        assert!(lc.calls.is_empty(), "{:?}", lc.calls);
        for dir in [
            &t.home,
            &t.applications,
            &t.launch_agents,
            &t.local_bin,
            &t.logs,
        ] {
            assert!(!dir.exists(), "{} was made", dir.display());
        }
    }

    // The command itself: the debug build in `target/` is a bare binary,
    // refused before it writes anything or runs `launchctl`.
    let user = s.tmp.path().join("cli-user");
    let home = s.tmp.path().join("cli-home");
    let path = s.tmp.path().join("cli-path");
    fs::create_dir_all(&user).unwrap();
    fs::create_dir_all(&path).unwrap();
    let out = Command::new(BIN)
        .args(["service", "install"])
        .env("HOME", &user)
        .env("AGENT_OFFICE_HOME", &home)
        .env("PATH", &path)
        .env_remove("AGENT_OFFICE_TEST_HOOKS")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    let line: Value = serde_json::from_str(err.lines().last().unwrap_or_default())
        .unwrap_or_else(|_| panic!("stderr: {err}"));
    assert_eq!(line["code"], "io", "{line}");
    assert!(
        line["detail"]
            .as_str()
            .unwrap()
            .contains("macos/notifier/build.sh"),
        "{line}"
    );
    assert!(out.stdout.is_empty());
    assert!(!home.exists(), "the home was made");
    assert_eq!(
        fs::read_dir(&user).unwrap().count(),
        0,
        "something was made in HOME"
    );
    assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's xattr")]
fn install_warns_on_quarantined_app() {
    let s = Setup::new();
    let t = &s.targets;
    let set = StdCommand::new("/usr/bin/xattr")
        .args(["-w", "com.apple.quarantine", "0081;00000000;Safari;"])
        .arg(&s.source_app)
        .status()
        .unwrap();
    assert!(set.success());
    let mut lc = FakeLaunchctl::default();
    let report = s.install(&mut lc);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    let warning = &report.warnings[0];
    assert!(warning.contains("com.apple.quarantine"), "{warning}");
    assert!(
        warning.starts_with(&format!(
            "{} carries",
            fs::canonicalize(&s.source_app).unwrap().display()
        )),
        "{warning}"
    );
    assert!(t.installed_binary().is_file());
    assert_eq!(lc.bootstraps(), 1, "it installs as usual");

    // Only the installed app carries the mark: the warning names it (here
    // as the app install runs from, by its resolved path).
    let cleared = StdCommand::new("/usr/bin/xattr")
        .args(["-d", "com.apple.quarantine"])
        .arg(&s.source_app)
        .status()
        .unwrap();
    assert!(cleared.success());
    let set = StdCommand::new("/usr/bin/xattr")
        .args(["-w", "com.apple.quarantine", "0081;00000000;Safari;"])
        .arg(t.app())
        .status()
        .unwrap();
    assert!(set.success());
    let report = s.install_from(&t.installed_binary(), &mut FakeLaunchctl::default());
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    let warning = &report.warnings[0];
    assert!(
        warning.starts_with(&format!(
            "{} carries",
            fs::canonicalize(t.app()).unwrap().display()
        )),
        "{warning}"
    );
}

#[test]
fn install_links_and_loads_both_jobs() {
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl::default();
    let report = s.install(&mut lc);

    assert_eq!(fs::read_link(t.link()).unwrap(), t.installed_binary());
    assert_eq!(report.link, LinkOutcome::Created);
    assert_eq!(
        fs::read_to_string(t.plist()).unwrap(),
        launchd::render_plist(t, s.path_var().to_str().unwrap())
    );
    assert_eq!(report.plist, t.plist());
    assert!(t.logs.is_dir());
    assert_eq!(
        fs::metadata(&t.home).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::read_to_string(t.menu_plist()).unwrap(),
        launchd::render_menu_plist(t)
    );
    // Each job was booted out, then bootstrapped: the service's first.
    let bootout = lc.position("bootout").unwrap();
    let bootstrap = lc
        .position(&format!("bootstrap {}", t.plist().display()))
        .unwrap();
    let menu_bootout = lc
        .position(&format!("bootout_label {}", launchd::MENU_LABEL))
        .unwrap();
    let menu_bootstrap = lc
        .position(&format!("bootstrap {}", t.menu_plist().display()))
        .unwrap();
    assert!(bootout < bootstrap, "{:?}", lc.calls);
    assert!(bootstrap < menu_bootout, "{:?}", lc.calls);
    assert!(menu_bootout < menu_bootstrap, "{:?}", lc.calls);
    assert!(lc.sleeps.is_empty());
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    // Again: our link is kept as it is.
    let report = s.install(&mut FakeLaunchctl::default());
    assert_eq!(report.link, LinkOutcome::AlreadyOurs);
    assert_eq!(fs::read_link(t.link()).unwrap(), t.installed_binary());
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
fn install_keeps_foreign_link() {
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
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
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

/// The home's data, untouched.
fn assert_data_kept(t: &Targets) {
    assert_eq!(fs::read(paths::db_path(&t.home)).unwrap(), b"pages");
    assert!(paths::service_json_path(&t.home).exists());
    assert!(paths::lock_path(&t.home).exists());
}

#[test]
fn install_moves_legacy_layout() {
    let s = Setup::new();
    let t = &s.targets;
    seed_home(t);
    s.legacy_layout();
    fs::create_dir_all(&t.local_bin).unwrap();
    symlink(t.legacy_bin(), t.link()).unwrap();

    let mut lc = FakeLaunchctl::default();
    let report = s.install(&mut lc);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    // The old bundle was unregistered after the app was in place, and
    // before the job was loaded.
    let register = lc
        .position(&format!("register {} present", t.app().display()))
        .unwrap();
    let unregister = lc
        .position(&format!(
            "unregister {} present",
            t.legacy_bundle().display()
        ))
        .unwrap();
    let bootstrap = lc
        .position(&format!("bootstrap {}", t.plist().display()))
        .unwrap();
    assert!(
        register < unregister && unregister < bootstrap,
        "{:?}",
        lc.calls
    );
    // Gone: the binary, its temp file and its folder, the bundle and its
    // temp copy.
    assert!(!t.legacy_bin().parent().unwrap().exists());
    assert!(fs::symlink_metadata(t.legacy_bundle()).is_err());
    assert!(hidden_in(&t.home).is_empty(), "{:?}", hidden_in(&t.home));
    // The link points into the app; the data is still there.
    assert_eq!(fs::read_link(t.link()).unwrap(), t.installed_binary());
    assert_eq!(report.link, LinkOutcome::Replaced);
    assert_data_kept(t);

    // Someone's file in `<home>/bin` keeps the folder and the file.
    s.legacy_layout();
    let theirs = t.legacy_bin().with_file_name("notes.txt");
    fs::write(&theirs, b"keep me").unwrap();
    s.install(&mut FakeLaunchctl::default());
    assert!(!t.legacy_bin().exists());
    assert_eq!(fs::read(&theirs).unwrap(), b"keep me");
    assert!(fs::symlink_metadata(t.legacy_bundle()).is_err());

    // A `<home>/bin` that is a link to elsewhere is left alone.
    fs::remove_dir_all(t.legacy_bin().parent().unwrap()).unwrap();
    let elsewhere = s.tmp.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("agent-office"), b"not ours").unwrap();
    symlink(&elsewhere, t.legacy_bin().parent().unwrap()).unwrap();
    s.install(&mut FakeLaunchctl::default());
    assert_eq!(
        fs::read(elsewhere.join("agent-office")).unwrap(),
        b"not ours"
    );
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's chflags")]
fn install_removes_its_copy_when_the_app_cannot_be_swapped() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    build_app(&s.source_app, b"binary v2", b"menu v2");
    // An immutable app can't be swapped.
    let unlock = lock(t.app());
    let mut lc = FakeLaunchctl::default();
    let result = launchd::install(t, &s.source, Some(&s.path_var()), &mut lc);
    drop(unlock);
    assert!(
        result.is_err(),
        "install stops when the app can't be placed"
    );
    assert_eq!(fs::read(t.installed_binary()).unwrap(), b"binary v1");
    assert!(
        hidden_in(&t.applications).is_empty(),
        "no temp copy is left"
    );
    assert!(
        !lc.calls.iter().any(|c| c.starts_with("bootstrap")),
        "{:?}",
        lc.calls
    );
}

#[test]
fn install_refuses_an_app_that_is_not_ours() {
    for id in [Some("com.example.other"), None] {
        let s = Setup::new();
        let t = &s.targets;
        foreign_app(&t.app(), id);
        let before = tree(&t.app());
        let mut lc = FakeLaunchctl::default();
        let err = launchd::install(t, &s.source, Some(&s.path_var()), &mut lc).unwrap_err();
        assert_eq!(err.code(), "io", "{id:?}");
        let detail =
            std::error::Error::source(&err).map_or_else(|| err.to_string(), |c| c.to_string());
        assert!(detail.contains(launchd::APP_ID), "{id:?}: {detail}");
        // Nothing written or run, and the other app untouched.
        assert_eq!(tree(&t.app()), before, "{id:?}");
        assert!(lc.calls.is_empty(), "{id:?}: {:?}", lc.calls);
        assert!(!t.home.exists(), "{id:?}");
        assert!(!t.launch_agents.exists(), "{id:?}");
        assert!(fs::symlink_metadata(t.link()).is_err(), "{id:?}");
        assert!(hidden_in(&t.applications).is_empty(), "{id:?}");
    }
}

#[test]
fn uninstall_leaves_an_app_that_is_not_ours() {
    for id in [Some("com.example.other"), None] {
        let s = Setup::new();
        let t = &s.targets;
        s.install(&mut FakeLaunchctl::default());
        fs::remove_dir_all(t.app()).unwrap();
        foreign_app(&t.app(), id);
        let before = tree(&t.app());
        let mut lc = FakeLaunchctl::default();
        let report = launchd::uninstall(t, &mut lc).unwrap();
        assert_eq!(tree(&t.app()), before, "{id:?}");
        assert!(
            report.left_alone.contains(&t.app()),
            "{id:?}: {:?}",
            report.left_alone
        );
        assert!(!report.removed.contains(&t.app()), "{id:?}");
        assert!(
            !lc.calls.iter().any(|c| c.starts_with("unregister")),
            "{id:?}: {:?}",
            lc.calls
        );
        // The rest is uninstalled as usual.
        assert!(!t.plist().exists(), "{id:?}");
    }
}

/// Clears the immutable flag when dropped, so the temp dir can be removed
/// even if the test fails.
struct Unlock(PathBuf);

/// Keeps `path` from being changed or replaced until the guard is dropped.
fn lock(path: PathBuf) -> Unlock {
    let locked = StdCommand::new("/usr/bin/chflags")
        .arg("uchg")
        .arg(&path)
        .status()
        .unwrap();
    assert!(locked.success());
    Unlock(path)
}

impl Drop for Unlock {
    fn drop(&mut self) {
        let _ = StdCommand::new("/usr/bin/chflags")
            .arg("nouchg")
            .arg(&self.0)
            .status();
    }
}

#[test]
fn uninstall_removes_app_and_keeps_data() {
    let s = Setup::new();
    let t = &s.targets;
    seed_home(t);
    s.install(&mut FakeLaunchctl::default());
    // A temp copy a cut-short install left, and an older layout.
    let leftover = t.applications.join(".Agent Office.app.4242.tmp");
    build_app(&leftover, b"partial", b"partial");
    s.legacy_layout();
    // Someone's things beside ours.
    fs::write(t.home.join("notes.txt"), b"keep me").unwrap();
    let other_app = t.applications.join("Other.app");
    fs::create_dir_all(&other_app).unwrap();

    let mut lc = FakeLaunchctl {
        fail_bootout: true,
        ..Default::default()
    };
    let report = launchd::uninstall(t, &mut lc).unwrap();
    // The menu's job first, then the service's, then the app.
    assert_eq!(
        lc.calls,
        [
            format!("bootout_label {}", launchd::MENU_LABEL),
            "bootout".to_owned(),
            format!("unregister {} present", t.app().display()),
            format!("unregister {} present", t.legacy_bundle().display()),
        ]
    );
    assert!(lc.sleeps.is_empty());
    assert!(!t.menu_plist().exists());
    assert!(!t.plist().exists());
    assert!(fs::symlink_metadata(t.link()).is_err());
    assert!(fs::symlink_metadata(t.app()).is_err());
    assert!(!leftover.exists());
    assert!(!t.legacy_bin().parent().unwrap().exists());
    assert!(fs::symlink_metadata(t.legacy_bundle()).is_err());
    assert!(hidden_in(&t.home).is_empty(), "{:?}", hidden_in(&t.home));
    assert_data_kept(t);
    assert_eq!(fs::read(t.home.join("notes.txt")).unwrap(), b"keep me");
    assert!(other_app.is_dir());
    assert!(t.logs.is_dir(), "logs are kept");
    assert!(s.source_app.is_dir(), "the build is untouched");
    assert_eq!(
        &report.removed[..4],
        [t.menu_plist(), t.plist(), t.link(), t.app()]
    );
    assert!(report.removed.contains(&leftover), "{:?}", report.removed);
    assert!(
        report.removed.contains(&t.legacy_bundle()),
        "{:?}",
        report.removed
    );
    assert!(report.left_alone.is_empty(), "{:?}", report.left_alone);

    // An app path that is a link is left alone, and never unregistered.
    let elsewhere = s.tmp.path().join("elsewhere.app");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, t.app()).unwrap();
    let mut lc = FakeLaunchctl::default();
    let report = launchd::uninstall(t, &mut lc).unwrap();
    assert_eq!(report.left_alone, [t.app()]);
    assert!(elsewhere.is_dir());
    assert!(
        !lc.calls.iter().any(|c| c.starts_with("unregister")),
        "{:?}",
        lc.calls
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
    assert!(fs::symlink_metadata(t.app()).is_err());

    // A regular file at the link path is left alone too.
    fs::remove_file(t.link()).unwrap();
    fs::write(t.link(), b"mine").unwrap();
    launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert_eq!(fs::read(t.link()).unwrap(), b"mine");

    // A link to the older layout's binary is ours.
    fs::remove_file(t.link()).unwrap();
    symlink(t.legacy_bin(), t.link()).unwrap();
    launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert!(fs::symlink_metadata(t.link()).is_err());
}

#[test]
fn uninstall_removes_a_relative_link_to_our_binary() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    fs::remove_file(t.link()).unwrap();
    // `~/.local/bin` -> `../../Applications/Agent Office.app/Contents/MacOS/agent-office`
    symlink(
        "../../Applications/Agent Office.app/Contents/MacOS/agent-office",
        t.link(),
    )
    .unwrap();

    launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert!(fs::symlink_metadata(t.link()).is_err());
}

#[test]
fn uninstall_refuses_another_homes_service() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    // An uninstall run for another home (`AGENT_OFFICE_HOME` set to a
    // scratch folder) while this home's service is installed.
    let other = Targets {
        home: s.tmp.path().join("other-home"),
        ..t.clone()
    };
    let before = tree(&t.launch_agents);
    let mut lc = FakeLaunchctl::default();
    let err = launchd::uninstall(&other, &mut lc).unwrap_err();
    assert_eq!(err.code(), "io");
    let detail = std::error::Error::source(&err).map_or_else(|| err.to_string(), |c| c.to_string());
    assert!(detail.contains("nothing was uninstalled"), "{detail}");
    assert!(lc.calls.is_empty(), "{:?}", lc.calls);
    assert_eq!(tree(&t.launch_agents), before);
    assert!(t.installed_binary().is_file());
    assert!(fs::symlink_metadata(t.link()).is_ok());

    // Run for its own home, it goes through.
    launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert!(!t.plist().exists());
    assert!(fs::symlink_metadata(t.app()).is_err());
}

#[test]
fn uninstall_with_nothing_installed_succeeds() {
    let s = Setup::new();
    let report = launchd::uninstall(&s.targets, &mut FakeLaunchctl::default()).unwrap();
    assert!(report.removed.is_empty());
    assert!(!s.targets.home.exists(), "uninstall creates nothing");
    assert!(
        !s.targets.applications.exists(),
        "uninstall creates nothing"
    );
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
fn install_writes_codex_plugins() {
    let s = Setup::new();
    // A `codex` that leaves a mark when it runs.
    let bin = s.tmp.path().join("codexbin");
    let mark = s.tmp.path().join("codex-ran");
    fs::create_dir_all(&bin).unwrap();
    let script = format!("#!/bin/sh\ntouch '{}'\n", mark.display());
    fs::write(bin.join("codex"), script).unwrap();
    fs::set_permissions(bin.join("codex"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut path = bin.into_os_string();
    path.push(":");
    path.push(s.path_var());

    let mut lc = FakeLaunchctl::default();
    let report = launchd::install(&s.targets, &s.source, Some(&path), &mut lc).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let root = s.targets.home.join("codex-plugins");
    let read = |rel: &str| -> Value {
        serde_json::from_slice(&fs::read(root.join(rel)).unwrap()).unwrap()
    };
    let market = read(".agents/plugins/marketplace.json");
    assert_eq!(market["name"], "agent-office-codex");
    let plugins = market["plugins"].as_array().unwrap();
    let mut listed = Vec::new();
    for plugin in plugins {
        // Each entry's folder holds the plugin it names.
        let folder = plugin["source"]["path"].as_str().unwrap();
        let manifest = read(&format!("{folder}/.codex-plugin/plugin.json"));
        assert_eq!(manifest["name"], plugin["name"]);
        listed.push((
            manifest["name"].as_str().unwrap().to_owned(),
            manifest["version"].as_str().unwrap().to_owned(),
        ));
    }
    let version = agent_office::version::VERSION;
    assert_eq!(
        listed,
        [
            ("agent-office-hooks".to_owned(), "1.0.0".to_owned()),
            ("agent-office".to_owned(), version.to_owned()),
        ]
    );
    assert!(!mark.exists(), "install ran codex");
}

#[test]
fn install_from_release_layout() {
    // The tarball's layout: <tmp>/agent-office-<v>/Agent Office.app, beside
    // the licence and notices.
    let s = Setup::new();
    let root = s.tmp.path().join("agent-office-9.9.9");
    let app = root.join("Agent Office.app");
    build_app(&app, b"release binary", b"release menu");
    fs::write(root.join("LICENSE"), b"licence").unwrap();
    fs::write(root.join("THIRD-PARTY-NOTICES.md"), b"notices").unwrap();
    let source = app.join("Contents/MacOS/agent-office");

    let mut lc = FakeLaunchctl::default();
    let report = launchd::install(&s.targets, &source, Some(&s.path_var()), &mut lc).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(tree(&s.targets.app()), tree(&app));
    assert_eq!(
        fs::read(s.targets.installed_binary()).unwrap(),
        b"release binary"
    );
    assert_eq!(
        fs::read_link(s.targets.link()).unwrap(),
        s.targets.installed_binary()
    );
    assert!(s.targets.plist().is_file());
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
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's chflags")]
fn install_goes_on_when_one_integration_fails() {
    // A file that can't be replaced is where the plugin folder goes.
    let s = Setup::new();
    let plugin = s.targets.home.join("claude-plugin");
    fs::create_dir_all(&s.targets.home).unwrap();
    fs::write(&plugin, b"in the way").unwrap();
    let unlock = lock(plugin.clone());
    let mut lc = FakeLaunchctl::default();
    let report = launchd::install(&s.targets, &s.source, Some(&s.path_var()), &mut lc);
    drop(unlock);

    let report = report.expect("install went on");
    assert_eq!(lc.bootstraps(), 1);
    assert_eq!(
        report.warnings,
        [format!(
            "the plugin could not be written to {} (Operation not permitted (os error 1)); \
             the earlier copy, if any, was kept, and install went on",
            plugin.display()
        )]
    );
    assert_eq!(fs::read(&plugin).unwrap(), b"in the way");
    assert!(s.claude_calls().is_empty(), "refresh was skipped");
}

#[test]
fn uninstall_sweeps_plugin_work_folders() {
    let s = Setup::new();
    s.install(&mut FakeLaunchctl::default());
    let work = ["claude-plugin.tmp-4242", "codex-plugins.tmp-4242"];
    let work = work.map(|name| s.targets.home.join(name));
    for folder in &work {
        fs::create_dir_all(folder.join("sub")).unwrap();
    }
    let report = launchd::uninstall(&s.targets, &mut FakeLaunchctl::default()).unwrap();
    for folder in &work {
        assert!(report.removed.contains(folder), "{:?}", report.removed);
        assert!(!folder.exists());
    }
    // What was installed stays: the hosts still read it.
    for kept in ["claude-plugin/plugin", "codex-plugins/agent-office"] {
        assert!(s.targets.home.join(kept).is_dir(), "{kept}");
    }
}

#[test]
fn uninstall_reports_a_work_folder_it_cannot_remove() {
    let s = Setup::new();
    s.install(&mut FakeLaunchctl::default());
    let sub = s.targets.home.join("claude-plugin.tmp-4242/sub");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("x"), b"x").unwrap();
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o500)).unwrap();
    let outcome = launchd::uninstall(&s.targets, &mut FakeLaunchctl::default());
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o700)).unwrap();
    match outcome {
        Err(ao_core::Error::Io(e)) => {
            assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
        }
        other => panic!("the failure wasn't reported: {other:?}"),
    }
    // It is the last step: the rest is gone, and the integration is kept.
    assert!(!s.targets.app().exists());
    assert!(!s.targets.plist().exists());
    assert!(s.targets.home.join("claude-plugin/plugin").is_dir());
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

#[test]
fn release_install_keeps_previous_for_its_own_update() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    let kept = t.home.join("updates/previous/Agent Office.app");
    let keep = || build_app(&kept, b"previous", b"previous");
    let state = |to: &str| {
        json!({"from": "0.1.0", "to": to, "started_ms": 5, "auto": false,
               "from_schema": 9, "starts": 0})
    };
    let write_state = |state: Value| {
        fs::write(t.home.join("update-state.json"), state.to_string()).unwrap();
    };

    // The CLI's own path ran this install for its update: the state file
    // names this build as `to` with `from_schema`. The kept copy stays,
    // and the new service arms.
    keep();
    write_state(state(agent_office::version::VERSION));
    s.install(&mut FakeLaunchctl::default());
    assert!(kept.is_dir());
    let armed = agent_office::update::guard::arm(t).expect("armed");
    assert_eq!(armed.starts(), 1);

    // Any other manual install ends the pending update: the kept copy goes.
    write_state(state("9.9.9"));
    s.install(&mut FakeLaunchctl::default());
    assert!(!t.home.join("updates/previous").exists());
    keep();
    let mut without_schema = state(agent_office::version::VERSION);
    without_schema["from_schema"] = Value::Null;
    write_state(without_schema);
    s.install(&mut FakeLaunchctl::default());
    assert!(!t.home.join("updates/previous").exists());
    keep();
    fs::remove_file(t.home.join("update-state.json")).unwrap();
    s.install(&mut FakeLaunchctl::default());
    assert!(!t.home.join("updates/previous").exists());

    // Uninstall always removes it.
    keep();
    write_state(state(agent_office::version::VERSION));
    let report = launchd::uninstall(t, &mut FakeLaunchctl::default()).unwrap();
    assert!(!t.home.join("updates/previous").exists());
    assert!(
        report.removed.contains(&t.home.join("updates/previous")),
        "{:?}",
        report.removed
    );
}

// ---------------------------------------------------------------------------
// The menu's LaunchAgent, and starting and stopping

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's plutil")]
fn menu_plist_has_label_runatload_keepalive_on_failure_and_aqua() {
    let user = Path::new("/home/a & b");
    let t = Targets {
        logs: PathBuf::from("/logs/agent-office"),
        ..targets_for(user)
    };
    assert_eq!(launchd::MENU_LABEL, "local.agent-office.menu");
    assert_eq!(
        t.menu_plist(),
        user.join("Library/LaunchAgents/local.agent-office.menu.plist")
    );
    assert_eq!(t.menu_log(), PathBuf::from("/logs/agent-office/menu.log"));
    let plist = launchd::render_menu_plist(&t);
    assert!(!plist.contains("a & b"), "paths are escaped");

    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join(MENU_PLIST);
    fs::write(&file, &plist).unwrap();
    assert_eq!(
        parse_plist(&file),
        json!({
            "Label": "local.agent-office.menu",
            "ProgramArguments": [
                "/home/a & b/Applications/Agent Office.app/Contents/MacOS/Agent Office",
                "menu",
            ],
            "AssociatedBundleIdentifiers": ["local.agent-office.notify"],
            "EnvironmentVariables": {
                "AGENT_OFFICE_HOME": "/home/a & b/Library/Application Support/agent-office",
            },
            "RunAtLoad": true,
            "KeepAlive": {"SuccessfulExit": false},
            "ThrottleInterval": 10,
            "LimitLoadToSessionType": "Aqua",
            "ProcessType": "Interactive",
            "StandardOutPath": "/logs/agent-office/menu.log",
            "StandardErrorPath": "/logs/agent-office/menu.log",
        })
    );
}

#[test]
fn install_writes_and_bootstraps_menu_job() {
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl::default();
    let report = s.install(&mut lc);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(
        fs::read_to_string(t.menu_plist()).unwrap(),
        launchd::render_menu_plist(t)
    );
    assert_eq!(fs::metadata(t.menu_plist()).unwrap().mode() & 0o777, 0o644);
    let service = lc
        .position(&format!("bootstrap {}", t.plist().display()))
        .unwrap();
    let menu = lc
        .position(&format!("bootstrap {}", t.menu_plist().display()))
        .unwrap();
    assert!(service < menu, "{:?}", lc.calls);
    // Nothing is kickstarted: RunAtLoad starts it.
    assert!(
        !lc.calls.iter().any(|c| c.starts_with("kickstart")),
        "{:?}",
        lc.calls
    );

    // A loaded menu is booted out and waited for before its bootstrap.
    let mut lc = FakeLaunchctl {
        label_checks: HashMap::from([(launchd::MENU_LABEL.to_owned(), 2)]),
        ..Default::default()
    };
    s.install(&mut lc);
    let bootout = lc
        .position(&format!("bootout_label {}", launchd::MENU_LABEL))
        .unwrap();
    let menu = lc
        .position(&format!("bootstrap {}", t.menu_plist().display()))
        .unwrap();
    assert!(bootout < menu, "{:?}", lc.calls);
    assert_eq!(lc.sleeps, [launchd::UNLOAD_POLL; 2]);
}

#[test]
fn menu_bootstrap_failure_only_warns() {
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl {
        fail_bootstrap_of: vec![t.menu_plist()],
        ..Default::default()
    };
    let report = s.install(&mut lc);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(report.warnings[0].contains("menu"), "{:?}", report.warnings);
    assert_eq!(lc.bootstraps(), 1, "the service started");
    assert!(t.menu_plist().is_file());
}

#[test]
fn install_counts_a_menu_the_service_loaded_meanwhile() {
    // On a reinstall the new service loads the menu at start-up while the
    // install loads it too; launchd then refuses the install's bootstrap.
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl {
        fail_bootstrap_of: vec![t.menu_plist()],
        label_loaded_after: HashMap::from([(launchd::MENU_LABEL.to_owned(), 1)]),
        ..Default::default()
    };
    let report = s.install(&mut lc);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn install_warns_when_the_old_menu_never_went() {
    // The old job is still loaded after the wait: a refused bootstrap is
    // that job, not a new one, so it still warns.
    let s = Setup::new();
    let t = &s.targets;
    let mut lc = FakeLaunchctl {
        fail_bootstrap_of: vec![t.menu_plist()],
        label_checks: HashMap::from([(launchd::MENU_LABEL.to_owned(), usize::MAX)]),
        ..Default::default()
    };
    let report = s.install(&mut lc);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
}

#[test]
fn uninstall_removes_menu_job_first() {
    let s = Setup::new();
    let t = &s.targets;
    s.install(&mut FakeLaunchctl::default());
    assert!(t.menu_plist().is_file());
    let mut lc = FakeLaunchctl::with_loaded(launchd::MENU_LABEL);
    lc.loaded_checks = usize::MAX;
    let report = launchd::uninstall(t, &mut lc).unwrap();
    assert_eq!(
        lc.calls[..2],
        [
            format!("bootout_label {}", launchd::MENU_LABEL),
            "bootout".to_owned()
        ]
    );
    assert_eq!(report.removed[0], t.menu_plist());
    let unregister = lc
        .position(&format!("unregister {} present", t.app().display()))
        .unwrap();
    assert!(unregister > 1, "{:?}", lc.calls);
    assert!(!t.menu_plist().exists());
    assert!(fs::symlink_metadata(t.app()).is_err());
}

/// Targets with the app installed (its main executable included).
fn installed(s: &Setup) -> &Targets {
    build_app(&s.targets.app(), b"binary", b"menu");
    &s.targets
}

/// The service's plist, as install writes it for this home.
fn service_plist(t: &Targets) {
    fs::create_dir_all(&t.launch_agents).unwrap();
    fs::write(t.plist(), launchd::render_plist(t, launchd::DEFAULT_PATH)).unwrap();
}

#[test]
fn ensure_menu_job_writes_missing_plist_and_bootstraps() {
    let s = Setup::new();
    let t = installed(&s);
    let mut lc = FakeLaunchctl::default();
    let warnings = launchd::ensure_menu_job(t, &mut lc);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        fs::read_to_string(t.menu_plist()).unwrap(),
        launchd::render_menu_plist(t)
    );
    assert_eq!(
        lc.calls,
        [
            format!("is_label_loaded {}", launchd::MENU_LABEL),
            format!("bootstrap {}", t.menu_plist().display()),
        ]
    );
}

#[test]
fn ensure_menu_job_leaves_loaded_job_alone() {
    let s = Setup::new();
    let t = installed(&s);
    fs::create_dir_all(&t.launch_agents).unwrap();
    fs::write(t.menu_plist(), launchd::render_menu_plist(t)).unwrap();
    let inode = fs::metadata(t.menu_plist()).unwrap().ino();
    let mut lc = FakeLaunchctl::with_loaded(launchd::MENU_LABEL);
    let warnings = launchd::ensure_menu_job(t, &mut lc);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        fs::metadata(t.menu_plist()).unwrap().ino(),
        inode,
        "rewritten"
    );
    assert_eq!(
        lc.calls,
        [format!("is_label_loaded {}", launchd::MENU_LABEL)]
    );
}

#[test]
fn ensure_menu_job_rewrites_changed_plist() {
    let s = Setup::new();
    let t = installed(&s);
    fs::create_dir_all(&t.launch_agents).unwrap();
    fs::write(t.menu_plist(), "<plist>an older menu</plist>").unwrap();
    let mut lc = FakeLaunchctl::with_loaded(launchd::MENU_LABEL);
    let warnings = launchd::ensure_menu_job(t, &mut lc);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        fs::read_to_string(t.menu_plist()).unwrap(),
        launchd::render_menu_plist(t)
    );
    // The loaded job isn't restarted: it reads the plist at its next load.
    assert_eq!(
        lc.calls,
        [format!("is_label_loaded {}", launchd::MENU_LABEL)]
    );
}

#[test]
fn ensure_menu_job_skips_without_app_executable() {
    let s = Setup::new();
    let t = &s.targets;
    // No app at all, then an app whose main executable isn't executable.
    for step in ["no app", "not executable"] {
        let mut lc = FakeLaunchctl::default();
        let warnings = launchd::ensure_menu_job(t, &mut lc);
        assert_eq!(warnings.len(), 1, "{step}: {warnings:?}");
        assert!(lc.calls.is_empty(), "{step}: {:?}", lc.calls);
        assert!(!t.menu_plist().exists(), "{step}");
        build_app(&t.app(), b"binary", b"menu");
        fs::set_permissions(t.app_executable(), fs::Permissions::from_mode(0o644)).unwrap();
    }
}

#[test]
fn service_stop_boots_out_and_waits() {
    let s = Setup::new();
    let t = installed(&s);
    service_plist(t);
    // Loaded at the first check, then for two polls after the bootout.
    let mut lc = FakeLaunchctl {
        loaded_checks: 3,
        ..Default::default()
    };
    assert!(launchd::stop(t, &mut lc).unwrap());
    assert_eq!(
        lc.calls,
        [
            "is_loaded",
            "bootout",
            "is_loaded",
            "is_loaded",
            "is_loaded"
        ]
    );
    assert_eq!(lc.sleeps, [launchd::UNLOAD_POLL; 2]);

    // A bootout that fails while the job is loaded is an error.
    let mut lc = FakeLaunchctl {
        loaded_checks: 1,
        fail_bootout: true,
        ..Default::default()
    };
    assert!(launchd::stop(t, &mut lc).is_err());
}

#[test]
fn service_stop_when_not_loaded_reports_false() {
    let s = Setup::new();
    let t = installed(&s);
    service_plist(t);
    let mut lc = FakeLaunchctl {
        fail_bootout: true,
        ..Default::default()
    };
    assert!(!launchd::stop(t, &mut lc).unwrap());
    assert_eq!(lc.calls, ["is_loaded"]);
}

#[test]
fn service_stop_refuses_another_home() {
    let s = Setup::new();
    let t = installed(&s);
    // No service plist, then one naming another home: not this home's
    // service, so nothing is asked of launchd.
    for step in ["no plist", "another home"] {
        let mut lc = FakeLaunchctl {
            loaded_checks: usize::MAX,
            ..Default::default()
        };
        let err = launchd::stop(t, &mut lc).unwrap_err();
        assert_eq!(err.code(), "io", "{step}");
        let detail =
            std::error::Error::source(&err).map_or_else(|| err.to_string(), |c| c.to_string());
        assert!(
            detail.contains("agent-office service install"),
            "{step}: {detail}"
        );
        assert!(lc.calls.is_empty(), "{step}: {:?}", lc.calls);
        service_plist(&Targets {
            home: s.tmp.path().join("other-home"),
            ..t.clone()
        });
    }
}

#[test]
fn service_start_bootstraps_when_unloaded() {
    let s = Setup::new();
    let t = installed(&s);
    service_plist(t);
    let mut lc = FakeLaunchctl::default();
    let warnings = launchd::start(t, &mut lc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(lc.bootstraps(), 1);
    assert!(
        lc.position(&format!("bootstrap {}", t.plist().display()))
            .is_some()
    );
    assert!(
        lc.position(&format!("kickstart {}", launchd::LABEL))
            .is_none(),
        "{:?}",
        lc.calls
    );
}

#[test]
fn service_start_kickstarts_when_loaded() {
    let s = Setup::new();
    let t = installed(&s);
    service_plist(t);
    let mut lc = FakeLaunchctl {
        loaded_checks: usize::MAX,
        ..Default::default()
    };
    launchd::start(t, &mut lc).unwrap();
    assert_eq!(lc.bootstraps(), 0, "{:?}", lc.calls);
    let kick = lc
        .position(&format!("kickstart {}", launchd::LABEL))
        .unwrap();
    // The service first, then the menu.
    let menu = lc
        .position(&format!("kickstart {}", launchd::MENU_LABEL))
        .unwrap();
    assert!(kick < menu, "{:?}", lc.calls);
}

#[test]
fn service_start_loads_and_kickstarts_menu() {
    let s = Setup::new();
    let t = installed(&s);
    service_plist(t);
    // A menu that quit: loaded, not running.
    let mut lc = FakeLaunchctl::with_loaded(launchd::MENU_LABEL);
    launchd::start(t, &mut lc).unwrap();
    assert_eq!(
        lc.calls.last().unwrap(),
        &format!("kickstart {}", launchd::MENU_LABEL),
        "kickstarted without kill"
    );
    assert!(
        lc.position(&format!("bootstrap {}", t.menu_plist().display()))
            .is_none()
    );

    // Not loaded: loaded (its plist written) and kickstarted.
    fs::remove_file(t.menu_plist()).unwrap();
    let mut lc = FakeLaunchctl::default();
    launchd::start(t, &mut lc).unwrap();
    let bootstrap = lc
        .position(&format!("bootstrap {}", t.menu_plist().display()))
        .unwrap();
    let kick = lc
        .position(&format!("kickstart {}", launchd::MENU_LABEL))
        .unwrap();
    assert!(bootstrap < kick, "{:?}", lc.calls);
    assert!(t.menu_plist().is_file());

    // Without the app's main executable the service still starts, the menu
    // is left out, and one warning says so.
    fs::remove_file(t.app_executable()).unwrap();
    let mut lc = FakeLaunchctl::default();
    let warnings = launchd::start(t, &mut lc).unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(lc.bootstraps(), 1);
    assert!(
        !lc.calls.iter().any(|c| c.contains(launchd::MENU_LABEL)),
        "{:?}",
        lc.calls
    );
}

#[test]
fn service_start_without_plist_exits_1() {
    let s = Setup::new();
    let t = installed(&s);
    let mut lc = FakeLaunchctl::default();
    let err = launchd::start(t, &mut lc).unwrap_err();
    // The CLI prints it as `{code, detail}` and exits 1.
    assert_eq!(err.code(), "io");
    let detail = std::error::Error::source(&err).map_or_else(|| err.to_string(), |c| c.to_string());
    assert!(detail.contains("agent-office service install"), "{detail}");
    assert!(lc.calls.is_empty(), "{:?}", lc.calls);

    // A plist for another home is not this home's service.
    let other = Targets {
        home: s.tmp.path().join("other-home"),
        ..t.clone()
    };
    service_plist(&other);
    let err = launchd::start(t, &mut lc).unwrap_err();
    assert_eq!(err.code(), "io");
    assert!(lc.calls.is_empty(), "{:?}", lc.calls);
}

#[test]
fn menu_command_loads_and_kickstarts_without_kill() {
    let s = Setup::new();
    let t = installed(&s);
    service_plist(t);
    fs::write(t.menu_plist(), launchd::render_menu_plist(t)).unwrap();

    // Loaded: only kickstarted, without kill.
    let mut lc = FakeLaunchctl::with_loaded(launchd::MENU_LABEL);
    launchd::start_menu(t, &mut lc).unwrap();
    assert_eq!(
        lc.calls,
        [
            format!("is_label_loaded {}", launchd::MENU_LABEL),
            format!("kickstart {}", launchd::MENU_LABEL),
        ]
    );

    // Not loaded: bootstrapped, then kickstarted.
    let mut lc = FakeLaunchctl::default();
    launchd::start_menu(t, &mut lc).unwrap();
    assert_eq!(
        lc.calls,
        [
            format!("is_label_loaded {}", launchd::MENU_LABEL),
            format!("bootstrap {}", t.menu_plist().display()),
            format!("kickstart {}", launchd::MENU_LABEL),
        ]
    );

    // No app executable: an error, and nothing run.
    fs::remove_file(t.app_executable()).unwrap();
    let mut lc = FakeLaunchctl::default();
    assert!(launchd::start_menu(t, &mut lc).is_err());
    assert!(lc.calls.is_empty(), "{:?}", lc.calls);
}

#[test]
fn menu_bootstrap_that_really_fails_is_an_error() {
    let s = Setup::new();
    let t = installed(&s);
    service_plist(t);
    let failing = || FakeLaunchctl {
        fail_bootstrap_of: vec![t.menu_plist()],
        ..Default::default()
    };
    // The bootstrap fails and the job stays unloaded at the second look.
    let mut lc = failing();
    assert!(launchd::start_menu(t, &mut lc).is_err());
    let check = format!("is_label_loaded {}", launchd::MENU_LABEL);
    assert_eq!(
        lc.calls,
        [
            check.clone(),
            format!("bootstrap {}", t.menu_plist().display()),
            check.clone(),
        ]
    );
    let mut lc = failing();
    assert_eq!(
        launchd::ensure_menu_job(t, &mut lc),
        [launchd::MENU_BOOTSTRAP_FAILED]
    );
}

#[test]
fn menu_bootstrap_sees_a_concurrent_load_without_waiting() {
    let s = Setup::new();
    let t = installed(&s);
    service_plist(t);
    // launchd answers a bootstrap of a job already loaded with 37: not
    // loaded at the first look, loaded by someone else before the retry.
    let mut lc = FakeLaunchctl {
        bootstrap_failures: VecDeque::from([37]),
        label_loaded_after: HashMap::from([(launchd::MENU_LABEL.to_owned(), 1)]),
        ..Default::default()
    };
    launchd::start_menu(t, &mut lc).unwrap();
    assert!(lc.sleeps.is_empty(), "{:?}", lc.sleeps);
    let check = format!("is_label_loaded {}", launchd::MENU_LABEL);
    assert_eq!(
        lc.calls,
        [
            check.clone(),
            format!("bootstrap {}", t.menu_plist().display()),
            check,
            format!("kickstart {}", launchd::MENU_LABEL),
        ]
    );
}
