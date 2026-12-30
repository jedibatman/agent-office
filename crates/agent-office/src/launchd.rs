//! The install: one app, `~/Applications/Agent Office.app`, holding the
//! service and CLI binary (`Contents/MacOS/agent-office`) and the notifier
//! and menu (`Contents/MacOS/Agent Office`), and two per-user LaunchAgents:
//! one keeps the app's `agent-office service run` going, the other runs its
//! menu bar app (`Agent Office menu`). Starting and stopping them
//! (`service start`, `service stop`, `menu`) live here too.
//!
//! Every path install and uninstall touch comes from a [`Targets`], and
//! every `launchctl` and `lsregister` call goes through the [`Launchctl`]
//! trait, so tests run both against a temporary folder and a fake.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use ao_core::Error;
use serde::Serialize;

use crate::host;
use crate::paths;

/// The service's launchd label.
pub const LABEL: &str = "local.agent-office";
/// The menu's launchd label.
pub const MENU_LABEL: &str = "local.agent-office.menu";
/// Seconds launchd waits before starting the service again after it exits.
pub const THROTTLE_SECS: u32 = 10;
/// The `PATH` the plist carries when install ran without one.
pub const DEFAULT_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";
/// How long `lsregister -f` may take before it is killed; a timeout fails
/// the registration, which callers treat as a warning.
pub const REGISTER_LIMIT: Duration = Duration::from_secs(30);

/// How long install waits for a booted-out service to be gone.
pub const UNLOAD_WAIT: Duration = Duration::from_secs(5);
/// How often install checks whether it is gone.
pub const UNLOAD_POLL: Duration = Duration::from_millis(100);
/// The waits before each `bootstrap` retry.
pub const BOOTSTRAP_BACKOFF: [Duration; 4] = [
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
];
/// `bootstrap` exit statuses worth retrying: the domain is still busy with
/// the job that was just booted out.
pub const RETRYABLE_BOOTSTRAP_EXITS: [i32; 3] = [5, 36, 37];

const BIN_NAME: &str = "agent-office";
/// The app's folder name, in `~/Applications`, in a build's `target/app/`
/// and in a release.
pub const APP_NAME: &str = "Agent Office.app";
/// The app's id, which its `Info.plist` and the notifier's signing pin name.
pub const APP_ID: &str = "local.agent-office.notify";
/// The service and CLI binary, inside the app.
pub const APP_BINARY: &str = "Contents/MacOS/agent-office";
/// The app's main executable (the notifier and menu), inside the app.
pub const APP_EXECUTABLE: &str = "Contents/MacOS/Agent Office";
/// The notifier helper's bundle in the home, in the older layout.
const LEGACY_BUNDLE: &str = "AgentOfficeNotifier.app";
/// The attribute a browser download carries, which makes Gatekeeper check
/// the app when it is opened.
const QUARANTINE: &str = "com.apple.quarantine";
/// One log file for stdout and stderr; the service logs to stderr only.
const LOG_NAME: &str = "service.log";
/// The menu's log file, for its stdout and stderr.
const MENU_LOG_NAME: &str = "menu.log";
/// How long `service start` waits for the service to answer `/ping`.
pub const START_WAIT: Duration = Duration::from_secs(15);

/// Where install and uninstall read and write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Targets {
    /// The service home. Install never installs a binary or a bundle into it
    /// and removes the older layout's; its only app copies are an update's
    /// downloads and the kept previous app under `updates/`.
    pub home: PathBuf,
    /// The logs folder, `~/Library/Logs/agent-office`.
    pub logs: PathBuf,
    /// `~/Library/LaunchAgents`.
    pub launch_agents: PathBuf,
    /// `~/.local/bin`.
    pub local_bin: PathBuf,
    /// `~/Applications`, which holds the app.
    pub applications: PathBuf,
}

impl Targets {
    /// The real targets: the home from [`paths::home`] and the rest under
    /// the user's `HOME`.
    pub fn from_env() -> Result<Self, Error> {
        Ok(Self::for_user(&paths::user_home()?, paths::home()?))
    }

    /// The targets for a service on `home`, the rest under the user's
    /// `HOME`.
    pub fn for_home(home: PathBuf) -> Result<Self, Error> {
        Ok(Self::for_user(&paths::user_home()?, home))
    }

    /// The targets for a service on `home`, the rest under the user folder
    /// `user`.
    pub fn for_user(user: &Path, home: PathBuf) -> Self {
        Self {
            home,
            logs: user.join("Library/Logs/agent-office"),
            launch_agents: user.join("Library/LaunchAgents"),
            local_bin: user.join(".local/bin"),
            applications: user.join("Applications"),
        }
    }

    /// `~/Applications/Agent Office.app`, the installed app.
    pub fn app(&self) -> PathBuf {
        self.applications.join(APP_NAME)
    }

    /// The installed binary, `~/Applications/Agent Office.app/Contents/MacOS/agent-office`:
    /// the one launchd runs, the one `~/.local/bin` links to, and the one
    /// every "is this the installed binary" rule compares with.
    pub fn installed_binary(&self) -> PathBuf {
        self.app().join(APP_BINARY)
    }

    /// The installed app's main executable, `Contents/MacOS/Agent Office`:
    /// the notifier.
    pub fn app_executable(&self) -> PathBuf {
        self.app().join(APP_EXECUTABLE)
    }

    /// `<home>/bin/agent-office`, the binary of the older layout.
    pub fn legacy_bin(&self) -> PathBuf {
        self.home.join("bin").join(BIN_NAME)
    }

    /// `<home>/AgentOfficeNotifier.app`, the notifier of the older layout.
    pub fn legacy_bundle(&self) -> PathBuf {
        self.home.join(LEGACY_BUNDLE)
    }

    /// `~/Library/LaunchAgents/local.agent-office.plist`.
    pub fn plist(&self) -> PathBuf {
        self.launch_agents.join(format!("{LABEL}.plist"))
    }

    /// `~/Library/LaunchAgents/local.agent-office.menu.plist`.
    pub fn menu_plist(&self) -> PathBuf {
        self.launch_agents.join(format!("{MENU_LABEL}.plist"))
    }

    /// `~/Library/Logs/agent-office/menu.log`.
    pub fn menu_log(&self) -> PathBuf {
        self.logs.join(MENU_LOG_NAME)
    }

    /// `~/.local/bin/agent-office`, the symlink that puts the bare name on
    /// `PATH`.
    pub fn link(&self) -> PathBuf {
        self.local_bin.join(BIN_NAME)
    }
}

/// The app holding `binary` (a canonical path): the folder ending in `.app`
/// whose `Contents/MacOS/` holds it. `None` for a binary anywhere else.
pub fn containing_app(binary: &Path) -> Option<PathBuf> {
    let macos = binary.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let named = |p: &Path, name: &str| p.file_name().is_some_and(|n| n == name);
    let is_app = app.extension().is_some_and(|e| e == "app")
        && app.file_stem().is_some_and(|s| !s.is_empty());
    (named(macos, "MacOS") && named(contents, "Contents") && is_app).then(|| app.to_owned())
}

