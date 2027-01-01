//! The agent host seam: what the service needs from the agent host whose
//! sessions it serves. Core and shared service code reach the host only
//! through this module; the binding for each host lives in a submodule.
//!
//! The service builds its [`Hosts`] at start, before the store thread, and
//! hands them to the store thread (label rules and orphan cleanup), the
//! runner and the browser routes. Each asks the host a session is stored
//! with.

pub mod claude_code;
pub mod codex;
pub mod delivery;
#[cfg(test)]
pub(crate) mod fake;
pub mod hooks;
pub mod plugin_files;
pub mod program;
pub mod skill;

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::SystemTime;

use ao_core::Claimed;
use ao_core::model::{AnswerId, HostId, SessionId};
use ao_core::runs::RunCandidate;
use ao_core::sessions::{LabelRule, OpenLabelRule};

use crate::cli::CliError;
use hooks::Profile;

/// What the liveness check found for a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    /// No process holds the session.
    Closed,
    /// A process holds it, or the check couldn't tell.
    Open,
    /// Only a session record of an unknown shape says it is open.
    OpenUnknownRecord,
    /// The host's session records aren't there, so the check can't tell;
    /// the session doesn't count as closed.
    NoRecords,
    /// The check failed, so it can't tell; the session doesn't count as
    /// closed, nor as open to a wake.
    Unknown,
}

/// Who starts a turn in an idle session when an answer comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeBy {
    /// The session's own agent, by keeping a background `wait` running.
    Agent,
    /// The service, so the session needs no `wait`.
    Service,
}

/// What a host needs to build the command that wakes a session.
#[derive(Debug, Clone, Copy)]
pub struct WakeTarget<'a> {
    pub session: &'a SessionId,
    /// As the session's hooks reported it. Any agent can report one.
    pub records_dir: &'a Path,
    /// The user's home.
    pub home: &'a Path,
    /// The folders to look for the program in, instead of the host's own:
    /// the test hook's.
    pub folders: Option<&'a [PathBuf]>,
}

/// What the service knows about whether a session's answers can reach it, for
/// its host to judge.
#[derive(Debug, Clone, Copy)]
pub struct ReachFacts<'a> {
    pub session: &'a SessionId,
    /// `None` when the service has no row of the session.
    pub records_dir: Option<&'a Path>,
    /// The user's home.
    pub home: Option<&'a Path>,
    /// Since when no `wait` for it has been connected; `None` while one is.
    pub no_wait_since_ms: Option<i64>,
    /// When its last signal came; `None` when none ever did.
    pub last_hook_ms: Option<i64>,
    /// The owner cut its last turn short.
    pub interrupted: bool,
    /// Since when an answer has been stuck on its way to it.
    pub stuck_since_ms: Option<i64>,
    /// When the service started.
    pub started_ms: i64,
}

/// Where a session opens in its host's own app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionLink {
    /// The address that brings the session up. Never shown to a browser.
    pub url: String,
    /// What the browser calls opening it. Never empty.
    pub label: &'static str,
}

