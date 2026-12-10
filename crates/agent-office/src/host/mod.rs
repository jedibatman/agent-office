//! The agent host seam: what the service needs from the agent host whose
//! sessions it serves. Core and shared service code reach the host only
//! through this module; the binding for each host lives in a submodule.
//!
//! The service builds one [`AgentHost`] at start, before the store thread,
//! and hands it to the store thread (orphan cleanup) and the runner.

pub mod claude_code;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ao_core::Claimed;
use ao_core::model::{AnswerId, SessionId};
use ao_core::runs::RunCandidate;

/// What the liveness check found for a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    /// No process holds the session.
    Closed,
    /// A process holds it, or the check couldn't tell.
    Open,
    /// Only a session record of an unknown shape says it is open.
    OpenUnknownRecord,
}

/// The service-side work an agent host binding does.
pub trait AgentHost: Send + Sync + 'static {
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
    /// Delivery text for a run's input, and the answers it shows.
    fn delivery_text(&self, claimed: &[Claimed]) -> (String, Vec<AnswerId>);
}

/// The host the service serves.
pub fn default_host() -> Arc<dyn AgentHost> {
    Arc::new(claude_code::ClaudeCode)
}
