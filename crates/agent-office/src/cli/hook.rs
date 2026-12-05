//! `agent-office hook <event>`: what each Claude Code hook runs.
//!
//! It reads the hook's JSON from stdin, records the event for the session,
//! and on UserPromptSubmit, PostToolUse and Stop delivers held answers as
//! context the model reads. It always exits 0: on any error it writes
//! nothing to stdout and one line to stderr, so a hook never fails a turn.
//!
//! Time: each request has 3 s; everything before the write has 6 s from
//! the start; after the write, the ack (and Stop's record) has 3 s. The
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
use ao_core::model::{AnswerId, SessionId};
use ao_core::sessions::MAX_PATH_ENV_BYTES;
use clap::{Args, ValueEnum};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

use super::client::{Client, segment};
use super::take::{Rendered, answer_line, claim_write_ack};
use super::{CliError, unattended, warn};
use crate::paths;

/// The limit on each request a hook makes.
pub const REQUEST_LIMIT: Duration = Duration::from_secs(3);
/// A hook that hasn't started writing by then gives up.
pub const PRE_WRITE_LIMIT: Duration = Duration::from_secs(6);
/// After the write: the time for the one ack attempt.
pub const ACK_LIMIT: Duration = Duration::from_secs(3);
/// The longest delivery text, in UTF-16 code units (the length Claude
/// Code's 10,000 cap counts).
pub const MAX_TEXT_UNITS: usize = 9_000;
/// The most answers one hook claims.
pub const MAX_ANSWERS: usize = 8;
/// How long Stop waits before reading the session's status again, so a
/// `wait` started just before the stop isn't started twice.
const NUDGE_RECHECK: Duration = Duration::from_millis(500);

const OVERFLOW_LINE: &str = "More answers are held: run agent-office take.";
/// Stop's last line before any overflow line: the background wait exited
/// when the answers were held, and the next stop won't remind the agent.
const RESTART_WAIT_LINE: &str = "After acting on these, start `agent-office wait` in the \
background again (run_in_background) before ending your turn.";

#[derive(Args)]
pub struct HookArgs {
    /// The Claude Code hook this runs for: session-start,
    /// user-prompt-submit, post-tool-use or stop. Checked by the hook
    /// itself, so a wrong or missing name still exits 0 (Claude Code reads
    /// exit 2 as "block").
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
    PostToolUse,
    Stop,
}

