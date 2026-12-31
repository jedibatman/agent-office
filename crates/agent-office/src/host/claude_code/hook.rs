//! `agent-office hook <event>`: what each Claude Code hook runs.
//!
//! It reads the hook's JSON from stdin, sends the session's lifecycle signal,
//! and on UserPromptSubmit, PostToolUse and Stop delivers held answers as
//! context the model reads. It always exits 0: on any error it writes
//! nothing to stdout and one line to stderr, so a hook never fails a turn.
//! The one error that doesn't silence a hook is SessionStart failing to
//! read whether questions go on pages: its other lines are still written.
//!
//! PreToolUse works differently: it sends no signal and delivers nothing.
//! While the owner keeps questions on pages, it refuses a tool call that
//! asks them one elsewhere. If it can't tell, the tool runs.
//!
//! Time: each request has 3 s; everything before the write has 6 s from
//! the start; after the write, the ack (and Stop's record) has 3 s. If
//! SessionStart's settings read uses up the 6 s, its lines are written then. The
//! write itself goes at the pace of whoever reads stdout (Claude Code reads
//! it at once), so apart from the write a hook takes at most 9 s, under the
//! plugin's 10 s hook timeout.

use std::future::Future;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use ao_core::Claimed;
use ao_core::model::SessionId;
use ao_core::sessions::{MAX_PATH_ENV_BYTES, Signal};
use clap::{Args, ValueEnum};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

use super::delivery::{MAX_ANSWERS, delivery_text, skill_line};
use super::env::{host_ref, project_dir, records_dir, session_from_env, unattended};
use super::plugin::installed_skill_version;
use crate::cli::client::{Client, segment};
use crate::cli::take::{Rendered, claim_write_ack};
use crate::cli::{CliError, folder, warn};
use crate::paths;

/// `agent-office hook`'s one-line help.
pub const ABOUT: &str = "Run a Claude Code hook: record it and deliver held answers, or refuse a question kept on pages. Always exits 0";

/// The limit on each request a hook makes.
pub const REQUEST_LIMIT: Duration = Duration::from_secs(3);
/// A hook that hasn't started writing by then gives up.
pub const PRE_WRITE_LIMIT: Duration = Duration::from_secs(6);
/// After the write: the time for the one ack attempt.
pub const ACK_LIMIT: Duration = Duration::from_secs(3);
/// The limit on SessionStart's read of Keep Questions on Pages.
const START_SETTING_LIMIT: Duration = Duration::from_secs(1);
/// How long Stop waits before reading the session's status again, so a
/// `wait` started just before the stop isn't started twice.
const NUDGE_RECHECK: Duration = Duration::from_millis(500);

/// Stop's last line before any overflow line: the background wait exited
/// when the answers were held, and the next stop won't remind the agent.
const RESTART_WAIT_LINE: &str = "After acting on these, start `agent-office wait` in the \
background again (run_in_background) before ending your turn.";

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
    event: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum HookName {
    SessionStart,
    UserPromptSubmit,
    PreToolUse,
    PostToolUse,
    Stop,
}

impl HookName {
    /// The name Claude Code gives the hook, as its output must repeat it.
    fn claude_name(self) -> &'static str {
        match self {
            HookName::SessionStart => "SessionStart",
            HookName::UserPromptSubmit => "UserPromptSubmit",
            HookName::PreToolUse => "PreToolUse",
            HookName::PostToolUse => "PostToolUse",
            HookName::Stop => "Stop",
        }
    }

    /// The signal sent when nothing is delivered. PreToolUse sends none:
    /// PostToolUse marks the same step.
    fn quiet_signal(self) -> Option<Signal> {
        match self {
            HookName::SessionStart => Some(Signal::Start),
            HookName::UserPromptSubmit => Some(Signal::Prompt),
            HookName::PreToolUse => None,
            HookName::PostToolUse => Some(Signal::Step),
            HookName::Stop => Some(Signal::StopIdle),
        }
    }

    /// Whether the signal leaves the turn as it was: a SessionStart from
    /// compaction happens mid-turn.
    fn keeps_turn(self, source: Option<&str>) -> bool {
        self == HookName::SessionStart && source == Some("compact")
    }

    /// The hook's whole stdout for `text`: a block with `text` as the
    /// reason for Stop, a refusal of the tool with that reason for
    /// PreToolUse, else `text` as additional context.
    fn output(self, text: &str) -> Value {
        match self {
            HookName::Stop => json!({"decision": "block", "reason": text}),
            HookName::PreToolUse => json!({"hookSpecificOutput": {
                "hookEventName": self.claude_name(),
                "permissionDecision": "deny",
                "permissionDecisionReason": text,
            }}),
            _ => json!({"hookSpecificOutput": {
                "hookEventName": self.claude_name(),
                "additionalContext": text,
            }}),
        }
    }
}

