//! The Claude Code binding of the agent host seam.

pub mod delivery;
pub mod env;
pub mod hook;
pub mod liveness;
pub mod plugin;
pub mod resume;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ao_core::model::{AnswerId, SessionId};
use ao_core::runs::RunCandidate;
use ao_core::sessions::{LabelRule, Signal};
use ao_core::{Claimed, Error};

use super::{AgentHost, Liveness};

/// The signal for a hook event as the hook route names it, and whether it
/// keeps the turn: a SessionStart from compaction happens mid-turn.
pub fn signal_from_hook(event: &str, source: Option<&str>) -> Result<(Signal, bool), Error> {
    let signal = match event {
        "session_start" => Signal::Start,
        "user_prompt_submit" => Signal::Prompt,
        "post_tool_use" => Signal::Step,
        "stop_delivered" => Signal::StopDelivered,
        "stop_idle" => Signal::StopIdle,
        _ => {
            return Err(Error::InvalidData {
                path: "event".into(),
            });
        }
    };
    Ok((signal, signal == Signal::Start && source == Some("compact")))
}

/// Claude Code as the agent host.
#[derive(Debug, Default, Clone, Copy)]
pub struct ClaudeCode;

impl AgentHost for ClaudeCode {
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
    ) -> tokio::process::Command {
        resume::resume_command(program, run, home)
    }

    fn is_resume_command(&self, command_line: &str, session: &SessionId) -> bool {
        resume::is_resume_command(command_line, session)
    }

    /// The text with no tail line; the overflow line appears only when an
    /// answer is left out.
    fn delivery_text(&self, claimed: &[Claimed]) -> (String, Vec<AnswerId>) {
        delivery::delivery_text(claimed, false, None)
    }

    fn label_rule(&self) -> LabelRule {
        Box::new(worktree_label)
    }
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

    use ao_core::model::SessionId;
    use ao_core::sessions::{Signal, session_label};
    use ao_core::{Error, Store};

    use super::{ClaudeCode, signal_from_hook};
    use crate::host::AgentHost;

    #[test]
    fn signal_from_hook_maps_the_old_names() {
        for (event, signal) in [
            ("session_start", Signal::Start),
            ("user_prompt_submit", Signal::Prompt),
            ("post_tool_use", Signal::Step),
            ("stop_delivered", Signal::StopDelivered),
            ("stop_idle", Signal::StopIdle),
        ] {
            assert_eq!(
                signal_from_hook(event, None).unwrap(),
                (signal, false),
                "{event}"
            );
        }
        // Only a SessionStart from compaction keeps the turn.
        assert_eq!(
            signal_from_hook("session_start", Some("compact")).unwrap(),
            (Signal::Start, true)
        );
        for source in ["resume", "startup", "clear"] {
            assert_eq!(
                signal_from_hook("session_start", Some(source)).unwrap(),
                (Signal::Start, false),
                "{source}"
            );
        }
        assert_eq!(
            signal_from_hook("post_tool_use", Some("compact")).unwrap(),
            (Signal::Step, false)
        );
        for event in ["start", "pre_compact", ""] {
            assert!(
                matches!(
                    signal_from_hook(event, None),
                    Err(Error::InvalidData { path }) if path == "event"
                ),
                "{event:?}"
            );
        }
    }

    #[test]
    fn session_label_from_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("agent-office.sqlite")).unwrap();
        store.set_label_rule(ClaudeCode.label_rule());
        let rule = ClaudeCode.label_rule();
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
                    Path::new(folder),
                    Path::new("/work/config"),
                    Signal::Start,
                    false,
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
            assert_eq!(session_label(folder, &id, Some(&rule)), label, "{folder}");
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
            assert_eq!(session_label(folder, &id, Some(&rule)), label, "{folder}");
        }
    }
}
