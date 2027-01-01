//! The Claude Code binding of the agent host seam.

pub mod env;
pub mod hook;
pub mod liveness;
pub mod plugin;
pub mod reconnect;
pub mod resume;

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
use super::{AgentHost, HostTools, Liveness, ReachFacts, SessionLink, WakeBy, WakeTarget};
use crate::cli::CliError;
use crate::version::VERSION;

/// This host's id: what `sessions.host` holds for its sessions, and that
/// column's default.
pub const ID: &str = "claude-code";

/// Claude Code as the agent host.
#[derive(Debug, Default, Clone, Copy)]
pub struct ClaudeCode;

impl AgentHost for ClaudeCode {
    fn id(&self) -> &'static str {
        ID
    }

    fn session_vars(&self) -> &'static [&'static str] {
        &[env::SESSION_VAR]
    }

    fn find_program(&self, path_env: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
        resume::find_claude(path_env, home)
    }

    fn liveness(&self, records_dir: &Path, session: &SessionId) -> Liveness {
        liveness::session_liveness(records_dir, session)
    }

    fn quiet_age_ms(
        &self,
        records_dir: &Path,
        session: &SessionId,
        now: SystemTime,
    ) -> Option<i64> {
        liveness::transcript_age_ms(records_dir, session, now)
    }

    fn resume_command(
        &self,
        program: &Path,
        run: &RunCandidate,
        home: Option<&Path>,
    ) -> Option<tokio::process::Command> {
        Some(resume::resume_command(program, run, home))
    }

    fn woken_by(&self) -> WakeBy {
        WakeBy::Agent
    }

    /// None: a session's own `wait` wakes it.
    fn wake_command(&self, _: &WakeTarget<'_>) -> Result<tokio::process::Command, &'static str> {
        Err("no_wake_command")
    }

    /// While no `wait` is connected.
    fn unreachable_since(&self, facts: &ReachFacts<'_>) -> Option<i64> {
        facts.no_wait_since_ms
    }

    fn can_resume(&self) -> bool {
        true
    }

    fn is_resume_command(&self, command_line: &str, session: &SessionId) -> bool {
        resume::is_resume_command(command_line, session)
    }

    /// The text with no tail line, since a run needs no wait, and no skill
    /// line, since the run's SessionStart hook gives it.
    fn delivery_text(&self, claimed: &[Claimed], more: bool) -> (String, Vec<AnswerId>) {
        delivery_text(claimed, more, None, None, &hook::LIMIT, hook::TAKE)
    }

    fn label_rule(&self) -> LabelRule {
        Box::new(|_, folder| worktree_label(folder))
    }

    fn session_link(&self, host_ref: &str) -> Option<SessionLink> {
        desktop_link(host_ref)
    }

    fn open_label_rule(&self) -> OpenLabelRule {
        Box::new(|_, host_ref| desktop_link(host_ref).map(|link| link.label.to_owned()))
    }
}

impl HostTools for ClaudeCode {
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

    /// Only a session nobody attends: any other is woken by its own `wait`.
    fn wait_refusal(&self) -> Option<(&'static str, &'static str)> {
        env::unattended().then_some(("unattended", env::UNATTENDED_DETAIL))
    }

    /// Nothing: the agent's own `wait` tells it of an answer.
    fn hooks_not_heard(&self, _: bool) -> Option<&'static str> {
        None
    }

    fn take_limit(&self) -> Option<usize> {
        None
    }

    fn message_address(&self, host_ref: &str) -> Option<String> {
        reconnect::message_address(host_ref)
    }

    fn reconnect_message(&self, session: &str) -> String {
        reconnect::reconnect_message(session)
    }

    fn integration_version(&self, home: &Path) -> Option<String> {
        plugin::installed_version(home)
    }

    /// When the installed version isn't this build's, and never when none is
    /// installed: the owner installs the plugin once by hand.
    fn needs_write(&self, home: &Path) -> bool {
        plugin::installed_version(home).is_some_and(|installed| installed != VERSION)
    }

    fn write_integration(&self, home: &Path) -> Result<(), String> {
        plugin::install_write(home)
    }

    fn refresh_integration(&self, path_var: Option<&OsStr>) -> Vec<String> {
        plugin::install_refresh(path_var)
    }

    fn remove_integration_leftovers(&self, home: &Path) -> io::Result<Vec<PathBuf>> {
        plugin::remove_temps(home)
    }
}