/// The fields of the hook's stdin this command uses; the rest are ignored.
#[derive(Deserialize)]
struct Input {
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    cwd: Option<PathBuf>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    stop_hook_active: bool,
    #[serde(default)]
    agent_id: Option<String>,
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

/// Runs the hook and exits 0 whatever happens.
pub fn run(args: HookArgs) -> ExitCode {
    let name = match args.event.as_slice() {
        [event] => HookName::from_str(event, false).ok(),
        _ => None,
    };
    let Some(name) = name else {
        // The name is not echoed: it may hold a line break.
        warn(
            "error: the hook event must be one of session-start, user-prompt-submit, \
             pre-tool-use, post-tool-use and stop",
        );
        return ExitCode::SUCCESS;
    };
    match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => {
            if let Err(e) = runtime.block_on(hook(name)) {
                warn(&e.report());
            }
            // Nothing left running needs waiting for: a write that gave up
            // never started.
            runtime.shutdown_background();
        }
        Err(e) => warn(&CliError::Output(e.to_string()).report()),
    }
    ExitCode::SUCCESS
}

async fn hook(name: HookName) -> Result<(), CliError> {
    let deadline = Instant::now() + PRE_WRITE_LIMIT;
    let (stdin, input, ctx) = within(deadline, async {
        let stdin = read_stdin().await?;
        let input: Input = serde_json::from_slice(&stdin)
            .map_err(|e| CliError::Usage(format!("stdin is not a hook's JSON: {e}")))?;
        let ctx = Context::resolve(&input)?;
        Ok((stdin, input, ctx))
    })
    .await?;
    let subagent = input.agent_id.as_deref().is_some_and(|a| !a.is_empty());
    let keep_turn = name.keeps_turn(input.source.as_deref());
    let unattended = unattended();

    match name {
        // First, so a subagent's question is refused too.
        HookName::PreToolUse => keep_on_pages(&ctx, &stdin, unattended, deadline).await,
        // Answers go to the main agent: send the signal, deliver nothing.
        _ if subagent => within(deadline, ctx.record_quiet(name, keep_turn)).await,
        HookName::SessionStart => session_start(&ctx, keep_turn, unattended, deadline).await,
        HookName::UserPromptSubmit | HookName::PostToolUse => {
            within(deadline, ctx.record_quiet(name, false)).await?;
            deliver(&ctx, name, None, deadline, std::future::ready(())).await?;
            Ok(())
        }
        HookName::Stop if input.stop_hook_active => {
            // The turn already continued once for a Stop hook: end it.
            within(deadline, ctx.record(Signal::StopIdle, false)).await
        }
        HookName::Stop => stop(&ctx, unattended, deadline).await,
    }
}