/// A failed `launchctl` call.
#[derive(Debug)]
pub struct LaunchctlError {
    /// The exit status, or `None` when `launchctl` couldn't be run or was
    /// killed by a signal.
    pub exit: Option<i32>,
    pub detail: String,
}

impl std::fmt::Display for LaunchctlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for LaunchctlError {}

impl From<LaunchctlError> for Error {
    fn from(e: LaunchctlError) -> Self {
        Error::Io(io::Error::other(e))
    }
}

/// The system calls install, uninstall, start and stop make (`launchctl`,
/// and LaunchServices for the app), and the waits between them.
pub trait Launchctl {
    /// Stops and unloads the service. Fails when it isn't loaded.
    fn bootout(&mut self) -> Result<(), LaunchctlError> {
        self.bootout_label(LABEL)
    }
    /// Loads the plist and, through RunAtLoad, starts its job.
    fn bootstrap(&mut self, plist: &Path) -> Result<(), LaunchctlError>;
    /// Whether the service's job is still loaded.
    fn is_loaded(&mut self) -> bool {
        self.is_label_loaded(LABEL)
    }
    /// Stops and unloads the job `label`. Fails when it isn't loaded.
    fn bootout_label(&mut self, label: &str) -> Result<(), LaunchctlError>;
    /// Whether the job `label` is loaded.
    fn is_label_loaded(&mut self, label: &str) -> bool;
    /// Starts the loaded job `label` if it isn't running; with `kill`, kills
    /// a running one first so it starts again.
    fn kickstart(&mut self, label: &str, kill: bool) -> Result<(), LaunchctlError>;
    /// Waits between calls; tests replace it so they don't wait.
    fn sleep(&mut self, wait: Duration) {
        std::thread::sleep(wait);
    }
    /// Has LaunchServices read the app bundle again, so macOS uses its
    /// current icon (Notification Center draws it from that record).
    fn register_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError>;
    /// Has LaunchServices forget the app bundle.
    fn unregister_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError>;
}

/// LaunchServices' registration tool.
const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

/// The real `launchctl`, in the user's GUI domain. Arguments go on the
/// command line one by one, never through a shell.
pub struct SystemLaunchctl {
    domain: String,
}

impl SystemLaunchctl {
    pub fn new(uid: u32) -> Self {
        Self {
            domain: format!("gui/{uid}"),
        }
    }

    /// The domain for the current user.
    pub fn for_current_user() -> Self {
        // SAFETY: getuid has no preconditions and cannot fail.
        Self::new(unsafe { libc::getuid() })
    }

    fn target(&self, label: &str) -> String {
        format!("{}/{label}", self.domain)
    }
}

impl Launchctl for SystemLaunchctl {
    /// `lsregister -f <bundle>`
    fn register_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError> {
        let mut cmd = Command::new(LSREGISTER);
        cmd.arg("-f").arg(bundle);
        run_limited(cmd, "lsregister -f", REGISTER_LIMIT)
    }

    /// `lsregister -u <bundle>`
    fn unregister_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError> {
        let mut cmd = Command::new(LSREGISTER);
        cmd.arg("-u").arg(bundle);
        run_system(cmd, "lsregister -u")
    }

    /// `launchctl bootout gui/<uid>/<label>`
    fn bootout_label(&mut self, label: &str) -> Result<(), LaunchctlError> {
        let mut cmd = Command::new("launchctl");
        cmd.arg("bootout").arg(self.target(label));
        run_system(cmd, "launchctl bootout")
    }

    /// `launchctl bootstrap gui/<uid> <plist>`
    fn bootstrap(&mut self, plist: &Path) -> Result<(), LaunchctlError> {
        let mut cmd = Command::new("launchctl");
        cmd.arg("bootstrap").arg(&self.domain).arg(plist);
        run_system(cmd, "launchctl bootstrap")
    }

    /// `launchctl print gui/<uid>/<label>`, which exits non-zero once the
    /// job is gone. If `launchctl` can't be run, the job counts as gone,
    /// and `bootstrap` reports the real problem.
    fn is_label_loaded(&mut self, label: &str) -> bool {
        let mut cmd = Command::new("launchctl");
        cmd.arg("print").arg(self.target(label));
        succeeds(cmd)
    }

    /// `launchctl kickstart [-k] gui/<uid>/<label>`
    fn kickstart(&mut self, label: &str, kill: bool) -> Result<(), LaunchctlError> {
        let mut cmd = Command::new("launchctl");
        cmd.arg("kickstart");
        if kill {
            cmd.arg("-k");
        }
        cmd.arg(self.target(label));
        run_system(cmd, "launchctl kickstart")
    }
}

/// Whether `cmd` runs and exits 0, its output discarded.
fn succeeds(mut cmd: Command) -> bool {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A stand-in program for both `launchctl` and `lsregister`, for tests
/// under test hooks: it runs `<program> launchctl <args>` or `<program>
/// lsregister <args>`, so the real tools never run. A job is loaded when
/// `<program> launchctl print <target>` exits 0.
pub struct StandInLaunchctl {
    program: PathBuf,
    domain: String,
}

impl StandInLaunchctl {
    pub fn new(program: PathBuf) -> Self {
        // SAFETY: getuid has no preconditions and cannot fail.
        let uid = unsafe { libc::getuid() };
        Self {
            program,
            domain: format!("gui/{uid}"),
        }
    }

    fn command(&self, tool: &str) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.arg(tool);
        cmd
    }
}

impl Launchctl for StandInLaunchctl {
    fn bootout_label(&mut self, label: &str) -> Result<(), LaunchctlError> {
        let mut cmd = self.command("launchctl");
        cmd.arg("bootout").arg(format!("{}/{label}", self.domain));
        run_system(cmd, "launchctl bootout")
    }

    fn bootstrap(&mut self, plist: &Path) -> Result<(), LaunchctlError> {
        let mut cmd = self.command("launchctl");
        cmd.arg("bootstrap").arg(&self.domain).arg(plist);
        run_system(cmd, "launchctl bootstrap")
    }

    fn is_label_loaded(&mut self, label: &str) -> bool {
        let mut cmd = self.command("launchctl");
        cmd.arg("print").arg(format!("{}/{label}", self.domain));
        succeeds(cmd)
    }

    fn kickstart(&mut self, label: &str, kill: bool) -> Result<(), LaunchctlError> {
        let mut cmd = self.command("launchctl");
        cmd.arg("kickstart");
        if kill {
            cmd.arg("-k");
        }
        cmd.arg(format!("{}/{label}", self.domain));
        run_system(cmd, "launchctl kickstart")
    }

    fn register_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError> {
        let mut cmd = self.command("lsregister");
        cmd.arg("-f").arg(bundle);
        run_limited(cmd, "lsregister -f", REGISTER_LIMIT)
    }

    fn unregister_app(&mut self, bundle: &Path) -> Result<(), LaunchctlError> {
        let mut cmd = self.command("lsregister");
        cmd.arg("-u").arg(bundle);
        run_system(cmd, "lsregister -u")
    }
}