/// The service-side work an agent host binding does.
pub trait AgentHost: Send + Sync + 'static {
    /// The id its sessions are stored with, in [`HostId`]'s form.
    fn id(&self) -> &'static str;
    /// The variables its sessions carry a session id in. A program the
    /// service starts for a session of another host must not inherit them: a
    /// service started by hand inside a session has that session's.
    fn session_vars(&self) -> &'static [&'static str];
    /// The resume program on `path_env`, then the binding's fallback
    /// folders.
    fn find_program(&self, path_env: Option<&str>, home: Option<&Path>) -> Option<PathBuf>;
    /// Whether the session is open. Blocking: reads files, may sleep 50 ms
    /// and run `ps`.
    fn liveness(&self, records_dir: &Path, session: &SessionId) -> Liveness;
    /// How long since the session's record last changed; None when none
    /// exists. Negative when it changed after `now`.
    fn quiet_age_ms(&self, records_dir: &Path, session: &SessionId, now: SystemTime)
    -> Option<i64>;
    /// Who wakes the host's idle sessions.
    fn woken_by(&self) -> WakeBy;
    /// The command that starts a turn in an idle session: program, arguments
    /// and environment, the same text for every session and nothing of any
    /// answer. The caller sets the folder, the process group and the stdio,
    /// and takes every host's [`Self::session_vars`] off it. `Err` is the
    /// code the wake is held back with. Asked only of a host whose
    /// [`Self::woken_by`] is [`WakeBy::Service`].
    fn wake_command(
        &self,
        target: &WakeTarget<'_>,
    ) -> Result<tokio::process::Command, &'static str>;
    /// Since when nothing can bring the session an answer while it is idle,
    /// in milliseconds; `None` while something can. Blocking, but short: it
    /// may look at one file.
    fn unreachable_since(&self, facts: &ReachFacts<'_>) -> Option<i64>;
    /// Whether a session of the host can be reopened with nobody attending
    /// it. When not, its answers stay held until the session takes them.
    fn can_resume(&self) -> bool;
    /// Program, args, `PATH` and host environment for a headless resume of
    /// `run`; the caller sets the folder, the process group and the stdio.
    /// `None` when [`Self::can_resume`] is false.
    fn resume_command(
        &self,
        program: &Path,
        run: &RunCandidate,
        home: Option<&Path>,
    ) -> Option<tokio::process::Command>;
    /// Whether a process command line is a resume of `session`.
    fn is_resume_command(&self, command_line: &str, session: &SessionId) -> bool;
    /// Delivery text for a run's input, and the answers it shows. It says
    /// more answers are held when one is left out, or when there may be
    /// `more` than were claimed.
    fn delivery_text(&self, claimed: &[Claimed], more: bool) -> (String, Vec<AnswerId>);
    /// How to label a session by its folder, for the store.
    fn label_rule(&self) -> LabelRule;
    /// The link that opens the session `host_ref` refers to, or `None`
    /// when the reference isn't in the host's form.
    fn session_link(&self, host_ref: &str) -> Option<SessionLink>;
    /// The label of [`Self::session_link`] by host reference, for the
    /// store.
    fn open_label_rule(&self) -> OpenLabelRule;
}

/// The host of a request that names none: the only one there was before
/// requests could name one (serve-several-agent-hosts D4). For a missing
/// field alone, never for a stored host this build doesn't know.
pub fn default_id() -> HostId {
    HostId::parse(claude_code::ID).expect("the binding's id is well formed")
}

/// The agent hosts the service serves, found by the id a session is stored
/// with. A stored id that none of them has gets `None`, never another host.
pub struct Hosts(Vec<Arc<dyn AgentHost>>);

impl Hosts {
    /// The hosts built into this binary.
    pub fn built_in() -> Arc<Self> {
        Self::of(vec![
            Arc::new(claude_code::ClaudeCode),
            Arc::new(codex::Codex),
        ])
    }

    /// These hosts. Panics when two have the same id.
    pub fn of(list: Vec<Arc<dyn AgentHost>>) -> Arc<Self> {
        for (n, host) in list.iter().enumerate() {
            let id = host.id();
            assert!(
                list[..n].iter().all(|other| other.id() != id),
                "two agent hosts have the id {id}"
            );
        }
        Arc::new(Self(list))
    }

    /// The host with this id, if it is one of these.
    pub fn get(&self, id: &HostId) -> Option<&Arc<dyn AgentHost>> {
        self.0.iter().find(|host| host.id() == id.as_str())
    }