/// SessionStart: record it, then say what the session needs to know: to
/// keep a `wait` and which skill is installed, if it owns pages or has
/// answers held, and that questions go on pages, if the owner keeps them
/// there.
async fn session_start(
    ctx: &Context,
    keep_turn: bool,
    unattended: bool,
    deadline: Instant,
) -> Result<(), CliError> {
    let (mut lines, quiet) = within(deadline, async {
        ctx.record(Signal::Start, keep_turn).await?;
        let status = ctx.status().await?;
        let held = status["held"].as_u64().unwrap_or(0);
        let owns_pages = status["owns_pages"].as_bool() == Some(true);
        // A run agent-office reopened, or any session nobody attends, gets
        // no advice to keep a wait or to ask on a page.
        let quiet = unattended || run_open(&status);
        let mut lines = Vec::new();
        if owns_pages || held > 0 {
            lines.extend((!quiet).then(|| session_start_text(held)));
            lines.extend(ctx.skill_line());
        }
        Ok((lines, quiet))
    })
    .await?;
    // Read last, and its error kept until the lines are written, so a slow
    // or older service never costs the session the lines above.
    let setting = if quiet {
        Ok(false)
    } else {
        ctx.ask_on_pages(START_SETTING_LIMIT, deadline).await
    };
    if matches!(setting, Ok(true)) {
        lines.push(QUESTIONS_LINE.to_owned());
    }
    if !lines.is_empty() {
        write_output(&HookName::SessionStart.output(&lines.join("\n")))?;
    }
    setting.map(|_| ())
}

/// PreToolUse: refuse a question asked outside agent-office while the
/// owner keeps questions on pages. It only ever refuses: for any other
/// call, and whenever the setting can't be read, it prints nothing and the
/// tool runs. In a session nobody attends no one would answer a page, so
/// it stays out of the way there.
async fn keep_on_pages(
    ctx: &Context,
    stdin: &[u8],
    unattended: bool,
    deadline: Instant,
) -> Result<(), CliError> {
    if unattended {
        return Ok(());
    }
    let Some(reason) = refusal(stdin)? else {
        return Ok(());
    };
    if ctx.ask_on_pages(REQUEST_LIMIT, deadline).await? {
        write_output(&HookName::PreToolUse.output(&reason))?;
    }
    Ok(())
}

/// Stop: deliver held answers, else nudge a background `wait` if the
/// session owns pages and has none, else end the turn. Only the final
/// signal is sent. Inside an unattended run, or in a session nobody
/// attends (`unattended`), it never nudges, and a delivery leaves out the
/// line about starting the wait again.
async fn stop(ctx: &Context, unattended: bool, deadline: Instant) -> Result<(), CliError> {
    let result = stop_or_fail(ctx, unattended, deadline).await;
    if result.is_err() {
        // Nothing was written, so the turn ends here. Record that, best
        // effort, within the 3 s after the pre-write limit (9 s in all), so
        // the turn doesn't read busy until the 30-minute rule.
        let record = ctx.record(Signal::StopIdle, false);
        let _ = tokio::time::timeout_at(deadline + ACK_LIMIT, record).await;
    }
    result
}

async fn stop_or_fail(ctx: &Context, unattended: bool, deadline: Instant) -> Result<(), CliError> {
    // Read before claiming, so the delivery knows whether a run is open.
    // If the read fails, deliver anyway, as if a run were open: no wait
    // line and no nudge, which is safe either way.
    let (status, status_error) = match within(deadline, ctx.status_or_unseen()).await {
        Ok(status) => (Some(status), None),
        Err(e) => (None, Some(e)),
    };
    let no_wait = unattended || status.as_ref().is_none_or(run_open);
    let delivered = async {
        if let Err(e) = ctx.record(Signal::StopDelivered, false).await {
            warn(&e.report());
        }
    };
    let tail = (!no_wait).then_some(RESTART_WAIT_LINE);
    let delivery = deliver(ctx, HookName::Stop, tail, deadline, delivered).await;
    // Reported only when the hook goes on, so a failing hook still writes
    // one line to stderr.
    if let (Some(e), Ok(_)) = (&status_error, &delivery) {
        warn(&e.report());
    }
    if delivery? {
        return Ok(());
    }
    let nudge = within(deadline, async {
        // The read before the claim is the first check.
        if unattended || !status.as_ref().is_some_and(needs_wait) {
            return Ok(false);
        }
        // No test pins this re-read: a `wait` that connects within these
        // 500 ms can't be timed deterministically from outside. The quiet
        // case with a wait already connected is tested.
        tokio::time::sleep(NUDGE_RECHECK).await;
        Ok(needs_wait(&ctx.status_or_unseen().await?))
    })
    .await?;
    if !nudge {
        return within(deadline, ctx.record(Signal::StopIdle, false)).await;
    }
    write_output(&HookName::Stop.output(NUDGE_TEXT))?;
    match tokio::time::timeout(ACK_LIMIT, ctx.record(Signal::StopDelivered, false)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => warn(&e.report()),
        Err(_) => warn(&gave_up("recording the stop").report()),
    }
    Ok(())
}

