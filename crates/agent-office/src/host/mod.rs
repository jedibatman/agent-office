//! The agent host seam: what the service needs from the agent host whose
//! sessions it serves. Core and shared service code reach the host only
//! through this module; the binding for each host lives in a submodule.
//!
//! The service builds one [`AgentHost`] at start, before the store thread,
//! and hands it to the store thread (orphan cleanup) and the runner.

pub mod claude_code;
#[cfg(test)]
pub(crate) mod fake;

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
    /// Program, args, `PATH` and host environment for a headless resume of
    /// `run`; the caller sets the folder, the process group and the stdio.
    fn resume_command(
        &self,
        program: &Path,
        run: &RunCandidate,
        home: Option<&Path>,
    ) -> tokio::process::Command;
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
        Self::of(vec![Arc::new(claude_code::ClaudeCode)])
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

/// The host the service serves.
pub fn default_host() -> Arc<dyn AgentHost> {
    Arc::new(claude_code::ClaudeCode)
}

// What the CLI needs from the host. The CLI process only ever runs one
// binding, so these are plain functions rather than a trait.

/// `--session` help: where the session id comes from without it.
pub const SESSION_HELP: &str = claude_code::env::SESSION_HELP;
/// `wait --timeout` help.
pub const WAIT_TIMEOUT_HELP: &str = claude_code::env::WAIT_TIMEOUT_HELP;
/// The `detail` of `wait`'s refusal in a session nobody attends.
pub const UNATTENDED_DETAIL: &str = claude_code::env::UNATTENDED_DETAIL;

/// `agent-office hook`'s one-line help.
pub const HOOK_ABOUT: &str = claude_code::hook::ABOUT;

pub use claude_code::hook::HookArgs;

/// Runs the agent host's integration hook (`agent-office hook`). It always
/// exits 0, so a hook never fails the host's turn.
pub fn run_integration_hook(args: HookArgs) -> ExitCode {
    claude_code::hook::run(args)
}

/// The session id the host gives this process, if any.
pub fn session_from_env() -> Option<String> {
    claude_code::env::session_from_env()
}

/// The folder where the host keeps the session's records, as an absolute
/// path.
pub fn records_dir() -> Result<PathBuf, CliError> {
    claude_code::env::records_dir()
}

/// Whether the host runs this session with nobody attending it, where a
/// background `wait` would keep the session running for good.
pub fn unattended() -> bool {
    claude_code::env::unattended()
}

/// The address that a session of the host sends a message to, to reach the
/// session `host_ref` refers to; `None` when the reference isn't in the
/// host's form.
pub fn message_address(host_ref: &str) -> Option<String> {
    claude_code::reconnect::message_address(host_ref)
}

/// The message that asks `session` to start a wait, ready to send as it is.
pub fn reconnect_message(session: &str) -> String {
    claude_code::reconnect::reconnect_message(session)
}

// What install and uninstall need from the host: its integration (the
// hooks and instructions the host runs), carried inside the binary.

/// Writes the host's integration into `home`, replacing any earlier copy in
/// one step. `Err` holds install's warning; the earlier copy is kept.
pub fn write_integration(home: &Path) -> Result<(), String> {
    claude_code::plugin::install_write(home)
}

/// Asks the host to pick up the integration just written, with the host's
/// programs looked for on `path_var`. Returns install's warnings, one per
/// step that failed; never an error.
pub fn refresh_integration(path_var: Option<&OsStr>) -> Vec<String> {
    claude_code::plugin::install_refresh(path_var)
}

/// The version of the host's integration installed in `home`, or `None`
/// when none is installed there.
pub fn integration_version(home: &Path) -> Option<String> {
    claude_code::plugin::installed_version(home)
}

/// Removes the work folders a cut-short [`write_integration`] left in
/// `home`, and returns them; the integration itself is kept.
pub fn remove_integration_leftovers(home: &Path) -> io::Result<Vec<PathBuf>> {
    claude_code::plugin::remove_temps(home)
}

#[cfg(test)]
mod tests {
    use super::fake::FakeHost;
    use super::*;

    fn id(id: &str) -> HostId {
        HostId::parse(id).unwrap()
    }

    fn two_hosts() -> Arc<Hosts> {
        Hosts::of(vec![
            Arc::new(FakeHost::new("first")),
            Arc::new(FakeHost::new("second")),
        ])
    }

    #[test]
    fn hosts_are_found_by_id() {
        let hosts = two_hosts();
        for want in ["first", "second"] {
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
            assert_eq!(rule(&id("first"), "x").as_deref(), Some("first x"));
            assert_eq!(rule(&id("second"), "x").as_deref(), Some("second x"));
            assert_eq!(rule(&id("gone"), "x"), None);
        }
    }
}