    /// Every host's [`AgentHost::session_vars`], but not those of the host
    /// with the id `except`.
    pub fn session_vars(&self, except: Option<&str>) -> Vec<&'static str> {
        let others = self.0.iter().filter(|host| Some(host.id()) != except);
        others
            .flat_map(|host| host.session_vars())
            .copied()
            .collect()
    }

    /// The hosts whose idle sessions the service wakes.
    pub fn woken_by_service(&self) -> Vec<HostId> {
        let woken = (self.0.iter()).filter(|host| host.woken_by() == WakeBy::Service);
        woken
            .map(|host| HostId::parse(host.id()).expect("a binding's id is well formed"))
            .collect()
    }

    /// Each host's own [`AgentHost::label_rule`] for its sessions.
    pub fn label_rule(&self) -> LabelRule {
        let rules: Vec<_> = self.0.iter().map(|h| (h.id(), h.label_rule())).collect();
        Box::new(move |host, folder| {
            let (_, rule) = rules.iter().find(|(id, _)| *id == host.as_str())?;
            rule(host, folder)
        })
    }

    /// Each host's own [`AgentHost::open_label_rule`] for its sessions.
    pub fn open_label_rule(&self) -> OpenLabelRule {
        let rules: Vec<_> = (self.0.iter().map(|h| (h.id(), h.open_label_rule()))).collect();
        Box::new(move |host, host_ref| {
            let (_, rule) = rules.iter().find(|(id, _)| *id == host.as_str())?;
            rule(host, host_ref)
        })
    }
}

/// What the CLI and the installer need from an agent host: the session this
/// process runs in, messages to its sessions, and its integration (the hooks
/// and instructions the host runs), carried inside the binary.
pub trait HostTools: Sync {
    /// The id its sessions are stored with; the same as
    /// [`AgentHost::id`].
    fn id(&self) -> &'static str;
    /// What the host's hooks do in their own way.
    fn hook_profile(&self) -> &'static Profile;
    /// The session id the host gives this process, if any.
    fn session_from_env(&self) -> Option<String>;
    /// The folder where the host keeps the session's records, as an absolute
    /// path.
    fn records_dir(&self) -> Result<PathBuf, CliError>;
    /// Whether a page may ask for its session to be reopened unattended; the
    /// same as [`AgentHost::can_resume`].
    fn can_resume(&self) -> bool;
    /// Why this session must not start a `wait` with no end: the refusal's
    /// code and detail, or `None` when it may.
    fn wait_refusal(&self) -> Option<(&'static str, &'static str)>;
    /// What a publish tells the agent when the session's hooks were never
    /// heard, or were `heard` before and not in this turn. `None` in a host
    /// whose sessions get their answers without them.
    fn hooks_not_heard(&self, heard: bool) -> Option<&'static str>;
    /// The most bytes of a command's output the host is sure to show the
    /// agent whole; `None` when it has no such limit.
    fn take_limit(&self) -> Option<usize>;
    /// The address that a session of the host sends a message to, to reach
    /// the session `host_ref` refers to; `None` when the reference isn't in
    /// the host's form.
    fn message_address(&self, host_ref: &str) -> Option<String>;
    /// The message that asks `session` to start a wait, ready to send as it
    /// is.
    fn reconnect_message(&self, session: &str) -> String;
    /// The version of the host's integration installed in `home`, or `None`
    /// when none is installed there.
    fn integration_version(&self, home: &Path) -> Option<String>;
    /// Whether a start of the installed service should write the integration
    /// in `home`, by the host's own rule.
    fn needs_write(&self, home: &Path) -> bool;
    /// Writes the host's integration into `home`, replacing any earlier copy
    /// in one step. `Err` holds install's warning; the earlier copy is kept.
    fn write_integration(&self, home: &Path) -> Result<(), String>;
    /// Asks the host to pick up the integration just written, with the host's
    /// programs looked for on `path_var`. Returns install's warnings, one per
    /// step that failed; never an error.
    fn refresh_integration(&self, path_var: Option<&OsStr>) -> Vec<String>;
    /// Removes the work folders a cut-short [`Self::write_integration`] left
    /// in `home`, and returns them; the integration itself is kept.
    fn remove_integration_leftovers(&self, home: &Path) -> io::Result<Vec<PathBuf>>;
}

/// The hosts built into this binary, in the order of [`Hosts::built_in`].
pub fn tools() -> &'static [&'static dyn HostTools] {
    &[&claude_code::ClaudeCode, &codex::Codex]
}