const NUDGE_TEXT: &str = "agent-office: this session owns pages, but no `agent-office wait` \
is running, so an answer that arrives after this turn ends won't wake it. Start \
`agent-office wait` in the background now (a Bash call with run_in_background: true), then \
end your turn. When it exits, run `agent-office take`, act on each answer, and start the \
wait again.";

fn session_start_text(held: u64) -> String {
    format!(
        "agent-office: {held} answer(s) held for this session. Keep `agent-office wait` \
         running in the background (a Bash call with run_in_background: true) while this \
         session owns pages. When it exits, run `agent-office take`, act on each answer, \
         and start the wait again."
    )
}

/// Whether the session has an open unattended run.
fn run_open(status: &Value) -> bool {
    status["run_open"].as_bool() == Some(true)
}

/// Whether the session owns pages, has no `wait` connected and no open
/// run. A session the service has never seen (`Null`) owns none.
fn needs_wait(status: &Value) -> bool {
    status["owns_pages"].as_bool() == Some(true)
        && status["waiting"].as_bool() == Some(false)
        && !run_open(status)
}

/// Claims, writes and acks held answers within the hook's limits, with
/// `tail` as the text's last line before any overflow line, and runs
/// `after_write` alongside the ack once something has been written.
/// Returns whether anything was written.
async fn deliver(
    ctx: &Context,
    name: HookName,
    tail: Option<&str>,
    deadline: Instant,
    after_write: impl Future<Output = ()>,
) -> Result<bool, CliError> {
    let gate = Gate::new();
    let render = |claimed: &[Claimed]| {
        let full = claimed.len() >= MAX_ANSWERS;
        let (text, included) = delivery_text(claimed, full, ctx.skill_line().as_deref(), tail);
        let mut bytes = name.output(&text).to_string().into_bytes();
        bytes.push(b'\n');
        Rendered { bytes, included }
    };
    let out = gate.writer(std::io::stdout());
    let work = claim_write_ack(&ctx.client, ctx.session.as_str(), MAX_ANSWERS, render, out);
    tokio::pin!(work);

    let mut result = None;
    // Until the write starts, the pre-write deadline holds. A hook that
    // gives up writes nothing; its claims return to Held when their
    // leases end.
    tokio::select! {
        r = &mut work => result = Some(r),
        () = gate.reached(Stage::Writing) => {}
        () = tokio::time::sleep_until(deadline) => {
            if gate.give_up() {
                return Err(gave_up("writing"));
            }
        }
    }
    // The write itself goes at the pace of whoever reads stdout.
    if result.is_none() {
        tokio::select! {
            r = &mut work => result = Some(r),
            () = gate.reached(Stage::Written) => {}
        }
    }
    let written = gate.written();
    let ack = async {
        match result {
            Some(r) => r.map(|_| ()),
            None => match tokio::time::timeout(ACK_LIMIT, &mut work).await {
                Ok(r) => r.map(|_| ()),
                Err(_) => {
                    // The output stands; the answers are Held again once
                    // their leases end.
                    warn(
                        &json!({"code": "ack_failed", "detail": "no reply within 3 s"}).to_string(),
                    );
                    Ok(())
                }
            },
        }
    };
    let after = async {
        if written && tokio::time::timeout(ACK_LIMIT, after_write).await.is_err() {
            warn(&gave_up("recording the stop").report());
        }
    };
    let (acked, ()) = tokio::join!(ack, after);
    acked?;
    Ok(written)
}

/// When a read that may take `limit` has to end: never after `deadline`.
fn read_until(now: Instant, limit: Duration, deadline: Instant) -> Instant {
    deadline.min(now + limit)
}

