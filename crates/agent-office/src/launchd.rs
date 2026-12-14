//! The launchd install: a per-user LaunchAgent that keeps
//! `agent-office service run` going, and the copy of the binary it runs.
//!
//! Every path install and uninstall touch comes from a [`Targets`], and
//! every `launchctl` call goes through the [`Launchctl`] trait, so tests run
//! both against a temporary folder and a fake.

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

/// The launchd label.
pub const LABEL: &str = "local.agent-office";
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
/// The notifier helper's bundle name, beside the build's binary folder
/// (`<exe dir>/../notifier/`) and in the home.
pub const NOTIFIER_BUNDLE: &str = "AgentOfficeNotifier.app";
/// One log file for stdout and stderr; the service logs to stderr only.
const LOG_NAME: &str = "service.log";

/// Where install and uninstall read and write.
#[derive(Debug, Clone)]
pub struct Targets {
    /// The service home. Install adds `bin/` and the notifier helper to
    /// it; nothing else in it is ever touched.
    pub home: PathBuf,
    /// The logs folder, `~/Library/Logs/agent-office`.
    pub logs: PathBuf,
    /// `~/Library/LaunchAgents`.
    pub launch_agents: PathBuf,
    /// `~/.local/bin`.
    pub local_bin: PathBuf,
}

impl Targets {
    /// The real targets: the home from [`paths::home`] and the rest under
    /// the user's `HOME`.
    pub fn from_env() -> Result<Self, Error> {
        let user = paths::user_home()?;
        Ok(Self {
            home: paths::home()?,
            logs: user.join("Library/Logs/agent-office"),
            launch_agents: user.join("Library/LaunchAgents"),
            local_bin: user.join(".local/bin"),
        })
    }

    /// `<home>/bin`.
    pub fn bin_dir(&self) -> PathBuf {
        self.home.join("bin")
    }

    /// `<home>/bin/agent-office`, the binary launchd runs.
    pub fn binary(&self) -> PathBuf {
        self.bin_dir().join(BIN_NAME)
    }

    /// `~/Library/LaunchAgents/local.agent-office.plist`.
    pub fn plist(&self) -> PathBuf {
        self.launch_agents.join(format!("{LABEL}.plist"))
    }

    /// `~/.local/bin/agent-office`, the symlink that puts the bare name on
    /// `PATH`.
    pub fn link(&self) -> PathBuf {
        self.local_bin.join(BIN_NAME)
    }

    /// `<home>/AgentOfficeNotifier.app`, the installed notifier helper.
    pub fn notifier_bundle(&self) -> PathBuf {
        self.home.join(NOTIFIER_BUNDLE)
    }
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

/// The system calls install and uninstall make (`launchctl`, and
/// LaunchServices for the notifier helper), and the waits between them.
pub trait Launchctl {
    /// Stops and unloads the service. Fails when it isn't loaded.
    fn bootout(&mut self) -> Result<(), LaunchctlError>;
    /// Loads the plist and, through RunAtLoad, starts the service.
    fn bootstrap(&mut self, plist: &Path) -> Result<(), LaunchctlError>;
    /// Whether the job is still loaded.
    fn is_loaded(&mut self) -> bool;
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