/// The host with this id among `tools`.
pub(crate) fn find_tools<'a>(
    tools: &[&'a dyn HostTools],
    id: &HostId,
) -> Option<&'a dyn HostTools> {
    tools.iter().copied().find(|host| host.id() == id.as_str())
}

/// Writes each host's integration into `home`. One that fails stops no
/// other. Returns the hosts written, to be asked to refresh, and a warning
/// for each that failed.
pub fn write_all<'a>(
    tools: &[&'a dyn HostTools],
    home: &Path,
) -> (Vec<&'a dyn HostTools>, Vec<String>) {
    let mut written = Vec::new();
    let mut warnings = Vec::new();
    for host in tools {
        match host.write_integration(home) {
            Ok(()) => written.push(*host),
            Err(warning) => warnings.push(warning),
        }
    }
    (written, warnings)
}

/// Removes what each host's cut-short writes left in `home`. One that fails
/// stops no other. Returns what was removed, and the first failure.
pub fn sweep_all(tools: &[&dyn HostTools], home: &Path) -> (Vec<PathBuf>, io::Result<()>) {
    let mut removed = Vec::new();
    let mut outcome = Ok(());
    for host in tools {
        match host.remove_integration_leftovers(home) {
            Ok(paths) => removed.extend(paths),
            Err(e) => outcome = outcome.and(Err(e)),
        }
    }
    (removed, outcome)
}

/// `--session` help: where the session id comes from without it.
pub fn session_help() -> String {
    format!(
        "The session id; defaults to `{}` or `{}`",
        claude_code::env::SESSION_VAR,
        codex::env::SESSION_VAR
    )
}

/// `--host` help.
pub fn host_help() -> String {
    let known: Vec<_> = tools().iter().map(|host| host.id()).collect();
    format!(
        "The agent host the session runs in: {}. Needed only when agent-office can't tell",
        known.join(" or ")
    )
}

/// `wait --timeout` help: when each host refuses a `wait` without it.
pub fn wait_timeout_help() -> String {
    format!(
        "Give up after this many seconds; without it, wait forever (refused without it {}, and {})",
        codex::env::NO_ENDLESS_WAIT,
        claude_code::env::NO_ENDLESS_WAIT
    )
}

// The hook command's own words, which are still one host's.

/// `agent-office hook`'s one-line help.
pub const HOOK_ABOUT: &str = claude_code::hook::ABOUT;

pub use claude_code::hook::HookArgs;

