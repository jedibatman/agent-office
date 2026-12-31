//! What is Claude Code's own in `agent-office hook <event>`: where the
//! session comes from, the limits, the texts about the background `wait` and
//! which tool calls ask the owner a question. [`hooks`] does the work.

use std::path::PathBuf;

use ao_core::model::SessionId;
use clap::Args;
use serde::Deserialize;
use serde_json::Value;

use super::ID;
use super::env::{host_ref, project_dir, records_dir, session_from_env, unattended};
use super::plugin::installed_skill_version;
use crate::cli::{CliError, folder};
use crate::host::hooks::{HookName, Input, Limit, Origin, Profile, QuestionCheck, WaitAdvice};

/// `agent-office hook`'s one-line help.
pub const ABOUT: &str = "Run a Claude Code hook: record it and deliver held answers, or refuse a question kept on pages. Always exits 0";

/// The longest delivery text, in UTF-16 code units: the length that Claude
/// Code's 10,000 cap counts.
pub const LIMIT: Limit = Limit {
    max: 9_000,
    measure: utf16_units,
};
/// The command that takes the answers a delivery left out.
pub const TAKE: &str = "agent-office take";

/// Claude Code's hooks. A helper agent's hooks set the turn like any other,
/// since nothing here depends on it.
pub static PROFILE: Profile = Profile {
    host: ID,
    events: &[
        HookName::SessionStart,
        HookName::UserPromptSubmit,
        HookName::PreToolUse,
        HookName::PostToolUse,
        HookName::Stop,
    ],
    context: LIMIT,
    stop: LIMIT,
    helper_keeps_turn: false,
    waits: Some(WaitAdvice {
        start: NUDGE_TEXT,
        restart: RESTART_WAIT_LINE,
    }),
    questions: Some(QuestionCheck {
        refusal,
        start_line: QUESTIONS_LINE,
    }),
    take: TAKE,
    resolve,
    unattended,
    skill_version: installed_skill_version,
    session_start_text,
};

const RESTART_WAIT_LINE: &str = "After acting on these, start `agent-office wait` in the \
background again (run_in_background) before ending your turn.";

const NUDGE_TEXT: &str = "agent-office: this session owns pages, but no `agent-office wait` \
is running, so an answer that arrives after this turn ends won't wake it. Start \
`agent-office wait` in the background now (a Bash call with run_in_background: true), then \
end your turn. When it exits, run `agent-office take`, act on each answer, and start the \
wait again.";

fn session_start_text(held: u64) -> Option<String> {
    Some(format!(
        "agent-office: {held} answer(s) held for this session. Keep `agent-office wait` \
         running in the background (a Bash call with run_in_background: true) while this \
         session owns pages. When it exits, run `agent-office take`, act on each answer, \
         and start the wait again."
    ))
}

/// The tool that shows the owner a question card.
const CARD_TOOL: &str = "AskUserQuestion";
/// The desktop app's end-of-turn box, which can ask too. The plugin's
/// PreToolUse matcher names both tools.
const TURN_BOX_TOOL: &str = "mcp__ccd_turn__wrap_up";

/// Why a question is refused, and what to do instead.
const REFUSAL: &str = "agent-office: the owner keeps questions on pages (Keep Questions on \
Pages is on). Publish this as an agent-office page, a single yes or no included, and give \
its link. Ask in plain words in chat only if agent-office can't be reached or the owner \
asked to be asked there. A subagent hands the question back to the agent that started it.";
/// What the refusal of an end-of-turn box adds.
const RECAP_ALONE: &str = " Then call wrap_up again with the recap alone.";

/// SessionStart's line while the owner keeps questions on pages.
const QUESTIONS_LINE: &str = "agent-office: the owner keeps questions on pages. Put every \
question to them on an agent-office page, a single yes or no included, not in chat.";

#[derive(Args)]
pub struct HookArgs {
    /// The Claude Code hook this runs for: session-start,
    /// user-prompt-submit, pre-tool-use, post-tool-use or stop. Checked by
    /// the hook itself, so a wrong or missing name still exits 0 (Claude
    /// Code reads exit 2 as "block").
    #[arg(
        value_name = "EVENT",
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    pub event: Vec<String>,
}

/// Session: stdin `session_id`, else `CLAUDE_CODE_SESSION_ID`. Folder:
/// `CLAUDE_PROJECT_DIR`, else stdin `cwd`, else the current directory.
fn resolve(input: &Input) -> Result<Origin, CliError> {
    let session = input
        .session_id
        .clone()
        .filter(|s| !s.is_empty())
        .or_else(session_from_env)
        .ok_or_else(|| CliError::Usage("no session id".into()))?;
    // Not echoed: it may hold a line break.
    let session =
        SessionId::parse(&session).map_err(|_| CliError::Usage("invalid session id".into()))?;
    let folder = match project_dir() {
        Some(dir) => absolute(dir)?,
        None => match input.cwd.clone().filter(|c| !c.as_os_str().is_empty()) {
            Some(cwd) => absolute(cwd)?,
            None => folder()?,
        },
    };
    Ok(Origin {
        session,
        folder,
        records_dir: records_dir()?,
        host_ref: host_ref(),
    })
}

fn absolute(path: PathBuf) -> Result<PathBuf, CliError> {
    if path.is_relative() {
        return Ok(folder()?.join(path));
    }
    Ok(path)
}

/// The tool a PreToolUse hook runs for. Read apart from [`Input`], so an
/// odd tool call never costs another hook its signal.
#[derive(Deserialize)]
struct ToolName {
    #[serde(default)]
    tool_name: Option<String>,
}

/// That tool's input, read only for the end-of-turn box.
#[derive(Deserialize)]
struct ToolInput {
    #[serde(default)]
    tool_input: Value,
}

/// The reason to refuse the tool call in a PreToolUse hook's stdin while
/// questions are kept on pages, or `None` when it asks the owner nothing.
fn refusal(stdin: &[u8]) -> Result<Option<String>, CliError> {
    // The parser's own message may quote the call, so it isn't passed on.
    let unreadable = |_| CliError::Usage("can't read the tool call".into());
    let call: ToolName = serde_json::from_slice(stdin).map_err(unreadable)?;
    Ok(match call.tool_name.as_deref() {
        Some(CARD_TOOL) => Some(REFUSAL.to_owned()),
        Some(TURN_BOX_TOOL) => {
            let input: ToolInput = serde_json::from_slice(stdin).map_err(unreadable)?;
            turn_box_asks(&input.tool_input).then(|| format!("{REFUSAL}{RECAP_ALONE}"))
        }
        _ => None,
    })
}

/// Whether an end-of-turn box asks the owner something: it has an `ask`
/// or `actions` that isn't empty. A recap reports, and `blocked` says only
/// that the agent waits.
fn turn_box_asks(input: &Value) -> bool {
    ["ask", "actions"]
        .iter()
        .filter_map(|field| input.get(field))
        .any(|value| match value {
            Value::String(text) => !text.trim().is_empty(),
            Value::Array(items) => !items.is_empty(),
            Value::Object(fields) => !fields.is_empty(),
            Value::Null | Value::Bool(_) | Value::Number(_) => false,
        })
}

fn utf16_units(text: &str) -> usize {
    text.encode_utf16().count()
}