/// Runs a system tool, `what` naming it in errors ("launchctl bootout").
fn run_system(mut cmd: Command, what: &str) -> Result<(), LaunchctlError> {
    let out = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| LaunchctlError {
            exit: None,
            detail: format!("{what} could not be run: {e}"),
        })?;
    if out.status.success() {
        return Ok(());
    }
    Err(LaunchctlError {
        exit: out.status.code(),
        detail: format!(
            "{what} failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ),
    })
}

/// [`run_system`] with a time limit: the tool is killed at `limit`, which
/// fails the call.
pub fn run_limited(mut cmd: Command, what: &str, limit: Duration) -> Result<(), LaunchctlError> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| LaunchctlError {
            exit: None,
            detail: format!("{what} could not be run: {e}"),
        })?;
    let deadline = std::time::Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(LaunchctlError {
                    exit: status.code(),
                    detail: format!("{what} failed ({status})"),
                });
            }
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(LaunchctlError {
                    exit: None,
                    detail: format!("{what} took longer than {} s", limit.as_secs()),
                });
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(LaunchctlError {
                    exit: None,
                    detail: format!("{what} could not be waited on: {e}"),
                });
            }
        }
    }
}

/// Waits, up to [`UNLOAD_WAIT`], until the booted-out service is gone.
pub fn wait_until_unloaded(launchctl: &mut dyn Launchctl) {
    wait_until_gone(launchctl, |l| l.is_loaded());
}

/// Waits, up to [`UNLOAD_WAIT`], until the booted-out job `label` is gone;
/// whether it went.
pub fn wait_until_label_unloaded(launchctl: &mut dyn Launchctl, label: &str) -> bool {
    wait_until_gone(launchctl, |l| l.is_label_loaded(label))
}

/// Whether the job went within [`UNLOAD_WAIT`].
fn wait_until_gone(
    launchctl: &mut dyn Launchctl,
    mut loaded: impl FnMut(&mut dyn Launchctl) -> bool,
) -> bool {
    let mut waited = Duration::ZERO;
    while waited < UNLOAD_WAIT {
        if !loaded(launchctl) {
            return true;
        }
        launchctl.sleep(UNLOAD_POLL);
        waited += UNLOAD_POLL;
    }
    !loaded(launchctl)
}

/// `bootstrap`, retried after each wait in [`BOOTSTRAP_BACKOFF`] while it
/// fails with one of [`RETRYABLE_BOOTSTRAP_EXITS`]. Any other failure is
/// returned at once.
pub fn bootstrap_with_retry(
    launchctl: &mut dyn Launchctl,
    plist: &Path,
) -> Result<(), LaunchctlError> {
    bootstrap_retrying(launchctl, plist, None)
}

/// [`bootstrap_with_retry`]; with `label`, a failed bootstrap whose job
/// `label` is loaded after all counts as done, checked before each wait
/// and after the last failure, so a job another caller loaded meanwhile
/// (launchd answers 5 or 37 then) is seen at once.
fn bootstrap_retrying(
    launchctl: &mut dyn Launchctl,
    plist: &Path,
    label: Option<&str>,
) -> Result<(), LaunchctlError> {
    let mut waits = BOOTSTRAP_BACKOFF.iter();
    loop {
        let Err(e) = launchctl.bootstrap(plist) else {
            return Ok(());
        };
        if let Some(label) = label
            && launchctl.is_label_loaded(label)
        {
            return Ok(());
        }
        let retryable = e
            .exit
            .is_some_and(|c| RETRYABLE_BOOTSTRAP_EXITS.contains(&c));
        match waits.next() {
            Some(wait) if retryable => launchctl.sleep(*wait),
            _ => return Err(e),
        }
    }
}

/// The `PATH` a plist carries for `path_var`, the `PATH` install ran with:
/// that one, or [`DEFAULT_PATH`] when it is unset or empty.
pub fn plist_path(path_var: Option<&OsStr>) -> String {
    path_var.filter(|p| !p.is_empty()).map_or_else(
        || DEFAULT_PATH.to_owned(),
        |p| p.to_string_lossy().into_owned(),
    )
}

/// The LaunchAgent plist for the service of `t`, with `path` as its
/// `PATH`.
///
/// It runs the installed app's `agent-office service run` at load and keeps
/// it alive, at most once every 10 s. `AGENT_OFFICE_HOME` is set to the
/// home, so a service installed for a home other than the default runs on
/// that home; `PATH` is how the service finds the agent host's program.
/// `AssociatedBundleIdentifiers` names the app, so macOS can show the job as
/// Agent Office's. It logs to `service.log` in the logs folder.
pub fn render_plist(t: &Targets, path: &str) -> String {
    let binary = t.installed_binary();
    let home = &t.home;
    let log = t.logs.join(LOG_NAME);
    let s = |p: &Path| xml_escape(&p.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{label}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{binary}</string>
		<string>service</string>
		<string>run</string>
	</array>
	<key>AssociatedBundleIdentifiers</key>
	<array>
		<string>{app_id}</string>
	</array>
	<key>EnvironmentVariables</key>
	<dict>
		<key>AGENT_OFFICE_HOME</key>
		<string>{home}</string>
		<key>PATH</key>
		<string>{path}</string>
	</dict>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<true/>
	<key>ThrottleInterval</key>
	<integer>{throttle}</integer>
	<key>StandardOutPath</key>
	<string>{log}</string>
	<key>StandardErrorPath</key>
	<string>{log}</string>
</dict>
</plist>
"#,
        label = LABEL,
        app_id = APP_ID,
        binary = s(&binary),
        home = s(home),
        path = xml_escape(path),
        throttle = THROTTLE_SECS,
        log = s(&log),
    )
}

/// Whether the plist on disk (`on_disk`, `None` when there is none) differs
/// from what install would write now for `t` and `path`: it is missing,
/// carries another `PATH` or none, or was written by a build that rendered
/// it differently.
pub fn plist_outdated(on_disk: Option<&str>, t: &Targets, path: &str) -> bool {
    on_disk != Some(render_plist(t, path).as_str())
}

/// The LaunchAgent plist for the menu of `t`.
///
/// It runs the installed app's main executable with the verb `menu` at load
/// and starts it again after a crash or a non-zero exit (a version change
/// exits 75), at most once every 10 s, but never after a clean exit, so
/// Quit leaves it stopped. It runs only in the owner's graphical session,
/// as an interactive process, on the home `t` names, and logs to
/// `menu.log`. It carries no per-install value, so the service may write
/// it again at any start ([`ensure_menu_job`]).
pub fn render_menu_plist(t: &Targets) -> String {
    let s = |p: &Path| xml_escape(&p.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{label}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{program}</string>
		<string>menu</string>
	</array>
	<key>AssociatedBundleIdentifiers</key>
	<array>
		<string>{app_id}</string>
	</array>
	<key>EnvironmentVariables</key>
	<dict>
		<key>AGENT_OFFICE_HOME</key>
		<string>{home}</string>
	</dict>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<dict>
		<key>SuccessfulExit</key>
		<false/>
	</dict>
	<key>ThrottleInterval</key>
	<integer>{throttle}</integer>
	<key>LimitLoadToSessionType</key>
	<string>Aqua</string>
	<key>ProcessType</key>
	<string>Interactive</string>
	<key>StandardOutPath</key>
	<string>{log}</string>
	<key>StandardErrorPath</key>
	<string>{log}</string>
</dict>
</plist>
"#,
        label = MENU_LABEL,
        app_id = APP_ID,
        program = s(&t.app_executable()),
        home = s(&t.home),
        throttle = THROTTLE_SECS,
        log = s(&t.menu_log()),
    )
}