impl HookName {
    /// The name Claude Code gives the hook, as its output must repeat it.
    fn claude_name(self) -> &'static str {
        match self {
            HookName::SessionStart => "SessionStart",
            HookName::UserPromptSubmit => "UserPromptSubmit",
            HookName::PostToolUse => "PostToolUse",
            HookName::Stop => "Stop",
        }
    }

    /// The event recorded when nothing is delivered.
    fn quiet_event(self) -> &'static str {
        match self {
            HookName::SessionStart => "session_start",
            HookName::UserPromptSubmit => "user_prompt_submit",
            HookName::PostToolUse => "post_tool_use",
            HookName::Stop => "stop_idle",
        }
    }

    /// The hook's whole stdout for `text`: a block with `text` as the
    /// reason for Stop, else `text` as additional context.
    fn output(self, text: &str) -> Value {
        match self {
            HookName::Stop => json!({"decision": "block", "reason": text}),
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
             post-tool-use and stop",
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
    let (input, ctx) = within(deadline, async {
        let input = read_input().await?;
        let ctx = Context::resolve(&input)?;
        Ok((input, ctx))
    })
    .await?;
    let subagent = input.agent_id.as_deref().is_some_and(|a| !a.is_empty());
    let source = input.source.as_deref();
    let unattended = unattended();

    if subagent {
        // Answers go to the main agent: record the event, deliver nothing.
        return within(deadline, ctx.record(name.quiet_event(), source)).await;
    }
    match name {
        HookName::SessionStart => {
            let text = within(deadline, async {
                ctx.record("session_start", source).await?;
                let status = ctx.status().await?;
                let held = status["held"].as_u64().unwrap_or(0);
                let owns_pages = status["owns_pages"].as_bool() == Some(true);
                // A run agent-office reopened, or any session nobody
                // attends, gets no advice to keep a wait.
                let quiet = unattended || run_open(&status) || !(owns_pages || held > 0);
                Ok((!quiet).then(|| session_start_text(held)))
            })
            .await?;
            match text {
                Some(text) => write_output(&name.output(&text)),
                None => Ok(()),
            }
        }
        HookName::UserPromptSubmit | HookName::PostToolUse => {
            within(deadline, ctx.record(name.quiet_event(), None)).await?;
            deliver(&ctx, name, None, deadline, std::future::ready(())).await?;
            Ok(())
        }
        HookName::Stop if input.stop_hook_active => {
            // The turn already continued once for a Stop hook: end it.
            within(deadline, ctx.record("stop_idle", None)).await
        }
        HookName::Stop => stop(&ctx, unattended, deadline).await,
    }
}

/// Stop: deliver held answers, else nudge a background `wait` if the
/// session owns pages and has none, else end the turn. Only the final
/// event is recorded. Inside an unattended run, or in a session nobody
/// attends (`unattended`), it never nudges, and a delivery leaves out the
/// line about starting the wait again.
async fn stop(ctx: &Context, unattended: bool, deadline: Instant) -> Result<(), CliError> {
    let result = stop_or_fail(ctx, unattended, deadline).await;
    if result.is_err() {
        // Nothing was written, so the turn ends here. Record that, best
        // effort, within the 3 s after the pre-write limit (9 s in all), so
        // the turn doesn't read busy until the 30-minute rule.
        let record = ctx.record("stop_idle", None);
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
        if let Err(e) = ctx.record("stop_delivered", None).await {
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
        return within(deadline, ctx.record("stop_idle", None)).await;
    }
    write_output(&HookName::Stop.output(NUDGE_TEXT))?;
    match tokio::time::timeout(ACK_LIMIT, ctx.record("stop_delivered", None)).await {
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
        let (text, included) = delivery_text(claimed, claimed.len() >= MAX_ANSWERS, tail);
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

/// The delivery text for `claimed`, and the answers it shows, in claim
/// order. It is at most `MAX_TEXT_UNITS` UTF-16 units: a first line with
/// the count, one JSON line per answer (as `take` prints it), `tail` if
/// given, and a last line saying more are held when any answer is left
/// out or the claim was `full` (more may be waiting). An answer whose line
/// doesn't fit even alone is named by id on that last line.
pub fn delivery_text(
    claimed: &[Claimed],
    full: bool,
    tail: Option<&str>,
) -> (String, Vec<AnswerId>) {
    // An answer that can't be printed is left out, so it is released.
    let lines: Vec<(AnswerId, String)> = claimed
        .iter()
        .filter_map(|c| Some((c.id, answer_line(c)?)))
        .collect();
    let (fitting, oversized): (Vec<_>, Vec<_>) = lines.iter().partition(|(_, line)| {
        let tail = tail.map_or(0, |t| 1 + units(t));
        units(&first_line(1)) + 1 + units(line) + tail <= MAX_TEXT_UNITS
    });
    let overflow = |left_out: bool| -> Option<String> {
        if oversized.is_empty() && !left_out && !full {
            return None;
        }
        let mut line = OVERFLOW_LINE.to_owned();
        if !oversized.is_empty() {
            let ids: Vec<String> = oversized.iter().map(|(id, _)| id.to_string()).collect();
            line.push_str(&format!(" Too long to show here: {}.", ids.join(", ")));
        }
        Some(line)
    };
    for k in (0..=fitting.len()).rev() {
        let mut parts: Vec<String> = Vec::new();
        if k > 0 {
            parts.push(first_line(k));
            parts.extend(fitting[..k].iter().map(|(_, line)| line.clone()));
        }
        parts.extend(tail.map(str::to_owned));
        parts.extend(overflow(k < fitting.len()));
        let text = parts.join("\n");
        if units(&text) <= MAX_TEXT_UNITS {
            return (text, fitting[..k].iter().map(|(id, _)| *id).collect());
        }
    }
    // Unreachable in practice: the overflow line alone always fits.
    (OVERFLOW_LINE.to_owned(), Vec::new())
}

/// A text's length as Claude Code counts it: UTF-16 code units.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

fn first_line(n: usize) -> String {
    format!("agent-office: {n} answer(s) arrived. Each is separate; act on each id once.")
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
async fn read_input() -> Result<Input, CliError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = std::io::stdin().lock().read_to_end(&mut bytes);
        let _ = tx.send(read.map(|_| bytes));
    });
    let bytes = rx
        .await
        .map_err(|_| CliError::Usage("can't read stdin".into()))?
        .map_err(|e| CliError::Usage(format!("can't read stdin: {e}")))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| CliError::Usage(format!("stdin is not a hook's JSON: {e}")))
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
    client: Client,
    session: SessionId,
    folder: PathBuf,
    config_dir: PathBuf,
}

impl Context {
    /// Session: stdin `session_id`, else `CLAUDE_CODE_SESSION_ID`. Folder:
    /// `CLAUDE_PROJECT_DIR`, else stdin `cwd`, else the current directory.
    fn resolve(input: &Input) -> Result<Self, CliError> {
        let session = input
            .session_id
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                std::env::var("CLAUDE_CODE_SESSION_ID")
                    .ok()
                    .filter(|s| !s.is_empty())
            })
            .ok_or_else(|| CliError::Usage("no session id".into()))?;
        // Not echoed: it may hold a line break.
        let session =
            SessionId::parse(&session).map_err(|_| CliError::Usage("invalid session id".into()))?;
        let folder = match std::env::var_os("CLAUDE_PROJECT_DIR").filter(|d| !d.is_empty()) {
            Some(dir) => absolute(PathBuf::from(dir))?,
            None => match input.cwd.clone().filter(|c| !c.as_os_str().is_empty()) {
                Some(cwd) => absolute(cwd)?,
                None => super::folder()?,
            },
        };
        let config_dir = super::config_dir()?;
        let home = paths::home().map_err(|e| CliError::Usage(e.to_string()))?;
        let client = Client::new(&home)?.with_timeout(REQUEST_LIMIT);
        Ok(Self {
            client,
            session,
            folder,
            config_dir,
        })
    }

    async fn record(&self, event: &str, source: Option<&str>) -> Result<(), CliError> {
        self.client
            .post(
                "/sessions/hook",
                &json!({
                    "session": self.session,
                    "folder": self.folder,
                    "config_dir": self.config_dir,
                    "event": event,
                    "source": source,
                    // Not UTF-8, unset or over the store's limit: sent as
                    // null, which records nothing.
                    "path": std::env::var("PATH")
                        .ok()
                        .filter(|p| p.len() <= MAX_PATH_ENV_BYTES),
                }),
            )
            .await
            .map(|_| ())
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
        return Ok(super::folder()?.join(path));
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
