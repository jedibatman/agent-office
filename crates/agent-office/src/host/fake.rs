//! A stand-in agent host for unit tests. Whatever it answers names its id,
//! so a test can tell which host was asked.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use ao_core::Claimed;
use ao_core::model::{AnswerId, SessionId};
use ao_core::runs::RunCandidate;
use ao_core::sessions::{LabelRule, OpenLabelRule};

use super::{AgentHost, Liveness, SessionLink, claude_code};

/// The id a request without a host means. A test of an unknown host gives
/// this id to a host it does have, so falling back to it would show.
pub(crate) const DEFAULT: &str = claude_code::ID;

/// A host whose program, liveness verdict and record age the test sets.
pub(crate) struct FakeHost {
    pub id: &'static str,
    pub program: Mutex<Option<PathBuf>>,
    pub liveness: Mutex<Liveness>,
    pub quiet_age_ms: Mutex<Option<i64>>,
    /// Whether it says every command line is its resume of every session.
    pub claims_commands: bool,
    /// Whether its delivery text leaves out the first of several answers.
    pub first_goes_alone: bool,
}

impl FakeHost {
    /// A host with no program and no session record, whose sessions are all
    /// closed.
    pub fn new(id: &'static str) -> Self {
        Self {
            id,
            program: Mutex::new(None),
            liveness: Mutex::new(Liveness::Closed),
            quiet_age_ms: Mutex::new(None),
            claims_commands: false,
            first_goes_alone: false,
        }
    }
}

impl AgentHost for FakeHost {
    fn id(&self) -> &'static str {
        self.id
    }

    fn find_program(&self, _: Option<&str>, _: Option<&Path>) -> Option<PathBuf> {
        self.program.lock().unwrap().clone()
    }

    fn liveness(&self, _: &Path, _: &SessionId) -> Liveness {
        *self.liveness.lock().unwrap()
    }

    fn quiet_age_ms(&self, _: &Path, _: &SessionId, _: SystemTime) -> Option<i64> {
        *self.quiet_age_ms.lock().unwrap()
    }

    /// The program with the host's id as its one argument.
    fn resume_command(
        &self,
        program: &Path,
        _: &RunCandidate,
        _: Option<&Path>,
    ) -> tokio::process::Command {
        let mut cmd = tokio::process::Command::new(program);
        cmd.arg(self.id);
        cmd
    }

    fn is_resume_command(&self, _: &str, _: &SessionId) -> bool {
        self.claims_commands
    }

    fn delivery_text(&self, claimed: &[Claimed], _: bool) -> (String, Vec<AnswerId>) {
        let skip = usize::from(self.first_goes_alone && claimed.len() > 1);
        let ids: Vec<_> = claimed.iter().skip(skip).map(|c| c.id).collect();
        (format!("{} answers: {}", self.id, ids.len()), ids)
    }

    fn label_rule(&self) -> LabelRule {
        let id = self.id;
        Box::new(move |_, folder| Some(format!("{id} {folder}")))
    }

    fn session_link(&self, host_ref: &str) -> Option<SessionLink> {
        Some(SessionLink {
            url: format!("{}:{host_ref}", self.id),
            label: self.id,
        })
    }

    fn open_label_rule(&self) -> OpenLabelRule {
        let id = self.id;
        Box::new(move |_, host_ref| Some(format!("{id} {host_ref}")))
    }
}