/// Runs `fut` until the pre-write deadline.
async fn within<T>(
    deadline: Instant,
    fut: impl Future<Output = Result<T, CliError>>,
) -> Result<T, CliError> {
    tokio::time::timeout_at(deadline, fut)
        .await
        .map_err(|_| gave_up("writing"))?
}

fn gave_up(what: &str) -> CliError {
    CliError::Unreachable(format!(
        "the hook gave up before {what}: the service is too slow"
    ))
}

/// Reads all of stdin on its own thread, so a stdin that never closes
/// can't hold the hook past its deadline.
async fn read_stdin() -> Result<Vec<u8>, CliError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = std::io::stdin().lock().read_to_end(&mut bytes);
        let _ = tx.send(read.map(|_| bytes));
    });
    rx.await
        .map_err(|_| CliError::Usage("can't read stdin".into()))?
        .map_err(|e| CliError::Usage(format!("can't read stdin: {e}")))
}

/// Writes one JSON line to stdout and flushes it.
fn write_output(value: &Value) -> Result<(), CliError> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{value}")
        .and_then(|()| out.flush())
        .map_err(|e| CliError::Output(e.to_string()))
}

/// The session the hook runs for, where, and its client.
struct Context {
    home: PathBuf,
    client: Client,
    session: SessionId,
    folder: PathBuf,
    records_dir: PathBuf,
}

impl Context {
    /// Session: stdin `session_id`, else `CLAUDE_CODE_SESSION_ID`. Folder:
    /// `CLAUDE_PROJECT_DIR`, else stdin `cwd`, else the current directory.
    fn resolve(input: &Input) -> Result<Self, CliError> {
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
        let records_dir = records_dir()?;
        let home = paths::home().map_err(|e| CliError::Usage(e.to_string()))?;
        let client = Client::new(&home)?.with_timeout(REQUEST_LIMIT);
        Ok(Self {
            home,
            client,
            session,
            folder,
            records_dir,
        })
    }

    /// The line naming the installed skill's version, if it has one.
    fn skill_line(&self) -> Option<String> {
        installed_skill_version(&self.home).map(|v| skill_line(&v))
    }

    /// Sends `signal`; `keep_turn` and `host_ref` go on the wire only when
    /// set.
    async fn record(&self, signal: Signal, keep_turn: bool) -> Result<(), CliError> {
        let mut body = json!({
            "session": self.session,
            "folder": self.folder,
            "records_dir": self.records_dir,
            "signal": signal,
            // Not UTF-8, unset or over the store's limit: sent as null,
            // which records nothing.
            "path": std::env::var("PATH")
                .ok()
                .filter(|p| p.len() <= MAX_PATH_ENV_BYTES),
        });
        if keep_turn {
            body["keep_turn"] = json!(true);
        }
        if let Some(host_ref) = host_ref() {
            body["host_ref"] = json!(host_ref);
        }
        self.client.post("/signals", &body).await.map(|_| ())
    }

    /// Sends `name`'s quiet signal, if it has one.
    async fn record_quiet(&self, name: HookName, keep_turn: bool) -> Result<(), CliError> {
        match name.quiet_signal() {
            Some(signal) => self.record(signal, keep_turn).await,
            None => Ok(()),
        }
    }

    /// Whether the owner keeps questions on pages, read within `limit` and
    /// by `deadline`, whichever comes first. A reply that doesn't say on or
    /// off is an error, as is an older service's 404.
    async fn ask_on_pages(&self, limit: Duration, deadline: Instant) -> Result<bool, CliError> {
        let until = read_until(Instant::now(), limit, deadline);
        let settings = tokio::time::timeout_at(until, self.client.get("/settings"))
            .await
            .map_err(|_| gave_up("reading the settings"))??;
        settings["ask_on_pages"]["on"]
            .as_bool()
            .ok_or_else(|| CliError::Service(json!({"code": "unexpected_reply"})))
    }

    async fn status(&self) -> Result<Value, CliError> {
        self.client
            .get(&format!("/sessions/{}", segment(self.session.as_str())))
            .await
    }