/// The desktop app's link to one of its sessions. The form isn't in the
/// public documentation, so an app update could change it; this is the one
/// place that knows it.
fn desktop_link(host_ref: &str) -> Option<SessionLink> {
    env::is_desktop_id(host_ref).then(|| SessionLink {
        url: format!("claude://claude.ai/epitaxy/{host_ref}"),
        label: "Open in Claude",
    })
}

/// A folder inside a worktree Claude Code made, `<repo>/.claude/worktrees/<name>`
/// or below it, is labelled `<repo>`; any other gets no label from here.
fn worktree_label(folder: &str) -> Option<String> {
    let parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    parts
        .windows(4)
        .find(|w| w[1] == ".claude" && w[2] == "worktrees")
        .map(|w| w[0].to_owned())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ao_core::Store;
    use ao_core::model::SessionId;
    use ao_core::sessions::{Signal, session_label};

    use super::ClaudeCode;
    use crate::host::{AgentHost, default_id};

    #[test]
    fn session_link_only_for_desktop_ids() {
        let (rule, host) = (ClaudeCode.open_label_rule(), default_id());
        let longest = format!("local_{}", "a".repeat(64));
        for good in ["local_0f1e2d3c", "local_0F-1e", &longest] {
            let link = ClaudeCode.session_link(good).unwrap();
            assert_eq!(link.url, format!("claude://claude.ai/epitaxy/{good}"));
            assert_eq!(link.label, "Open in Claude");
            assert_eq!(rule(&host, good).as_deref(), Some("Open in Claude"));
        }
        let too_long = format!("local_{}", "a".repeat(65));
        for bad in [
            "",
            "local_",
            "other_1",
            "local_a_b",
            "xlocal_1",
            "local_a/b",
            "local_a\n",
            "local_\u{e9}",
            &too_long,
        ] {
            assert_eq!(ClaudeCode.session_link(bad), None, "{bad:?}");
            assert_eq!(rule(&host, bad), None, "{bad:?}");
        }
    }

    #[test]
    fn session_label_from_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("agent-office.sqlite")).unwrap();
        store.set_label_rule(ClaudeCode.label_rule());
        let (rule, host) = (ClaudeCode.label_rule(), default_id());
        let cases = [
            ("session-plain", "/u/repos/agent-office", "agent-office"),
            (
                "session-worktree",
                "/u/repos/agent-office/.claude/worktrees/objective-kare-432a8f",
                "agent-office",
            ),
            (
                "session-sibling",
                "/u/repos/agent-office-add-unattended-reopen",
                "agent-office-add-unattended-reopen",
            ),
            ("rootless-session", "/", "rootless"),
        ];
        for (session, folder, _) in cases {
            store
                .record_signal(
                    &SessionId(session.into()),
                    &default_id(),
                    Path::new(folder),
                    Path::new("/work/config"),
                    Signal::Start,
                    false,
                    None,
                    None,
                    None,
                    1,
                )
                .unwrap();
        }
        let ids: Vec<SessionId> = cases.iter().map(|c| SessionId(c.0.into())).collect();
        let statuses = store.owner_statuses(&ids, 1).unwrap();
        assert_eq!(statuses.len(), cases.len());
        for (session, folder, label) in cases {
            let id = SessionId(session.into());
            assert_eq!(statuses[&id].label, label, "{folder}");
            assert_eq!(
                session_label(folder, &id, &host, Some(&rule)),
                label,
                "{folder}"
            );
        }

        // A subfolder of a worktree still maps to the repo; `.claude/worktrees`
        // with no name after it, or at the root, does not.
        let id = SessionId("abcdefgh-1".into());
        for (folder, label) in [
            ("/u/repo/.claude/worktrees/wt/crates/core", "repo"),
            ("/u/repo/.claude/worktrees", "worktrees"),
            ("/.claude/worktrees/wt", "wt"),
            ("//u//repo//", "repo"),
        ] {
            assert_eq!(
                session_label(folder, &id, &host, Some(&rule)),
                label,
                "{folder}"
            );
        }
    }
}