/// The home a plist's service runs on: its `AGENT_OFFICE_HOME`, as
/// [`render_plist`] writes it. `None` when the plist doesn't carry one.
pub fn plist_home(text: &str) -> Option<PathBuf> {
    plist_string(text, "AGENT_OFFICE_HOME").map(PathBuf::from)
}

/// The string after `<key>{key}</key>` in an XML plist, unescaped. `None`
/// when there is no such key or string.
fn plist_string(text: &str, key: &str) -> Option<String> {
    let after = &text[text.find(&format!("<key>{key}</key>"))?..];
    let value = &after[after.find("<string>")? + "<string>".len()..];
    let value = &value[..value.find("</string>")?];
    Some(xml_unescape(value))
}

/// Whether the app at `app` is Agent Office: its `Contents/Info.plist`
/// names [`APP_ID`] as its `CFBundleIdentifier`. An app with no
/// `Info.plist`, or one that can't be read, is not.
pub fn is_our_app(app: &Path) -> bool {
    fs::read_to_string(app.join("Contents/Info.plist"))
        .ok()
        .and_then(|text| plist_string(&text, "CFBundleIdentifier"))
        .is_some_and(|id| id.trim() == APP_ID)
}

fn xml_unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// What install found at `~/.local/bin/agent-office`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkOutcome {
    /// Nothing was there; the symlink was made.
    Created,
    /// Our symlink was already there.
    AlreadyOurs,
    /// A symlink to the older layout's binary was there; it now points
    /// into the app.
    Replaced,
    /// Something else was there, and it was left alone.
    LeftAlone,
}

#[derive(Debug, Serialize)]
pub struct InstallReport {
    /// The installed app.
    pub app: PathBuf,
    /// The installed binary inside it, which launchd runs.
    pub binary: PathBuf,
    pub plist: PathBuf,
    pub link: LinkOutcome,
    /// Printed on stderr, not part of the JSON line.
    #[serde(skip)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct UninstallReport {
    /// What was removed, in order.
    pub removed: Vec<PathBuf>,
    /// What was found at our paths but isn't ours, so was kept.
    pub left_alone: Vec<PathBuf>,
}

/// Why install refuses a binary that isn't inside an app.
const NOT_IN_APP: &str = "service install runs only from the agent-office inside Agent Office.app \
     (Contents/MacOS/agent-office): build the app with macos/notifier/build.sh, or unpack a release";

/// Installs Agent Office from the app holding the binary at `source` (the
/// running executable). Safe to run again.
///
/// 1. Finds that app from `source`'s canonical path, so a run through the
///    `~/.local/bin` link finds the installed app. A binary that isn't in
///    an app's `Contents/MacOS/` is refused before anything is written,
///    and so is an install over an app at `~/Applications/Agent Office.app`
///    whose `Info.plist` doesn't name [`APP_ID`] ([`is_our_app`]).
/// 2. Unless that app is the installed one, copies it to
///    `~/Applications/.Agent Office.app.<pid>.tmp` and puts it in place in
///    one step (`renamex_np` with `RENAME_SWAP`, or a plain rename when
///    none is installed), then removes the old copy, now at the temp name.
///    Leftover temp copies from a cut-short install are removed first. A
///    running service or notifier keeps its open files. Warns when the app
///    carries `com.apple.quarantine`.
/// 3. Removes the app an update kept, `<home>/updates/previous/` (a
///    failure warns), unless `update-state.json` names this build as `to`
///    with `from_schema` (the CLI's own path installing its update). Has
///    LaunchServices register the app (a failure warns).
/// 4. Symlinks `~/.local/bin/agent-office` to the installed binary: a link
///    to the older layout's binary is replaced; anything else that isn't
///    already our link is left alone with a warning. Warns too when
///    `~/.local/bin` isn't on `path_var`.
/// 5. Moves the older layout ([`remove_legacy`]): `<home>/bin/agent-office`
///    and `<home>/AgentOfficeNotifier.app`, which LaunchServices is told to
///    forget first. A failure warns.
/// 6. Writes the agent host's integration ([`host::write_integration`]);
///    a failure warns.
/// 7. Writes the plist (temp file and rename), carrying `path_var` as its
///    `PATH` ([`plist_path`]), then boots out any loaded
///    service (errors ignored), waits up to 5 s for it to be gone, and
///    bootstraps the plist, retrying while launchd is still busy with the
///    old job.
/// 8. Then the menu's job the same way ([`render_menu_plist`]): writes its
///    plist, boots out a loaded menu (errors ignored), waits for it to be
///    gone, and bootstraps it. Any failure here, or an app without its main
///    executable, warns, since the service is what agents need.
/// 9. Once the service has started, and only if step 6 wrote the
///    integration, has the agent host refresh it
///    ([`host::refresh_integration`], with `path_var`); a failure warns.
pub fn install(
    t: &Targets,
    source: &Path,
    path_var: Option<&OsStr>,
    launchctl: &mut dyn Launchctl,
) -> Result<InstallReport, Error> {
    let exe = fs::canonicalize(source)?;
    let Some(source_app) = containing_app(&exe) else {
        return Err(Error::Io(io::Error::new(
            io::ErrorKind::InvalidInput,
            NOT_IN_APP,
        )));
    };

    // Before anything is written: never replace someone else's app.
    let installed = t.app();
    if fs::symlink_metadata(&installed).is_ok() && !is_our_app(&installed) {
        return Err(Error::Io(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "{} is not Agent Office (its Info.plist doesn't name {APP_ID}); move it away and install again",
                installed.display()
            ),
        )));
    }

    fs::create_dir_all(&t.home)?;
    fs::set_permissions(&t.home, fs::Permissions::from_mode(0o700))?;
    let mut warnings = Vec::new();
    place_app(t, &source_app, &mut warnings)?;
    // A manual install ends any pending update, so the app an update kept
    // goes, except for the CLI's own path, which runs this release's
    // install for its update and still needs it.
    if !crate::update::guard::keeps_previous_for_install(&t.home) {
        let previous = crate::update::guard::previous_dir(&t.home);
        if let Err(e) = remove_any(&previous) {
            warnings.push(format!(
                "the app an update kept in {} could not be removed ({e}); uninstall removes it",
                previous.display()
            ));
        }
    }
    if let Some(marked) = [source_app.as_path(), installed.as_path()]
        .into_iter()
        .find(|app| quarantined(app))
    {
        warnings.push(format!(
            "{} carries {QUARANTINE} (it was downloaded in a browser), so macOS may refuse to open it; \
             remove it with `xattr -dr {QUARANTINE} \"{}\"`, or download releases with `gh release download`",
            marked.display(),
            installed.display()
        ));
    }
    // The copy replaced the app under the same id, so LaunchServices would
    // keep its earlier record (and icon).
    if let Err(e) = launchctl.register_app(&t.app()) {
        warnings.push(format!(
            "{APP_NAME} could not be registered with LaunchServices ({}); notifications may show an earlier icon, and install went on",
            e.detail
        ));
    }

    let binary = t.installed_binary();
    fs::create_dir_all(&t.local_bin)?;
    let link = link_binary(&t.link(), &binary, &t.legacy_bin())?;
    if link == LinkOutcome::LeftAlone {
        warnings.push(format!(
            "{} is not a link to {} (it is {}); it was left alone, so `agent-office` on PATH may run something else",
            t.link().display(),
            binary.display(),
            describe(&t.link())
        ));
    }
    if !on_path(&t.local_bin, path_var) {
        warnings.push(format!(
            "{} is not on PATH; hooks run the bare name `agent-office`",
            t.local_bin.display()
        ));
    }

    if let Err(e) = remove_legacy(t, launchctl, &mut UninstallReport::default()) {
        warnings.push(format!(
            "the older layout in {} could not be removed fully ({e}); uninstall removes it",
            t.home.display()
        ));
    }

    // The integration the agent host runs is the one this binary carries.
    // A failure is a warning, so install never stops halfway over it. The
    // host is asked to refresh it only once the service has started, so a
    // failed start isn't held up by the host.
    let integration_written = match host::write_integration(&t.home) {
        Ok(()) => true,
        Err(warning) => {
            warnings.push(warning);
            false
        }
    };

    fs::create_dir_all(&t.logs)?;
    fs::create_dir_all(&t.launch_agents)?;
    let plist = t.plist();
    let plist_text = render_plist(t, &plist_path(path_var));
    paths::write_atomic(&plist, plist_text.as_bytes(), 0o644)?;
    // Not loaded is fine: this may be the first install.
    let _ = launchctl.bootout();
    wait_until_unloaded(launchctl);
    bootstrap_with_retry(launchctl, &plist)?;
    if let Err(warning) = install_menu(t, launchctl) {
        warnings.push(warning);
    }
    if integration_written {
        warnings.extend(host::refresh_integration(path_var));
    }
    Ok(InstallReport {
        app: t.app(),
        binary,
        plist,
        link,
        warnings,
    })
}