    fn service_target(&self) -> String {
        format!("{}/{LABEL}", self.domain)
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

    /// `launchctl bootout gui/<uid>/local.agent-office`
    fn bootout(&mut self) -> Result<(), LaunchctlError> {
        let mut cmd = Command::new("launchctl");
        cmd.arg("bootout").arg(self.service_target());
        run_system(cmd, "launchctl bootout")
    }

    /// `launchctl bootstrap gui/<uid> <plist>`
    fn bootstrap(&mut self, plist: &Path) -> Result<(), LaunchctlError> {
        let mut cmd = Command::new("launchctl");
        cmd.arg("bootstrap").arg(&self.domain).arg(plist);
        run_system(cmd, "launchctl bootstrap")
    }

    /// `launchctl print gui/<uid>/local.agent-office`, which exits non-zero
    /// once the job is gone. If `launchctl` can't be run, the job counts as
    /// gone, and `bootstrap` reports the real problem.
    fn is_loaded(&mut self) -> bool {
        Command::new("launchctl")
            .arg("print")
            .arg(self.service_target())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

/// A stand-in program for both `launchctl` and `lsregister`, for tests
/// under test hooks: it runs `<program> launchctl <args>` or `<program>
/// lsregister <args>`, so the real tools never run.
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
    fn bootout(&mut self) -> Result<(), LaunchctlError> {
        let mut cmd = self.command("launchctl");
        cmd.arg("bootout").arg(format!("{}/{LABEL}", self.domain));
        run_system(cmd, "launchctl bootout")
    }

    fn bootstrap(&mut self, plist: &Path) -> Result<(), LaunchctlError> {
        let mut cmd = self.command("launchctl");
        cmd.arg("bootstrap").arg(&self.domain).arg(plist);
        run_system(cmd, "launchctl bootstrap")
    }

    fn is_loaded(&mut self) -> bool {
        false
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

/// Waits, up to [`UNLOAD_WAIT`], until a booted-out job is gone.
pub fn wait_until_unloaded(launchctl: &mut dyn Launchctl) {
    let mut waited = Duration::ZERO;
    while waited < UNLOAD_WAIT && launchctl.is_loaded() {
        launchctl.sleep(UNLOAD_POLL);
        waited += UNLOAD_POLL;
    }
}

/// `bootstrap`, retried after each wait in [`BOOTSTRAP_BACKOFF`] while it
/// fails with one of [`RETRYABLE_BOOTSTRAP_EXITS`]. Any other failure is
/// returned at once.
pub fn bootstrap_with_retry(
    launchctl: &mut dyn Launchctl,
    plist: &Path,
) -> Result<(), LaunchctlError> {
    let mut waits = BOOTSTRAP_BACKOFF.iter();
    loop {
        match launchctl.bootstrap(plist) {
            Err(e)
                if e.exit
                    .is_some_and(|c| RETRYABLE_BOOTSTRAP_EXITS.contains(&c)) =>
            {
                match waits.next() {
                    Some(wait) => launchctl.sleep(*wait),
                    None => return Err(e),
                }
            }
            result => return result,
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

/// The LaunchAgent plist for a service on `home`, logging to `logs`, with
/// `path` as its `PATH`.
///
/// It runs `<home>/bin/agent-office service run` at load and keeps it
/// alive, at most once every 10 s. `AGENT_OFFICE_HOME` is set to `home`, so
/// a service installed for a home other than the default runs on that home;
/// `PATH` is how the service finds the agent host's program.
pub fn render_plist(home: &Path, logs: &Path, path: &str) -> String {
    let binary = home.join("bin").join(BIN_NAME);
    let log = logs.join(LOG_NAME);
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
        binary = s(&binary),
        home = s(home),
        path = xml_escape(path),
        throttle = THROTTLE_SECS,
        log = s(&log),
    )
}

/// Whether the plist on disk (`on_disk`, `None` when there is none) differs
/// from what install would write now for `home`, `logs` and `path`: it is
/// missing, carries another `PATH` or none, or was written by a build that
/// rendered it differently.
pub fn plist_outdated(on_disk: Option<&str>, home: &Path, logs: &Path, path: &str) -> bool {
    on_disk != Some(render_plist(home, logs, path).as_str())
}

/// The home a plist's service runs on: its `AGENT_OFFICE_HOME`, as
/// [`render_plist`] writes it. `None` when the plist doesn't carry one.
pub fn plist_home(text: &str) -> Option<PathBuf> {
    let after = &text[text.find("<key>AGENT_OFFICE_HOME</key>")?..];
    let value = &after[after.find("<string>")? + "<string>".len()..];
    let value = &value[..value.find("</string>")?];
    Some(PathBuf::from(xml_unescape(value)))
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
    /// Something else was there, and it was left alone.
    LeftAlone,
}

#[derive(Debug, Serialize)]
pub struct InstallReport {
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

/// Installs the service from the binary at `source`. Safe to run again.
///
/// 1. Copies `source` to a temp file in `<home>/bin/` and renames it into
///    place as `<home>/bin/agent-office`, so a running binary is never
///    overwritten in place.
/// 2. Symlinks `~/.local/bin/agent-office` to it, unless something else is
///    already there, which is left alone with a warning. Warns too when
///    `~/.local/bin` isn't on `path_var`.
/// 3. Copies the notifier helper `<exe dir>/../notifier/AgentOfficeNotifier.app`,
///    when there is one, to a temp name in the home and renames it into
///    place as `<home>/AgentOfficeNotifier.app`, then has LaunchServices
///    register it again (a failure warns); with none, or when the copy
///    fails, warns and goes on, leaving any installed helper alone.
/// 4. Writes the agent host's integration ([`host::write_integration`]);
///    a failure warns.
/// 5. Writes the plist (temp file and rename), carrying `path_var` as its
///    `PATH` ([`plist_path`]), then boots out any loaded
///    service (errors ignored), waits up to 5 s for it to be gone, and
///    bootstraps the plist, retrying while launchd is still busy with the
///    old job.
/// 6. Once the service has started, and only if step 4 wrote the
///    integration, has the agent host refresh it
///    ([`host::refresh_integration`], with `path_var`); a failure warns.
pub fn install(
    t: &Targets,
    source: &Path,
    path_var: Option<&OsStr>,
    launchctl: &mut dyn Launchctl,
) -> Result<InstallReport, Error> {
    fs::create_dir_all(&t.home)?;
    fs::set_permissions(&t.home, fs::Permissions::from_mode(0o700))?;
    fs::create_dir_all(t.bin_dir())?;
    let binary = t.binary();
    let bytes = fs::read(source)?;
    paths::write_atomic(&binary, &bytes, 0o755)?;

    let mut warnings = Vec::new();
    fs::create_dir_all(&t.local_bin)?;
    let link = link_binary(&t.link(), &binary)?;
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

    let notifier = source
        .parent()
        .map(|dir| dir.join("..").join("notifier").join(NOTIFIER_BUNDLE));
    match notifier.filter(|n| n.is_dir()) {
        // A helper that can't be copied is a warning, like a missing one,
        // so install never stops halfway over it.
        Some(bundle) => match install_notifier(&bundle, &t.notifier_bundle()) {
            Ok(removal_warning) => {
                warnings.extend(removal_warning);
                // The copy replaced the bundle under the same id, so
                // LaunchServices would keep its earlier record (and icon).
                if let Err(e) = launchctl.register_app(&t.notifier_bundle()) {
                    warnings.push(format!(
                        "{NOTIFIER_BUNDLE} could not be registered with LaunchServices ({}); notifications may show an earlier icon, and install went on",
                        e.detail
                    ));
                }
            }
            Err(e) => {
                let left = if fs::symlink_metadata(t.notifier_bundle()).is_ok() {
                    "the earlier helper was kept"
                } else {
                    "none is installed, so notifications stay off"
                };
                warnings.push(format!(
                    "{NOTIFIER_BUNDLE} could not be installed in {} ({e}); {left}, and install went on",
                    t.home.display()
                ));
            }
        },
        None if fs::symlink_metadata(t.notifier_bundle()).is_ok() => warnings.push(format!(
            "no {NOTIFIER_BUNDLE} was found beside the binary (build it with macos/notifier/build.sh); the installed helper was kept"
        )),
        None => warnings.push(format!(
            "no {NOTIFIER_BUNDLE} was found beside the binary (build it with macos/notifier/build.sh); notifications stay off"
        )),
    }

    // The integration the agent host runs is the one this binary carries.
    // A failure is a warning, like the notifier's, so install never stops
    // halfway over it. The host is asked to refresh it only once the
    // service has started, so a failed start isn't held up by the host.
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
    let plist_text = render_plist(&t.home, &t.logs, &plist_path(path_var));
    paths::write_atomic(&plist, plist_text.as_bytes(), 0o644)?;
    // Not loaded is fine: this may be the first install.
    let _ = launchctl.bootout();
    wait_until_unloaded(launchctl);
    bootstrap_with_retry(launchctl, &plist)?;
    if integration_written {
        warnings.extend(host::refresh_integration(path_var));
    }
    Ok(InstallReport {
        binary,
        plist,
        link,
        warnings,
    })
}

/// Uninstalls the service: boots it out (errors ignored, since it may not
/// be loaded), then removes the plist, the `~/.local/bin/agent-office`
/// symlink only if it points to `<home>/bin/agent-office`, in
/// `<home>/bin` only our binary and install's temp files, then the folder
/// itself if that leaves it empty, and last the notifier helper
/// `<home>/AgentOfficeNotifier.app` when it is a real folder (after
/// LaunchServices is told to forget it, errors ignored), with any
/// copies of it install left behind (real folders named
/// `.AgentOfficeNotifier.app.<pid>.tmp` or `.old`), and the work folders a
/// cut-short write of the agent host's integration left
/// ([`host::remove_integration_leftovers`]; the integration itself is
/// kept). Nothing else, in `<home>/bin` or the rest of the home (the
/// database included), is ever removed.
pub fn uninstall(t: &Targets, launchctl: &mut dyn Launchctl) -> Result<UninstallReport, Error> {
    let _ = launchctl.bootout();
    let mut report = UninstallReport::default();

    let plist = t.plist();
    match fs::remove_file(&plist) {
        Ok(()) => report.removed.push(plist),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }

    let link = t.link();
    match fs::symlink_metadata(&link) {
        Ok(meta) if meta.file_type().is_symlink() && points_to(&link, &t.binary()) => {
            fs::remove_file(&link)?;
            report.removed.push(link);
        }
        Ok(_) => report.left_alone.push(link),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }

    remove_bin(t, &mut report)?;

    let bundle = t.notifier_bundle();
    match fs::symlink_metadata(&bundle) {
        Ok(meta) if meta.is_dir() => {
            // So no stale record is left behind; it may never have been
            // registered, so errors are ignored.
            let _ = launchctl.unregister_app(&bundle);
            fs::remove_dir_all(&bundle)?;
            report.removed.push(bundle);
        }
        Ok(_) => report.left_alone.push(bundle),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }

    // Copies an install of the helper left when it was cut short.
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
    // Work folders a cut-short integration write left.
    report
        .removed
        .extend(host::remove_integration_leftovers(&t.home)?);
    Ok(report)
}

/// The names install gives the helper's copies while it swaps them:
/// `.AgentOfficeNotifier.app.<pid>.tmp` and `.AgentOfficeNotifier.app.<pid>.old`.
fn is_notifier_temp(name: &str) -> bool {
    name.strip_prefix('.')
        .and_then(|rest| rest.strip_prefix(NOTIFIER_BUNDLE))
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|rest| {
            rest.strip_suffix(".tmp")
                .or_else(|| rest.strip_suffix(".old"))
        })
        .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
}

/// Copies the bundle at `source` to a temp name beside `dest` and renames
/// it into place. A bundle already at `dest` is first renamed aside and
/// removed after, so a helper that is running keeps its files. Failing to
/// remove that old copy is a warning, returned, not an error: the new
/// helper is in place and install goes on.
pub fn install_notifier(source: &Path, dest: &Path) -> Result<Option<String>, Error> {
    let dir = dest
        .parent()
        .ok_or_else(|| io::Error::other("the notifier path has no folder"))?;
    let pid = std::process::id();
    let temp = dir.join(format!(".{NOTIFIER_BUNDLE}.{pid}.tmp"));
    let old = dir.join(format!(".{NOTIFIER_BUNDLE}.{pid}.old"));
    remove_any(&temp)?;
    remove_any(&old)?;
    if let Err(e) = copy_tree(source, &temp) {
        let _ = remove_any(&temp);
        return Err(e.into());
    }
    let moved_aside = match fs::symlink_metadata(dest) {
        Ok(_) => {
            if let Err(e) = fs::rename(dest, &old) {
                let _ = remove_any(&temp);
                return Err(e.into());
            }
            true
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    if let Err(e) = fs::rename(&temp, dest) {
        // Put the earlier helper back.
        if moved_aside {
            let _ = fs::rename(&old, dest);
        }
        let _ = remove_any(&temp);
        return Err(e.into());
    }
    if moved_aside && let Err(e) = remove_any(&old) {
        return Ok(Some(format!(
            "the earlier notifier helper could not be removed from {} ({e}); uninstall removes it",
            old.display()
        )));
    }
    Ok(None)
}

/// Copies the folder `from` to `to` (which must not exist): folders,
/// files with their modes, and symlinks as symlinks.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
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
fn remove_any(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Removes our files from `<home>/bin`, then the folder if it is empty.
/// A `<home>/bin` that isn't a real folder (a symlink or a file), or that
/// still holds something else, is left alone.
fn remove_bin(t: &Targets, report: &mut UninstallReport) -> Result<(), Error> {
    let bin = t.bin_dir();
    match fs::symlink_metadata(&bin) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            report.left_alone.push(bin);
            return Ok(());
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    }

    let binary = t.binary();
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
        let name = name.to_string_lossy();
        if is_install_temp(&name) && entry.file_type()?.is_file() {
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

/// The temp files `paths::write_atomic` leaves when an install of the
/// binary is cut short: `.agent-office.<pid>.tmp`.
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

/// Makes `link` a symlink to `binary` when nothing is there. Anything that
/// is there and isn't already our symlink is left alone.
fn link_binary(link: &Path, binary: &Path) -> io::Result<LinkOutcome> {
    match fs::symlink_metadata(link) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            symlink(binary, link)?;
            Ok(LinkOutcome::Created)
        }
        Err(e) => Err(e),
        Ok(meta) if meta.file_type().is_symlink() && points_to(link, binary) => {
            Ok(LinkOutcome::AlreadyOurs)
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
            let text = render_plist(Path::new(home), Path::new("/tmp/logs"), DEFAULT_PATH);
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
    fn system_launchctl_uses_the_gui_domain() {
        assert_eq!(SystemLaunchctl::new(501).domain, "gui/501");
    }
}
