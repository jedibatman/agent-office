//! The Claude Code binding of the agent host seam.

pub mod delivery;
pub mod env;
pub mod hook;
pub mod liveness;
pub mod plugin;
pub mod resume;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ao_core::Claimed;
use ao_core::model::{AnswerId, SessionId};
use ao_core::runs::RunCandidate;

use super::{AgentHost, Liveness};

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