/// Step 8 of [`install`]: the menu's job. An error is the warning to give.
fn install_menu(t: &Targets, launchctl: &mut dyn Launchctl) -> Result<(), String> {
    let exe = t.app_executable();
    if !is_executable(&exe) {
        return Err(format!(
            "the menu bar app was not installed: {} is not an executable file",
            exe.display()
        ));
    }
    let plist = t.menu_plist();
    write_menu_plist(t, &render_menu_plist(t)).map_err(|e| {
        format!(
            "the menu bar app's plist could not be written to {} ({e}); the service is running without it",
            plist.display()
        )
    })?;
    // Not loaded is fine: this may be the first install.
    let _ = launchctl.bootout_label(MENU_LABEL);
    // The service just started loads the menu too (`load_menu`); a job it
    // loaded after the old one went is the one wanted. An old job still
    // there is not, so then a refused bootstrap is retried and warned about.
    let gone = wait_until_label_unloaded(launchctl, MENU_LABEL);
    let loaded_meanwhile = gone.then_some(MENU_LABEL);
    bootstrap_retrying(launchctl, &plist, loaded_meanwhile).map_err(|e| {
        format!(
            "the menu bar app could not be started ({}); the service is running, and loads it again when it next starts",
            e.detail
        )
    })
}

/// Writes the menu's plist `text` (temp file and rename), making the
/// LaunchAgents and logs folders first.
fn write_menu_plist(t: &Targets, text: &str) -> io::Result<()> {
    fs::create_dir_all(&t.logs)?;
    fs::create_dir_all(&t.launch_agents)?;
    paths::write_atomic(&t.menu_plist(), text.as_bytes(), 0o644)
}

/// Whether `path` is a file (links followed) with an execute bit set.
fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Warning codes for the menu's job, in plain words with no detail, so
/// the service can log them as they are.
pub const MENU_APP_MISSING: &str = "menu_app_missing";
pub const MENU_PLIST_FAILED: &str = "menu_plist_write_failed";
pub const MENU_BOOTSTRAP_FAILED: &str = "menu_bootstrap_failed";
pub const MENU_KICKSTART_FAILED: &str = "menu_kickstart_failed";

/// Why the menu's job couldn't be loaded: a code from the `MENU_*` set and
/// a detail for a person.
struct MenuFailure {
    code: &'static str,
    detail: String,
}

/// Loads the menu's job of `t`: writes its plist when it is missing or
/// differs from [`render_menu_plist`], then bootstraps the job when it
/// isn't loaded. A loaded job is left alone (it may have exited cleanly
/// after a Quit). Writes and loads nothing when the app's main executable
/// isn't an executable file, so launchd never retries a missing program.
fn load_menu(t: &Targets, launchctl: &mut dyn Launchctl) -> Result<(), MenuFailure> {
    let exe = t.app_executable();
    if !is_executable(&exe) {
        return Err(MenuFailure {
            code: MENU_APP_MISSING,
            detail: format!("{} is not an executable file", exe.display()),
        });
    }
    let plist = t.menu_plist();
    let text = render_menu_plist(t);
    if fs::read_to_string(&plist).ok().as_deref() != Some(text.as_str()) {
        write_menu_plist(t, &text).map_err(|e| MenuFailure {
            code: MENU_PLIST_FAILED,
            detail: format!("{} could not be written: {e}", plist.display()),
        })?;
    }
    // Another caller (the service's start-up, or a CLI command) may load
    // it meanwhile: loaded is what was wanted.
    if !launchctl.is_label_loaded(MENU_LABEL)
        && let Err(e) = bootstrap_retrying(launchctl, &plist, Some(MENU_LABEL))
    {
        return Err(MenuFailure {
            code: MENU_BOOTSTRAP_FAILED,
            detail: e.detail,
        });
    }
    Ok(())
}

/// What the installed service runs at every start, after the notifier:
/// [`load_menu`], with any failure returned as one of the `MENU_*` codes
/// (no detail, so it can be logged as it is). The caller decides that this
/// is the installed binary in its own home.
pub fn ensure_menu_job(t: &Targets, launchctl: &mut dyn Launchctl) -> Vec<String> {
    load_menu(t, launchctl)
        .err()
        .map(|f| f.code.to_owned())
        .into_iter()
        .collect()
}