/// Runs an agent host's integration hook: `agent-office hook <event>` is the
/// default host's, `agent-office hook --host <id> <event>` the one's it
/// names. Anything else is refused with a warning. It always exits 0, so a
/// hook never fails the host's turn.
pub fn run_integration_hook(args: HookArgs) -> ExitCode {
    let args: Vec<&str> = args.event.iter().map(String::as_str).collect();
    let default = default_id();
    let (id, event) = match args[..] {
        ["--host", id, ref event @ ..] => (id, event),
        ["--host"] => ("", &[][..]),
        ref event => (default.as_str(), event),
    };
    let Some(host) = tools().iter().find(|host| host.id() == id) else {
        let known: Vec<_> = tools().iter().map(|host| host.id()).collect();
        return hooks::refuse("host", &known);
    };
    // None or several is no event's name, and is refused as one.
    let event = match event {
        [event] => event,
        _ => "",
    };
    hooks::run(host.hook_profile(), event)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::fake::{DEFAULT, FakeHost, FakeTools};
    use super::*;

    fn id(id: &str) -> HostId {
        HostId::parse(id).unwrap()
    }

    fn two_hosts() -> Arc<Hosts> {
        Hosts::of(vec![
            Arc::new(FakeHost::new(DEFAULT)),
            Arc::new(FakeHost::new("second")),
        ])
    }

    #[test]
    fn hosts_are_found_by_id() {
        let hosts = two_hosts();
        for want in [DEFAULT, "second"] {
            assert_eq!(hosts.get(&id(want)).unwrap().id(), want);
        }
        assert!(hosts.get(&id("gone")).is_none());

        // Every host built in has an id a session can hold, and the one a
        // request without a host means is among them.
        let built_in = Hosts::built_in();
        for host in &built_in.0 {
            assert_eq!(built_in.get(&id(host.id())).unwrap().id(), host.id());
        }
        assert!(built_in.get(&default_id()).is_some());
    }

    #[test]
    fn session_vars_can_leave_one_host_out() {
        let mut second = FakeHost::new("second");
        second.session_vars = &["SECOND_ID", "SECOND_THREAD"];
        let mut first = FakeHost::new(DEFAULT);
        first.session_vars = &["FIRST_ID"];
        let hosts = Hosts::of(vec![Arc::new(first), Arc::new(second)]);
        let all = ["FIRST_ID", "SECOND_ID", "SECOND_THREAD"];
        assert_eq!(hosts.session_vars(None), all);
        assert_eq!(hosts.session_vars(Some(DEFAULT)), all[1..]);
        assert_eq!(hosts.session_vars(Some("second")), all[..1]);
        for host in &Hosts::built_in().0 {
            assert!(!host.session_vars().is_empty(), "{}", host.id());
        }
    }

    #[test]
    #[should_panic(expected = "two agent hosts have the id same")]
    fn two_hosts_with_one_id_are_refused() {
        Hosts::of(vec![
            Arc::new(FakeHost::new("same")),
            Arc::new(FakeHost::new("other")),
            Arc::new(FakeHost::new("same")),
        ]);
    }

    /// Each host's rule judges its own sessions; a session of a host that
    /// isn't built in gets nothing from any of them.
    #[test]
    fn rules_follow_the_host() {
        let hosts = two_hosts();
        for rule in [hosts.label_rule(), hosts.open_label_rule()] {
            assert_eq!(rule(&id(DEFAULT), "x"), Some(format!("{DEFAULT} x")));
            assert_eq!(rule(&id("second"), "x").as_deref(), Some("second x"));
            assert_eq!(rule(&id("gone"), "x"), None);
        }
    }

    /// The service and the CLI must know the same hosts.
    #[test]
    fn both_host_lists_name_the_same_hosts() {
        let hosts: Vec<_> = Hosts::built_in().0.iter().map(|h| h.id()).collect();
        let tools: Vec<_> = tools().iter().map(|t| t.id()).collect();
        assert_eq!(hosts, tools);
        for host in hosts {
            assert_eq!(find_tools(super::tools(), &id(host)).unwrap().id(), host);
        }
        assert!(find_tools(super::tools(), &id("gone")).is_none());
    }

    #[test]
    fn write_all_goes_on_after_a_failure() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut first = FakeTools::new("first", &calls);
        first.fails = true;
        let second = FakeTools::new("second", &calls);
        let (written, warnings) = write_all(&[&first, &second], Path::new("/home"));
        assert_eq!(*calls.lock().unwrap(), ["first write", "second write"]);
        let written: Vec<_> = written.iter().map(|t| t.id()).collect();
        assert_eq!(written, ["second"]);
        assert_eq!(warnings, ["first failed"]);
    }

    #[test]
    fn sweep_all_goes_on_after_a_failure() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut first = FakeTools::new("first", &calls);
        let second = FakeTools::new("second", &calls);
        let home = Path::new("/home");
        let (removed, failed) = sweep_all(&[&first, &second], home);
        assert_eq!(removed, [home.join("first"), home.join("second")]);
        assert!(failed.is_ok());

        first.fails = true;
        calls.lock().unwrap().clear();
        let (removed, failed) = sweep_all(&[&first, &second], home);
        assert_eq!(*calls.lock().unwrap(), ["first sweep", "second sweep"]);
        assert_eq!(removed, [home.join("second")]);
        assert_eq!(failed.unwrap_err().to_string(), "first failed");
    }
}
