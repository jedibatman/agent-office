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
use ao_core::sessions::Signal;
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
}