/// `service start`: starts the service of `t` and its menu.
///
/// The service's plist must be there and name this home, else nothing runs
/// and the error says to run `agent-office service install`. A loaded
/// service is kickstarted (a running one is left alone), else its plist is
/// bootstrapped; a failure here is the error. Then the menu is loaded as
/// [`ensure_menu_job`] does and kickstarted without kill, so a menu that
/// quit comes back and a running one is left alone; a menu failure is a
/// returned warning code, since the service is what agents need. Waiting
/// for the service to answer is the caller's.
pub fn start(t: &Targets, launchctl: &mut dyn Launchctl) -> Result<Vec<String>, Error> {
    own_service(t)?;
    if launchctl.is_loaded() {
        launchctl.kickstart(LABEL, false)?;
    } else {
        bootstrap_with_retry(launchctl, &t.plist())?;
    }
    let mut warnings = Vec::new();
    match load_menu(t, launchctl) {
        Ok(()) => {
            if launchctl.kickstart(MENU_LABEL, false).is_err() {
                warnings.push(MENU_KICKSTART_FAILED.to_owned());
            }
        }
        Err(f) => warnings.push(f.code.to_owned()),
    }
    Ok(warnings)
}

/// Whether the service's plist of `t` is there and names `t`'s home.
pub fn service_installed(t: &Targets) -> bool {
    fs::read_to_string(t.plist())
        .ok()
        .and_then(|text| plist_home(&text))
        .is_some_and(|home| same_dir(&home, &t.home))
}

/// The error `uninstall` refuses with before anything is booted out or
/// removed when the service's plist names another home than `t`'s, so an
/// uninstall run for a scratch home never takes this user's service and app
/// away. No plist, or one that can't be read or names no home, is not
/// refused: uninstall then clears what is left.
fn not_another_homes_service(t: &Targets) -> Result<(), Error> {
    let Some(other) = fs::read_to_string(t.plist())
        .ok()
        .and_then(|text| plist_home(&text))
        .filter(|home| !same_dir(home, &t.home))
    else {
        return Ok(());
    };
    Err(Error::Io(io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "the installed service runs on {}, not {}; nothing was uninstalled",
            other.display(),
            t.home.display()
        ),
    )))
}

/// [`service_installed`], or the error `start`, `stop` and `start_menu`
/// refuse with before any `launchctl` call, so a command run for another
/// home never touches this user's jobs.
fn own_service(t: &Targets) -> Result<(), Error> {
    if service_installed(t) {
        return Ok(());
    }
    Err(Error::Io(io::Error::new(
        io::ErrorKind::NotFound,
        format!(
            "no service is installed for {}: run agent-office service install",
            t.home.display()
        ),
    )))
}

/// Whether two paths name the same folder, links resolved where they can
/// be.
pub fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// `service stop`: boots the service's job out and waits up to
/// [`UNLOAD_WAIT`] for it to go. `false` when it wasn't loaded, and then
/// nothing is booted out. The menu's job is left alone. Refused, with no
/// `launchctl` call, unless the service's plist names `t`'s home.
pub fn stop(t: &Targets, launchctl: &mut dyn Launchctl) -> Result<bool, Error> {
    own_service(t)?;
    if !launchctl.is_loaded() {
        return Ok(false);
    }
    launchctl.bootout()?;
    wait_until_unloaded(launchctl);
    Ok(true)
}

/// `menu`: loads the menu's job of `t` as [`ensure_menu_job`] does and
/// kickstarts it without kill, so a running menu is left alone. Refused,
/// with nothing written or run, unless the service's plist names `t`'s
/// home, so a run for another home never rewrites this user's menu plist.
/// Any failure, a missing app executable included, is the error.
pub fn start_menu(t: &Targets, launchctl: &mut dyn Launchctl) -> Result<(), Error> {
    own_service(t)?;
    load_menu(t, launchctl).map_err(|f| Error::Io(io::Error::other(f.detail)))?;
    launchctl.kickstart(MENU_LABEL, false)?;
    Ok(())
}

/// Step 2 of [`install`]: puts `source_app` (canonical) at the installed
/// app's path, unless it is already the installed app. A failure to copy
/// or place it is an error, and leaves the installed app as it was; a
/// failure to remove an old copy warns.
fn place_app(t: &Targets, source_app: &Path, warnings: &mut Vec<String>) -> Result<(), Error> {
    // A copy whose process still runs may be a service staging an update.
    for leftover in app_temps(&t.applications)?
        .into_iter()
        .filter(|temp| !temp_owner_alive(temp))
    {
        if let Err(e) = remove_any(&leftover) {
            warnings.push(format!(
                "a copy a cut-short install left could not be removed from {} ({e})",
                leftover.display()
            ));
        }
    }
    let installed = t.app();
    if fs::canonicalize(&installed).is_ok_and(|app| app == source_app) {
        return Ok(());
    }
    fs::create_dir_all(&t.applications)?;
    let temp = t
        .applications
        .join(format!(".{APP_NAME}.{}.tmp", std::process::id()));
    remove_any(&temp)?;
    if let Err(e) = copy_tree(source_app, &temp).and_then(|()| swap_into_place(&temp, &installed)) {
        let _ = remove_any(&temp);
        return Err(e.into());
    }
    // `temp` now holds the earlier app, if there was one.
    if let Err(e) = remove_any(&temp) {
        warnings.push(format!(
            "the earlier app could not be removed from {} ({e}); the next install or uninstall removes it",
            temp.display()
        ));
    }
    Ok(())
}

/// Puts the folder `from` at `to`: when `to` exists the two trade places in
/// one step, so `from` then holds what was at `to`; else a plain rename.
pub fn swap_into_place(from: &Path, to: &Path) -> io::Result<()> {
    match fs::symlink_metadata(to) {
        Ok(_) => paths::rename_swap(from, to),
        Err(e) if e.kind() == io::ErrorKind::NotFound => fs::rename(from, to),
        Err(e) => Err(e),
    }
}

/// The temp copies of the app install and the update swap leave in
/// `applications` when cut short: real folders named
/// `.Agent Office.app.<pid>.tmp`.
pub fn app_temps(applications: &Path) -> io::Result<Vec<PathBuf>> {
    let mut temps = Vec::new();
    let entries = match fs::read_dir(applications) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(temps),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        if is_app_temp(&entry.file_name().to_string_lossy()) && entry.file_type()?.is_dir() {
            temps.push(entry.path());
        }
    }
    temps.sort();
    Ok(temps)
}

/// `.Agent Office.app.<pid>.tmp`.
fn is_app_temp(name: &str) -> bool {
    app_temp_pid(name).is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
}

/// The `<pid>` part of `.Agent Office.app.<pid>.tmp`.
fn app_temp_pid(name: &str) -> Option<&str> {
    name.strip_prefix('.')
        .and_then(|rest| rest.strip_prefix(APP_NAME))
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|rest| rest.strip_suffix(".tmp"))
}

