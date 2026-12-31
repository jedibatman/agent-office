//! The Codex binding of the agent host seam.

pub mod env;
pub mod hook;
pub mod liveness;
pub mod plugin;
pub mod wake;

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ao_core::Claimed;
use ao_core::model::{AnswerId, SessionId};
use ao_core::runs::RunCandidate;
use ao_core::sessions::{LabelRule, OpenLabelRule};

use super::delivery::delivery_text;
use super::hooks::Profile;
use super::{AgentHost, HostTools, Liveness, SessionLink, WakeBy, WakeTarget};
use crate::cli::CliError;
use crate::version::VERSION;

/// This host's id: what `sessions.host` holds for its sessions.
pub const ID: &str = "codex";

/// Codex as the agent host. Its sessions can't be reopened unattended yet, so
/// it finds no resume program, knows no record age and starts no run.
#[derive(Debug, Default, Clone, Copy)]
pub struct Codex;

impl AgentHost for Codex {
    fn id(&self) -> &'static str {
        ID
    }

    fn session_vars(&self) -> &'static [&'static str] {
        &env::SESSION_VARS
    }

    fn find_program(&self, _: Option<&str>, _: Option<&Path>) -> Option<PathBuf> {
        None
    }

    fn liveness(&self, records_dir: &Path, session: &SessionId) -> Liveness {
        liveness::session_liveness(records_dir, session)
    }

    fn quiet_age_ms(&self, _: &Path, _: &SessionId, _: SystemTime) -> Option<i64> {
        None
    }

    fn woken_by(&self) -> WakeBy {
        WakeBy::Service
    }

    fn wake_command(
        &self,
        target: &WakeTarget<'_>,
    ) -> Result<tokio::process::Command, &'static str> {
        wake::wake_command(target)
    }

    fn can_resume(&self) -> bool {
        false
    }

    fn resume_command(
        &self,
        _: &Path,
        _: &RunCandidate,
        _: Option<&Path>,
    ) -> Option<tokio::process::Command> {
        None
    }

    fn is_resume_command(&self, _: &str, _: &SessionId) -> bool {
        false
    }

    fn delivery_text(&self, claimed: &[Claimed], more: bool) -> (String, Vec<AnswerId>) {
        delivery_text(claimed, more, None, None, &hook::CONTEXT, hook::TAKE)
    }

    /// None of its own: a session is labelled by its folder's name.
    fn label_rule(&self) -> LabelRule {
        Box::new(|_, _| None)
    }

    fn session_link(&self, _: &str) -> Option<SessionLink> {
        None
    }

    fn open_label_rule(&self) -> OpenLabelRule {
        Box::new(|_, _| None)
    }
}

impl HostTools for Codex {
    fn id(&self) -> &'static str {
        ID
    }

    fn hook_profile(&self) -> &'static Profile {
        &hook::PROFILE
    }

    fn session_from_env(&self) -> Option<String> {
        env::session_from_env()
    }

    fn records_dir(&self) -> Result<PathBuf, CliError> {
        env::records_dir()
    }

    fn can_resume(&self) -> bool {
        AgentHost::can_resume(self)
    }

    /// Always: the service wakes the session, and the end of a background
    /// command doesn't.
    fn wait_refusal(&self) -> Option<(&'static str, &'static str)> {
        Some(("wait_not_needed", env::WAIT_NOT_NEEDED_DETAIL))
    }

    fn hooks_not_heard(&self, heard: bool) -> Option<&'static str> {
        Some(match heard {
            false => env::HOOKS_NEVER_HEARD_DETAIL,
            true => env::HOOKS_QUIET_DETAIL,
        })
    }

    fn take_limit(&self) -> Option<usize> {
        Some(env::TAKE_LIMIT)
    }

    fn message_address(&self, _: &str) -> Option<String> {
        None
    }

    /// Never sent, since no Codex session has an address.
    fn reconnect_message(&self, _: &str) -> String {
        String::new()
    }

    /// The skill plugin's version; the hooks plugin's never changes.
    fn integration_version(&self, home: &Path) -> Option<String> {
        plugin::installed_version(home)
    }

    /// Also when there is none: after an update from a version that wrote
    /// none, the owner has nothing else to run before adding the plugins.
    fn needs_write(&self, home: &Path) -> bool {
        plugin::installed_version(home).as_deref() != Some(VERSION)
    }

    fn write_integration(&self, home: &Path) -> Result<(), String> {
        plugin::install_write(home)
    }

    /// Nothing: Codex keeps its own copies, and the owner brings them up to
    /// date by hand. No program is run.
    fn refresh_integration(&self, _: Option<&OsStr>) -> Vec<String> {
        Vec::new()
    }

    fn remove_integration_leftovers(&self, home: &Path) -> io::Result<Vec<PathBuf>> {
        plugin::remove_temps(home)
    }
}

#[cfg(test)]
mod tests {
    use ao_core::sessions::session_label;

    use super::*;
    use crate::host::Hosts;

    /// What the service asks of a Codex session today: a label from its
    /// folder, no way to open it, and no reopened run.
    #[test]
    fn codex_gives_no_link_and_no_resume() {
        let hosts = Hosts::built_in();
        let id = ao_core::model::HostId::parse(ID).unwrap();
        let session = SessionId("01a2cdd4-fc70-7993-a345-ce9c25805c5d".into());
        let codex = hosts.get(&id).unwrap();
        assert!(!codex.can_resume());
        assert!(!codex.is_resume_command("codex exec resume", &session));
        assert_eq!(codex.session_link("local_1"), None);
        assert_eq!(hosts.open_label_rule()(&id, "local_1"), None);
        let label = session_label("/u/project", &session, &id, Some(&hosts.label_rule()));
        assert_eq!(label, "project");
    }
}
