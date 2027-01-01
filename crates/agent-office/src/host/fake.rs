//! Stand-in agent hosts for unit tests. Whatever one answers names its id,
//! so a test can tell which host was asked.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use ao_core::Claimed;
use ao_core::model::{AnswerId, SessionId};
use ao_core::runs::RunCandidate;
use ao_core::sessions::{LabelRule, OpenLabelRule};

use super::hooks::Profile;
use super::{
    AgentHost, HostTools, Liveness, ReachFacts, SessionLink, WakeBy, WakeTarget, claude_code,
    program,
};
use crate::cli::CliError;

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
    /// Whether its sessions can be reopened unattended.
    pub can_resume: bool,
    /// Whether its delivery text leaves out the first of several answers.
    pub first_goes_alone: bool,
    /// The variables its sessions carry an id in.
    pub session_vars: &'static [&'static str],
    pub woken_by: WakeBy,
    /// Runs whenever its liveness is asked for, before it answers.
    pub on_liveness: Option<Box<dyn Fn() + Send + Sync>>,
    pub unreachable_since: fn(&ReachFacts<'_>) -> Option<i64>,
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
            can_resume: true,
            first_goes_alone: false,
            session_vars: &[],
            woken_by: WakeBy::Agent,
            on_liveness: None,
            unreachable_since: |facts| facts.no_wait_since_ms,
        }
    }
}

impl AgentHost for FakeHost {
    fn id(&self) -> &'static str {
        self.id
    }

    fn session_vars(&self) -> &'static [&'static str] {
        self.session_vars
    }

    fn find_program(&self, _: Option<&str>, _: Option<&Path>) -> Option<PathBuf> {
        self.program.lock().unwrap().clone()
    }

    fn liveness(&self, _: &Path, _: &SessionId) -> Liveness {
        if let Some(run) = &self.on_liveness {
            run();
        }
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
    ) -> Option<tokio::process::Command> {
        let mut cmd = tokio::process::Command::new(program);
        cmd.arg(self.id);
        Some(cmd)
    }

    fn woken_by(&self) -> WakeBy {
        self.woken_by
    }

    /// Its own program, or `wake-program` in the target's folders if it has
    /// any, with the session as its one argument.
    fn wake_command(
        &self,
        target: &WakeTarget<'_>,
    ) -> Result<tokio::process::Command, &'static str> {
        let program = match target.folders {
            Some(folders) => program::find_in("wake-program", folders),
            None => self.program.lock().unwrap().clone(),
        };
        let mut cmd = tokio::process::Command::new(program.ok_or("no_program")?);
        cmd.arg(target.session.as_str());
        Ok(cmd)
    }

    fn unreachable_since(&self, facts: &ReachFacts<'_>) -> Option<i64> {
        (self.unreachable_since)(facts)
    }

    fn can_resume(&self) -> bool {
        self.can_resume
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

/// The CLI's and the installer's side of a stand-in host. It writes nothing:
/// it adds what it was asked to do to `calls`, which several can share.
pub(crate) struct FakeTools {
    pub id: &'static str,
    pub calls: Arc<Mutex<Vec<String>>>,
    /// What [`HostTools::needs_write`] answers.
    pub due: bool,
    /// Whether its writes and its sweeps fail.
    pub fails: bool,
    /// Whether it gives an address for a host reference.
    pub has_addresses: bool,
}

impl FakeTools {
    /// A host whose integration is due, whose work all goes well, and which
    /// gives addresses.
    pub fn new(id: &'static str, calls: &Arc<Mutex<Vec<String>>>) -> Self {
        Self {
            id,
            calls: Arc::clone(calls),
            due: true,
            fails: false,
            has_addresses: true,
        }
    }

    /// Notes the call; an error naming this host when it is one that fails.
    fn call(&self, what: &str) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("{} {what}", self.id));
        if self.fails {
            return Err(format!("{} failed", self.id));
        }
        Ok(())
    }
}

impl HostTools for FakeTools {
    fn id(&self) -> &'static str {
        self.id
    }

    fn hook_profile(&self) -> &'static Profile {
        unreachable!("no test runs a stand-in's hook")
    }

    fn session_from_env(&self) -> Option<String> {
        None
    }

    fn records_dir(&self) -> Result<PathBuf, CliError> {
        Ok(PathBuf::from("/").join(self.id))
    }

    fn can_resume(&self) -> bool {
        true
    }

    fn wait_refusal(&self) -> Option<(&'static str, &'static str)> {
        None
    }

    fn hooks_not_heard(&self, _: bool) -> Option<&'static str> {
        None
    }

    fn take_limit(&self) -> Option<usize> {
        None
    }

    fn message_address(&self, host_ref: &str) -> Option<String> {
        self.has_addresses
            .then(|| format!("{}:{host_ref}", self.id))
    }

    fn reconnect_message(&self, session: &str) -> String {
        format!("{} {session}", self.id)
    }

    fn integration_version(&self, _: &Path) -> Option<String> {
        Some("old".to_owned())
    }

    fn needs_write(&self, _: &Path) -> bool {
        self.due
    }

    fn write_integration(&self, _: &Path) -> Result<(), String> {
        self.call("write")
    }

    fn refresh_integration(&self, _: Option<&OsStr>) -> Vec<String> {
        self.call("refresh").err().into_iter().collect()
    }

    fn remove_integration_leftovers(&self, home: &Path) -> io::Result<Vec<PathBuf>> {
        self.call("sweep").map_err(io::Error::other)?;
        Ok(vec![home.join(self.id)])
    }
}