/// Whether the process named in the temp copy `temp`'s name still runs
/// (`kill(pid, 0)` succeeds, or is refused for another user's process).
fn temp_owner_alive(temp: &Path) -> bool {
    let Some(pid) = temp.file_name().and_then(|n| {
        app_temp_pid(&n.to_string_lossy()).and_then(|p| p.parse::<libc::pid_t>().ok())
    }) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    // SAFETY: signal 0 only checks that the process exists.
    let found = unsafe { libc::kill(pid, 0) } == 0;
    found || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Whether `path` itself carries the quarantine attribute.
#[cfg(target_os = "macos")]
fn quarantined(path: &Path) -> bool {
    let (Ok(path), Ok(name)) = (
        std::ffi::CString::new(path.as_os_str().as_encoded_bytes()),
        std::ffi::CString::new(QUARANTINE),
    ) else {
        return false;
    };
    // SAFETY: both are valid NUL-terminated strings; a null buffer of
    // size 0 only asks for the value's size.
    let size = unsafe {
        libc::getxattr(
            path.as_ptr(),
            name.as_ptr(),
            std::ptr::null_mut(),
            0,
            0,
            libc::XATTR_NOFOLLOW,
        )
    };
    size >= 0
}

/// Never on Linux, which has no quarantine. Only the tests run there.
#[cfg(not(target_os = "macos"))]
fn quarantined(_path: &Path) -> bool {
    false
}

/// Uninstalls Agent Office: boots the menu's job out and removes its plist,
/// then boots the service out and removes its plist (bootout errors
/// ignored, since either may not be loaded); the `~/.local/bin/agent-office`
/// symlink only if it points to the installed binary or the older layout's;
/// the app, when it is a real folder whose `Info.plist` names [`APP_ID`]
/// ([`is_our_app`]; else it is left alone), after LaunchServices is told to
/// forget it (errors ignored), and any temp copies of it in
/// `~/Applications`; the older layout ([`remove_legacy`]); the app an
/// update kept, `<home>/updates/previous/`; and the work
/// folders a cut-short write of the agent host's integration left
/// ([`host::remove_integration_leftovers`]; the integration itself is
/// kept). Nothing else, in `~/Applications` or the home (the database
/// included), is ever removed. Refused, with nothing run or removed, when
/// the service's plist names another home ([`not_another_homes_service`]).
pub fn uninstall(t: &Targets, launchctl: &mut dyn Launchctl) -> Result<UninstallReport, Error> {
    not_another_homes_service(t)?;
    let mut report = UninstallReport::default();
    // The menu's job first, so it never sees the service go.
    let _ = launchctl.bootout_label(MENU_LABEL);
    let menu_plist = t.menu_plist();
    match fs::remove_file(&menu_plist) {
        Ok(()) => report.removed.push(menu_plist),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let _ = launchctl.bootout();

    let plist = t.plist();
    match fs::remove_file(&plist) {
        Ok(()) => report.removed.push(plist),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }

    let link = t.link();
    match fs::symlink_metadata(&link) {
        Ok(meta)
            if meta.file_type().is_symlink()
                && (points_to(&link, &t.installed_binary())
                    || points_to(&link, &t.legacy_bin())) =>
        {
            fs::remove_file(&link)?;
            report.removed.push(link);
        }
        Ok(_) => report.left_alone.push(link),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }

    let app = t.app();
    match fs::symlink_metadata(&app) {
        Ok(meta) if meta.is_dir() && is_our_app(&app) => {
            // So no stale record is left behind; errors are ignored.
            let _ = launchctl.unregister_app(&app);
            fs::remove_dir_all(&app)?;
            report.removed.push(app);
        }
        Ok(_) => report.left_alone.push(app),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    for copy in app_temps(&t.applications)? {
        fs::remove_dir_all(&copy)?;
        report.removed.push(copy);
    }

    remove_legacy(t, launchctl, &mut report)?;
    // The app an update kept for the start guard.
    let previous = crate::update::guard::previous_dir(&t.home);
    if fs::symlink_metadata(&previous).is_ok() {
        remove_any(&previous)?;
        report.removed.push(previous);
    }
    // Work folders a cut-short integration write left.
    report
        .removed
        .extend(host::remove_integration_leftovers(&t.home)?);
    Ok(report)
}

/// Copies the folder `from` to `to` (which must not exist): folders,
/// files with their modes, and symlinks as symlinks.
pub fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_symlink() {
            symlink(fs::read_link(entry.path())?, &target)?;
        } else if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    let mode = fs::metadata(from)?.permissions().mode();
    fs::set_permissions(to, fs::Permissions::from_mode(mode))
}

/// Removes whatever is at `path` (a folder with its contents, a file or a
/// symlink); nothing there is fine.
pub fn remove_any(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Removes the older layout from the home: the notifier helper
/// `<home>/AgentOfficeNotifier.app` when it is a real folder (after
/// LaunchServices is told to forget it, errors ignored) and the copies of
/// it an install left (real folders named `.AgentOfficeNotifier.app.<pid>.tmp`
/// or `.old`); then in `<home>/bin` only the binary and install's temp
/// files, and the folder itself if that leaves it empty. A `<home>/bin`
/// that isn't a real folder, or that still holds something else, is left
/// alone. Nothing else in the home is touched.
pub fn remove_legacy(
    t: &Targets,
    launchctl: &mut dyn Launchctl,
    report: &mut UninstallReport,
) -> Result<(), Error> {
    let bundle = t.legacy_bundle();
    match fs::symlink_metadata(&bundle) {
        Ok(meta) if meta.is_dir() => {
            let _ = launchctl.unregister_app(&bundle);
            fs::remove_dir_all(&bundle)?;
            report.removed.push(bundle);
        }
        Ok(_) => report.left_alone.push(bundle),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }

    let mut copies: Vec<PathBuf> = Vec::new();
    match fs::read_dir(&t.home) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry?;
                let name = entry.file_name();
                if is_notifier_temp(&name.to_string_lossy()) && entry.file_type()?.is_dir() {
                    copies.push(entry.path());
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    copies.sort();
    for copy in copies {
        fs::remove_dir_all(&copy)?;
        report.removed.push(copy);
    }

    let binary = t.legacy_bin();
    let Some(bin) = binary.parent().map(Path::to_owned) else {
        return Ok(());
    };
    match fs::symlink_metadata(&bin) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            report.left_alone.push(bin);
            return Ok(());
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    }
    match fs::symlink_metadata(&binary) {
        Ok(meta) if !meta.is_dir() => {
            fs::remove_file(&binary)?;
            report.removed.push(binary);
        }
        Ok(_) => report.left_alone.push(binary),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let mut temps: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(&bin)? {
        let entry = entry?;
        let name = entry.file_name();
        if is_install_temp(&name.to_string_lossy()) && entry.file_type()?.is_file() {
            temps.push(entry.path());
        }
    }
    temps.sort();
    for temp in temps {
        fs::remove_file(&temp)?;
        report.removed.push(temp);
    }
    match fs::remove_dir(&bin) {
        Ok(()) => report.removed.push(bin),
        Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => report.left_alone.push(bin),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

/// The names the older layout's install gave the helper's copies while it
/// swapped them: `.AgentOfficeNotifier.app.<pid>.tmp` and `.old`.
fn is_notifier_temp(name: &str) -> bool {
    name.strip_prefix('.')
        .and_then(|rest| rest.strip_prefix(LEGACY_BUNDLE))
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|rest| {
            rest.strip_suffix(".tmp")
                .or_else(|| rest.strip_suffix(".old"))
        })
        .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
}

/// The temp files `paths::write_atomic` left in `<home>/bin` when an
/// install of the older layout's binary was cut short:
/// `.agent-office.<pid>.tmp`.
fn is_install_temp(name: &str) -> bool {
    name.strip_prefix(".agent-office.")
        .and_then(|rest| rest.strip_suffix(".tmp"))
        .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
}

/// What is at `path`, for a warning: a symlink's target, or its kind.
fn describe(path: &Path) -> String {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => match fs::read_link(path) {
            Ok(target) => format!("a link to {}", target.display()),
            Err(_) => "a link".to_owned(),
        },
        Ok(meta) if meta.is_dir() => "a folder".to_owned(),
        Ok(_) => "a file".to_owned(),
        Err(_) => "unreadable".to_owned(),
    }
}

/// Makes `link` a symlink to `binary` when nothing is there, and replaces
/// a symlink to the older layout's binary `legacy` (temp link and rename).
/// Anything else that is there and isn't already our symlink is left alone.
fn link_binary(link: &Path, binary: &Path, legacy: &Path) -> io::Result<LinkOutcome> {
    match fs::symlink_metadata(link) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            symlink(binary, link)?;
            Ok(LinkOutcome::Created)
        }
        Err(e) => Err(e),
        Ok(meta) if meta.file_type().is_symlink() && points_to(link, binary) => {
            Ok(LinkOutcome::AlreadyOurs)
        }
        Ok(meta) if meta.file_type().is_symlink() && points_to(link, legacy) => {
            let temp = link.with_file_name(format!(".agent-office.{}.link", std::process::id()));
            let _ = fs::remove_file(&temp);
            symlink(binary, &temp)?;
            if let Err(e) = fs::rename(&temp, link) {
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
            Ok(LinkOutcome::Replaced)
        }
        Ok(_) => Ok(LinkOutcome::LeftAlone),
    }
}

/// Whether the symlink at `link` points to `binary`: its target, resolved
/// against the link's folder when relative, is the same path once `.` and
/// `..` are folded, or resolves to the same file.
fn points_to(link: &Path, binary: &Path) -> bool {
    let Ok(target) = fs::read_link(link) else {
        return false;
    };
    let target = match link.parent() {
        Some(dir) if target.is_relative() => dir.join(target),
        _ => target,
    };
    if fold(&target) == fold(binary) {
        return true;
    }
    matches!(
        (fs::canonicalize(&target), fs::canonicalize(binary)),
        (Ok(a), Ok(b)) if a == b
    )
}

/// Folds `.` and `..` out of a path without touching the file system.
fn fold(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(part);
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// Whether `dir` is one of the folders in a `PATH` value.
fn on_path(dir: &Path, path_var: Option<&OsStr>) -> bool {
    path_var.is_some_and(|p| std::env::split_paths(p).any(|d| d == dir))
}

#[cfg(test)]
mod tests {
    #[test]
    fn plist_home_reads_what_render_plist_wrote() {
        for home in ["/tmp/a b/home", "/tmp/x&y<'\">"] {
            let t = Targets::for_user(Path::new("/tmp/user"), PathBuf::from(home));
            let text = render_plist(&t, DEFAULT_PATH);
            assert_eq!(plist_home(&text), Some(PathBuf::from(home)));
        }
        assert_eq!(plist_home("<plist><dict></dict></plist>"), None);
    }

    use super::*;

    #[test]
    fn run_limited_kills_a_tool_past_its_limit() {
        let mut slow = Command::new("/bin/sleep");
        slow.arg("5");
        let started = std::time::Instant::now();
        let e = run_limited(slow, "sleep", Duration::from_millis(200)).unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(e.exit, None);
        assert!(e.detail.contains("took longer"), "{}", e.detail);
        assert!(run_limited(Command::new("/usr/bin/true"), "true", REGISTER_LIMIT).is_ok());
        let e = run_limited(Command::new("/usr/bin/false"), "false", REGISTER_LIMIT).unwrap_err();
        assert_eq!(e.exit, Some(1));
    }

    #[test]
    fn fold_removes_dot_and_dot_dot() {
        assert_eq!(fold(Path::new("/a/b/./../c")), Path::new("/a/c"));
        assert_eq!(fold(Path::new("/a/b/c/../../d")), Path::new("/a/d"));
    }

    #[test]
    fn on_path_matches_whole_entries() {
        let dir = Path::new("/u/.local/bin");
        assert!(on_path(dir, Some(OsStr::new("/bin:/u/.local/bin/"))));
        assert!(!on_path(dir, Some(OsStr::new("/bin:/u/.local/bin2"))));
        assert!(!on_path(dir, None));
    }

    #[test]
    fn install_temp_names_match_only_our_pattern() {
        assert!(is_install_temp(".agent-office.123.tmp"));
        assert!(!is_install_temp(".agent-office..tmp"));
        assert!(!is_install_temp(".agent-office.12a.tmp"));
        assert!(!is_install_temp("agent-office.123.tmp"));
        assert!(!is_install_temp(".agent-office.123.tmp.keep"));
    }

    #[test]
    fn notifier_temp_names_match_only_our_pattern() {
        assert!(is_notifier_temp(".AgentOfficeNotifier.app.123.tmp"));
        assert!(is_notifier_temp(".AgentOfficeNotifier.app.123.old"));
        assert!(!is_notifier_temp(".AgentOfficeNotifier.app..tmp"));
        assert!(!is_notifier_temp(".AgentOfficeNotifier.app.12a.old"));
        assert!(!is_notifier_temp("AgentOfficeNotifier.app.123.tmp"));
        assert!(!is_notifier_temp("AgentOfficeNotifier.app"));
        assert!(!is_notifier_temp(".AgentOfficeNotifier.app.123.tmp.keep"));
    }

    #[test]
    fn app_temp_names_match_only_our_pattern() {
        assert!(is_app_temp(".Agent Office.app.123.tmp"));
        assert!(!is_app_temp(".Agent Office.app..tmp"));
        assert!(!is_app_temp(".Agent Office.app.12a.tmp"));
        assert!(!is_app_temp("Agent Office.app.123.tmp"));
        assert!(!is_app_temp("Agent Office.app"));
        assert!(!is_app_temp(".Agent Office.app.123.tmp.keep"));
    }

    #[test]
    fn containing_app_needs_contents_macos_of_an_app() {
        let app = Path::new("/x/Agent Office.app");
        assert_eq!(
            containing_app(&app.join("Contents/MacOS/agent-office")),
            Some(app.to_owned())
        );
        assert_eq!(
            containing_app(Path::new("/x/Other.app/Contents/MacOS/agent-office")),
            Some(PathBuf::from("/x/Other.app"))
        );
        for bare in [
            "/x/target/release/agent-office",
            "/x/Agent Office.app/Contents/Resources/agent-office",
            "/x/Agent Office/Contents/MacOS/agent-office",
            "/x/.app/Contents/MacOS/agent-office",
            "/agent-office",
        ] {
            assert_eq!(containing_app(Path::new(bare)), None, "{bare}");
        }
    }

    #[test]
    fn system_launchctl_uses_the_gui_domain() {
        assert_eq!(SystemLaunchctl::new(501).domain, "gui/501");
    }
}