    /// The session's status, or `Null` for a session the service has
    /// never seen.
    async fn status_or_unseen(&self) -> Result<Value, CliError> {
        match self.status().await {
            Err(CliError::Refused(v)) if v["code"] == "not_found" => Ok(Value::Null),
            other => other,
        }
    }
}

fn absolute(path: PathBuf) -> Result<PathBuf, CliError> {
    if path.is_relative() {
        return Ok(folder()?.join(path));
    }
    Ok(path)
}

/// How far the hook's write has got.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Nothing written yet; the hook may still give up.
    Idle,
    /// The first byte is on its way; the hook no longer gives up.
    Writing,
    /// Everything is written and flushed.
    Written,
    /// The hook gave up before writing; nothing will be written.
    GaveUp,
}

/// Decides, once, between writing and giving up: whichever comes first
/// wins, so a hook that gave up never writes and one that started
/// writing never gives up.
#[derive(Clone)]
struct Gate {
    stage: Arc<watch::Sender<Stage>>,
}

impl Gate {
    fn new() -> Self {
        Self {
            stage: Arc::new(watch::Sender::new(Stage::Idle)),
        }
    }

    fn writer<W: Write>(&self, inner: W) -> GateWriter<W> {
        GateWriter {
            gate: self.clone(),
            inner,
        }
    }

    /// Gives up if nothing has been written yet; returns whether it did.
    fn give_up(&self) -> bool {
        self.stage.send_if_modified(|s| {
            if *s == Stage::Idle {
                *s = Stage::GaveUp;
                true
            } else {
                false
            }
        })
    }

    /// Starts writing unless the hook gave up; returns whether it may.
    fn start(&self) -> bool {
        let mut allowed = false;
        self.stage.send_if_modified(|s| match s {
            Stage::Idle => {
                *s = Stage::Writing;
                allowed = true;
                true
            }
            Stage::GaveUp => false,
            Stage::Writing | Stage::Written => {
                allowed = true;
                false
            }
        });
        allowed
    }

    fn written(&self) -> bool {
        *self.stage.borrow() == Stage::Written
    }

    /// Resolves once the write has reached `stage` (`Writing` or `Written`).
    async fn reached(&self, stage: Stage) {
        let mut rx = self.stage.subscribe();
        let _ = rx
            .wait_for(|s| match stage {
                Stage::Writing => matches!(s, Stage::Writing | Stage::Written),
                _ => *s == stage,
            })
            .await;
    }
}

/// Stdout behind the gate.
struct GateWriter<W> {
    gate: Gate,
    inner: W,
}

impl<W: Write> GateWriter<W> {
    fn start(&self) -> std::io::Result<()> {
        if self.gate.start() {
            Ok(())
        } else {
            Err(std::io::Error::other("the hook gave up before writing"))
        }
    }
}

impl<W: Write> Write for GateWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.start()?;
        self.inner.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.start()?;
        self.inner.flush()?;
        self.gate.stage.send_replace(Stage::Written);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_ends_at_its_limit_or_the_deadline() {
        let now = Instant::now();
        let second = Duration::from_secs(1);
        assert_eq!(read_until(now, second, now + 5 * second), now + second);
        let near = now + Duration::from_millis(400);
        assert_eq!(read_until(now, second, near), near);
    }

    #[test]
    fn gate_that_gave_up_never_writes() {
        let gate = Gate::new();
        let mut out = gate.writer(Vec::new());
        assert!(gate.give_up());
        assert!(out.write_all(b"x").is_err());
        assert!(out.flush().is_err());
        assert!(out.inner.is_empty());
        assert!(!gate.written());
    }

    #[test]
    fn gate_that_started_writing_never_gives_up() {
        let gate = Gate::new();
        let mut out = gate.writer(Vec::new());
        out.write_all(b"x").unwrap();
        assert!(!gate.give_up());
        assert!(!gate.written());
        out.flush().unwrap();
        assert!(gate.written());
        assert!(!gate.give_up());
        assert_eq!(out.inner, b"x");
    }
}
