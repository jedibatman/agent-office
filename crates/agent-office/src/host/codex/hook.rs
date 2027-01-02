//! What is Codex's own in `agent-office hook --host codex <event>`: where the
//! session comes from, the limits, the text of a session's start and which
//! tools ask the owner a question.
//! [`hooks`](crate::host::hooks) does the work.

use ao_core::model::SessionId;

use super::ID;
use super::env::{absolute, records_dir};
use crate::cli::CliError;
use crate::host::hooks::{HookName, Input, Limit, Origin, Profile, QuestionCheck, tool_name};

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
        HookName::PreToolUse,
        HookName::PostToolUse,
        HookName::Stop,
        HookName::Interrupt,
    ],
    context: CONTEXT,
    stop: STOP,
    helper_keeps_turn: true,
    waits: None,
    questions: Some(QuestionCheck {
        refusal,
        start_line: QUESTIONS_LINE,
    }),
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

/// Codex's tools that ask the owner something: one waits for the answer, the
/// other lets the turn go on. The plugin's matcher starts the hook for any
/// name that begins like them, since it can't change once it is out; a new
/// one is refused only once it is named here.
const QUESTION_TOOLS: [&str; 2] = ["request_user_input", "request_user_input_async"];

/// Why a question is refused, and what to do instead. The agent may not have
/// read the skill yet.
const REFUSAL: &str = "agent-office: the owner keeps questions on pages (Keep Questions on \
Pages is on), so this question wasn't shown. Publish it as an agent-office page instead, a \
single yes or no included, and give the owner its link: the `agent-office` skill says how, so \
read it first if you haven't. Then go on with what doesn't need the answer, or end your turn: \
the answer comes to this session. Ask in plain words in chat only if agent-office can't be \
reached or the owner asked to be asked there. A subagent hands the question back to the agent \
that started it.";

/// SessionStart's line while the owner keeps questions on pages.
const QUESTIONS_LINE: &str = "agent-office: the owner keeps questions on pages. Put every \
question to them on an agent-office page, a single yes or no included, not in chat.";

/// The reason to refuse the tool call in a PreToolUse hook's stdin while
/// questions are kept on pages, or `None` when it asks the owner nothing.
fn refusal(stdin: &[u8]) -> Result<Option<String>, CliError> {
    let asks = tool_name(stdin)?.is_some_and(|tool| QUESTION_TOOLS.contains(&tool.as_str()));
    Ok(asks.then(|| REFUSAL.to_owned()))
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
