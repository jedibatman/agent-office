//! What is Codex's own in `agent-office hook --host codex <event>`: where the
//! session comes from, the limits and the text of a session's start.
//! [`hooks`](crate::host::hooks) does the work.

use ao_core::model::SessionId;

use super::ID;
use super::env::{absolute, records_dir};
use crate::cli::CliError;
use crate::host::hooks::{HookName, Input, Limit, Origin, Profile};

/// The longest delivery text as additional context, in bytes: 2.4 for each
/// of the 5,000 tokens the hooks plugin asks for, so dense text fits too.
/// Codex cuts a longer one, and its answers would already count as taken.
pub const CONTEXT: Limit = Limit {
    max: 12_000,
    measure: str::len,
};
/// The same for Stop's reason, where Codex's own 2,500 tokens stand.
const STOP: Limit = Limit {
    max: 6_000,
    measure: str::len,
};
/// The command that takes the answers a delivery left out.
pub const TAKE: &str = "agent-office take --host codex";

/// Codex's hooks. The service wakes a Codex session, so no text asks for a
/// `wait`, attended or not. A helper agent's hooks may run after its parent's
/// turn has ended, and leave the turn alone: one that reads busy is never
/// woken (add-codex-answers-and-waking D6). Codex loads its own copy of the
/// skill, so no version is named (D15).
pub static PROFILE: Profile = Profile {
    host: ID,
    events: &[
        HookName::SessionStart,
        HookName::UserPromptSubmit,
        HookName::PostToolUse,
        HookName::Stop,
        HookName::Interrupt,
    ],
    context: CONTEXT,
    stop: STOP,
    helper_keeps_turn: true,
    waits: None,
    questions: None,
    take: TAKE,
    resolve,
    unattended: || false,
    skill_version: |_| None,
    session_start_text,
};

fn session_start_text(held: u64) -> Option<String> {
    (held > 0).then(|| {
        format!(
            "agent-office: {held} answer(s) held for this session. They come with the next message."
        )
    })
}

/// Session: stdin `session_id` alone, since Codex's variables in a hook can
/// only name another session (add-codex-answers-and-waking D4). Folder:
/// stdin `cwd`.
fn resolve(input: &Input) -> Result<Origin, CliError> {
    let session = input.session_id.as_deref().filter(|s| !s.is_empty());
    let session =
        SessionId::parse(session.ok_or_else(|| CliError::Usage("no session id on stdin".into()))?)
            // Not echoed: it may hold a line break.
            .map_err(|_| CliError::Usage("invalid session id".into()))?;
    let folder = input.cwd.clone().filter(|c| !c.as_os_str().is_empty());
    let folder = folder.ok_or_else(|| CliError::Usage("no folder on stdin".into()))?;
    Ok(Origin {
        session,
        folder: absolute(folder)?,
        records_dir: records_dir()?,
        host_ref: None,
    })
}
