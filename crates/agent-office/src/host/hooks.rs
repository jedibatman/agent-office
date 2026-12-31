//! `agent-office hook <event>`: what an agent host's hook runs. The host
//! gives it a [`Profile`]: where the session comes from, the limits and the
//! texts that are its own.
//!
//! It reads the hook's JSON from stdin, sends the session's lifecycle signal,
//! and on UserPromptSubmit, PostToolUse and Stop delivers held answers as
//! context the model reads. It always exits 0: on any error it writes
//! nothing to stdout and one line to stderr, so a hook never fails a turn.
//!
//! Time: each request has 3 s; everything before the write has 6 s from
//! the start; after the write, the ack (and Stop's record) has 3 s. The
//! write itself goes at the pace of whoever reads stdout (a host reads it at
//! once), so apart from the write a hook takes at most 9 s, under the
//! 10 s that the hosts' plugins give a hook. An interruption's hook, which
//! gets 3 s, only sends its signal and has 2 s in all.

use std::future::Future;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use ao_core::Claimed;
use ao_core::model::SessionId;
use ao_core::sessions::{MAX_PATH_ENV_BYTES, Signal};
use clap::ValueEnum;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

pub use super::delivery::Limit;
use super::delivery::{MAX_ANSWERS, delivery_text, skill_line};
use super::{default_id, tools};
use crate::cli::client::{Client, segment};
use crate::cli::take::{Rendered, claim_write_ack};
use crate::cli::{CliError, warn};
use crate::paths;

/// The limit on each request a hook makes.
pub const REQUEST_LIMIT: Duration = Duration::from_secs(3);
/// A hook that hasn't started writing by then gives up.
pub const PRE_WRITE_LIMIT: Duration = Duration::from_secs(6);
/// After the write: the time for the one ack attempt.
pub const ACK_LIMIT: Duration = Duration::from_secs(3);
/// All the time an interruption's hook has.
pub const INTERRUPT_LIMIT: Duration = Duration::from_secs(2);
/// How long Stop waits before reading the session's status again, so a
/// `wait` started just before the stop isn't started twice.
const NUDGE_RECHECK: Duration = Duration::from_millis(500);

/// What one agent host's hooks do differently.
pub struct Profile {
    /// The host's id.
    pub host: &'static str,
    /// The hooks the host runs. Any other is refused.
    pub events: &'static [HookName],
    /// The limit on text the agent reads as additional context.
    pub context: Limit,
    /// The limit on the reason that keeps a stopping turn going.
    pub stop: Limit,
    /// Whether a helper agent's hooks leave the session's turn as it was.
    pub helper_keeps_turn: bool,
    /// What Stop says about the background `wait`; `None` for a host whose
    /// sessions need none.
    pub waits: Option<WaitAdvice>,
    /// The command that takes the answers a delivery left out.
    pub take: &'static str,
    /// The session a hook runs for, from its stdin and the host's variables.
    pub resolve: fn(&Input) -> Result<Origin, CliError>,
    /// Whether nobody attends the session, so nothing advises a `wait`.
    pub unattended: fn() -> bool,
    /// The version of this host's skill installed in the home, if a delivery
    /// should name it.
    pub skill_version: fn(&Path) -> Option<String>,
    /// SessionStart's text, given how many answers are held.
    pub session_start_text: fn(held: u64) -> Option<String>,
}

/// What Stop says in a host whose agent keeps a background `wait` running.
pub struct WaitAdvice {
    /// The whole reason when the session owns pages and no `wait` is
    /// connected.
    pub start: &'static str,
    /// A delivery's last line before any overflow line: the `wait` exited
    /// when the answers were held, and the next stop won't remind the agent.
    pub restart: &'static str,
}

/// The session a hook runs for, and where.
pub struct Origin {
    pub session: SessionId,
    pub folder: PathBuf,
    pub records_dir: PathBuf,
    /// The host's own reference for the session, if it gives one.
    pub host_ref: Option<String>,
}

/// A hook, named on the command line in kebab case.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum HookName {
    SessionStart,
    UserPromptSubmit,
    PostToolUse,
    Stop,
    Interrupt,
}

impl HookName {
    /// The name the hosts give the hook, as its output must repeat it.
    fn output_name(self) -> &'static str {
        match self {
            HookName::SessionStart => "SessionStart",
            HookName::UserPromptSubmit => "UserPromptSubmit",
            HookName::PostToolUse => "PostToolUse",
            HookName::Stop => "Stop",
            HookName::Interrupt => "Interrupt",
        }
    }

    /// The signal sent when nothing is delivered.
    fn quiet_signal(self) -> Signal {
        match self {
            HookName::SessionStart => Signal::Start,
            HookName::UserPromptSubmit => Signal::Prompt,
            HookName::PostToolUse => Signal::Step,
            HookName::Stop => Signal::StopIdle,
            HookName::Interrupt => Signal::Interrupt,
        }
    }

    /// Whether the signal leaves the turn as it was: a SessionStart from
    /// compaction happens mid-turn, and a helper agent's hook does where
    /// its host says so.
    fn keeps_turn(self, input: &Input, profile: &Profile) -> bool {
        (self == HookName::SessionStart && input.source.as_deref() == Some("compact"))
            || (input.is_helper() && profile.helper_keeps_turn)
    }

    /// The hook's whole stdout for `text`: a block with `text` as the
    /// reason for Stop, else `text` as additional context.
    fn output(self, text: &str) -> Value {
        match self {
            HookName::Stop => json!({"decision": "block", "reason": text}),
            _ => json!({"hookSpecificOutput": {
                "hookEventName": self.output_name(),
                "additionalContext": text,
            }}),
        }
    }
}

/// The fields of the hook's stdin this command uses; the rest are ignored.
#[derive(Deserialize)]
pub struct Input {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    stop_hook_active: bool,
    #[serde(default)]
    agent_id: Option<String>,
}

impl Input {
    /// Whether a helper agent's step ran the hook, not the main agent's.
    fn is_helper(&self) -> bool {
        self.agent_id.as_deref().is_some_and(|a| !a.is_empty())
    }
}

/// Runs the hook for `event` and exits 0 whatever happens.
pub fn run(profile: &'static Profile, event: &str) -> ExitCode {
    let known = profile.events.iter().copied();
    let Some(name) = known.clone().find(|name| arg_name(*name) == event) else {
        // The name is not echoed: it may hold a line break.
        let names: Vec<_> = known.map(arg_name).collect();
        return refuse("event", &names);
    };
    match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => {
            if let Err(e) = runtime.block_on(hook(profile, name)) {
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

/// The event's name on the command line.
fn arg_name(name: HookName) -> String {
    let value = name.to_possible_value().expect("no hook is hidden");
    value.get_name().to_owned()
}

/// Says that the hook's `what` is none of `known`, and exits 0.
pub fn refuse(what: &str, known: &[impl AsRef<str>]) -> ExitCode {
    let known: Vec<&str> = known.iter().map(AsRef::as_ref).collect();
    let (last, rest) = known.split_last().expect("one at least is known");
    warn(&format!(
        "error: the hook {what} must be one of {} and {last}",
        rest.join(", ")
    ));
    ExitCode::SUCCESS
}

async fn hook(profile: &'static Profile, name: HookName) -> Result<(), CliError> {
    let limit = match name {
        HookName::Interrupt => INTERRUPT_LIMIT,
        _ => PRE_WRITE_LIMIT,
    };
    let deadline = Instant::now() + limit;
    let (input, ctx) = within(deadline, async {
        let input = read_input().await?;
        let ctx = Context::resolve(profile, &input)?;
        Ok((input, ctx))
    })
    .await?;
    let keep_turn = name.keeps_turn(&input, profile);
    let unattended = (profile.unattended)();

    if input.is_helper() || name == HookName::Interrupt {
        // Answers go to the main agent, in a turn that goes on: send the
        // signal, deliver nothing.
        return within(deadline, ctx.record(name.quiet_signal(), keep_turn)).await;
    }
    match name {
        HookName::SessionStart => {
            let text = within(deadline, async {
                ctx.record(Signal::Start, keep_turn).await?;
                let status = ctx.status().await?;
                let held = status["held"].as_u64().unwrap_or(0);
                let owns_pages = status["owns_pages"].as_bool() == Some(true);
                if !owns_pages && held == 0 {
                    return Ok(None);
                }
                // A run agent-office reopened, or any session nobody
                // attends, gets no advice to keep a wait.
                let quiet = unattended || run_open(&status);
                let advice = (!quiet)
                    .then(|| (profile.session_start_text)(held))
                    .flatten();
                let lines = [advice, ctx.skill_line()];
                let text = lines.into_iter().flatten().collect::<Vec<_>>().join("\n");
                Ok((!text.is_empty()).then_some(text))
            })
            .await?;
            match text {
                Some(text) => write_output(&name.output(&text)),
                None => Ok(()),
            }
        }
        HookName::UserPromptSubmit | HookName::PostToolUse => {
            within(deadline, ctx.record(name.quiet_signal(), false)).await?;
            deliver(&ctx, name, None, deadline, std::future::ready(())).await?;
            Ok(())
        }
        HookName::Stop if input.stop_hook_active => {
            // The turn already continued once for a Stop hook: end it.
            within(deadline, ctx.record(Signal::StopIdle, false)).await
        }
        HookName::Stop => stop(&ctx, unattended, deadline).await,
        HookName::Interrupt => unreachable!("it only sends its signal"),
    }
}

/// Stop: deliver held answers, else, in a host whose agent keeps a
/// background `wait`, ask for one if the session owns pages and has none,
/// else end the turn. Only the final signal is sent. Inside an unattended
/// run, or in a session nobody attends (`unattended`), it never asks, and a
/// delivery leaves out the line about starting the wait again.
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
    let waits = ctx.profile.waits.as_ref();
    let tail = waits.filter(|_| !no_wait).map(|advice| advice.restart);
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
        let wanted = !unattended && status.as_ref().is_some_and(needs_wait);
        let Some(advice) = waits.filter(|_| wanted) else {
            return Ok(None);
        };
        // No test pins this re-read: a `wait` that connects within these
        // 500 ms can't be timed deterministically from outside. The quiet
        // case with a wait already connected is tested.
        tokio::time::sleep(NUDGE_RECHECK).await;
        Ok(needs_wait(&ctx.status_or_unseen().await?).then_some(advice.start))
    })
    .await?;
    let Some(nudge) = nudge else {
        return within(deadline, ctx.record(Signal::StopIdle, false)).await;
    };
    write_output(&HookName::Stop.output(nudge))?;
    match tokio::time::timeout(ACK_LIMIT, ctx.record(Signal::StopDelivered, false)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => warn(&e.report()),
        Err(_) => warn(&gave_up("recording the stop").report()),
    }
    Ok(())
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
    let limit = match name {
        HookName::Stop => &ctx.profile.stop,
        _ => &ctx.profile.context,
    };
    let render = |claimed: &[Claimed]| {
        let full = claimed.len() >= MAX_ANSWERS;
        let (text, included) = delivery_text(
            claimed,
            full,
            ctx.skill_line().as_deref(),
            tail,
            limit,
            ctx.profile.take,
        );
        let mut bytes = name.output(&text).to_string().into_bytes();
        bytes.push(b'\n');
        Rendered { bytes, included }
    };
    let out = gate.writer(std::io::stdout());
    let work = claim_write_ack(
        &ctx.client,
        ctx.origin.session.as_str(),
        MAX_ANSWERS,
        render,
        out,
    );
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

/// The session the hook runs for, its host's profile, and its client.
struct Context {
    profile: &'static Profile,
    home: PathBuf,
    client: Client,
    origin: Origin,
}

impl Context {
    fn resolve(profile: &'static Profile, input: &Input) -> Result<Self, CliError> {
        let origin = (profile.resolve)(input)?;
        let home = paths::home().map_err(|e| CliError::Usage(e.to_string()))?;
        let client = Client::new(&home)?.with_timeout(REQUEST_LIMIT);
        Ok(Self {
            profile,
            home,
            client,
            origin,
        })
    }

    /// The line naming the installed skill's version, if it has one.
    fn skill_line(&self) -> Option<String> {
        (self.profile.skill_version)(&self.home).map(|v| skill_line(&v))
    }

    async fn record(&self, signal: Signal, keep_turn: bool) -> Result<(), CliError> {
        let host = self.profile.host;
        let outer = outer_session(host);
        let body = signal_body(host, &self.origin, outer.as_ref(), signal, keep_turn);
        self.client.post("/signals", &body).await.map(|_| ())
    }

    async fn status(&self) -> Result<Value, CliError> {
        self.client
            .get(&format!(
                "/sessions/{}",
                segment(self.origin.session.as_str())
            ))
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

/// The session id that another host than `own` gives this process. The hook
/// got its own from its host, so the other was there before its session
/// began: that session is outside. A malformed one is left out, and the hook
/// goes on.
fn outer_session(own: &str) -> Option<SessionId> {
    let others = tools().iter().filter(|host| host.id() != own);
    others
        .filter_map(|host| host.session_from_env())
        .find_map(|id| SessionId::parse(&id).ok())
}

/// The body of `POST /signals`. `host`, `keep_turn`, `host_ref` and
/// `outer_session` are there only when they say something: the service takes a
/// signal without a host as [`default_id`]'s, and one from before
/// `outer_session` refuses the field, null too.
fn signal_body(
    host: &str,
    origin: &Origin,
    outer: Option<&SessionId>,
    signal: Signal,
    keep_turn: bool,
) -> Value {
    let mut body = json!({
        "session": origin.session,
        "folder": origin.folder,
        "records_dir": origin.records_dir,
        "signal": signal,
        // Not UTF-8, unset or over the store's limit: sent as null, which
        // records nothing.
        "path": std::env::var("PATH")
            .ok()
            .filter(|p| p.len() <= MAX_PATH_ENV_BYTES),
    });
    if host != default_id().as_str() {
        body["host"] = json!(host);
    }
    if keep_turn {
        body["keep_turn"] = json!(true);
    }
    if let Some(host_ref) = &origin.host_ref {
        body["host_ref"] = json!(host_ref);
    }
    if let Some(outer) = outer {
        body["outer_session"] = json!(outer);
    }
    body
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

    /// A host that differs from the first one in every way a profile can
    /// say.
    const OTHER: Profile = Profile {
        host: "other",
        events: &[HookName::Stop, HookName::Interrupt],
        context: Limit {
            max: 100,
            measure: str::len,
        },
        stop: Limit {
            max: 50,
            measure: str::len,
        },
        helper_keeps_turn: true,
        waits: None,
        take: "agent-office take --host other",
        resolve: |_| Err(CliError::Usage("no session id".into())),
        unattended: || false,
        skill_version: |_| None,
        session_start_text: |_| None,
    };

    /// The service takes a signal with no host as the first host's, so only
    /// another host names itself.
    #[test]
    fn signal_names_only_another_host() {
        let origin = Origin {
            session: SessionId::parse("s1").unwrap(),
            folder: "/work".into(),
            records_dir: "/records".into(),
            host_ref: None,
        };
        let body = |host: &str| signal_body(host, &origin, None, Signal::Step, false);
        assert_eq!(body(OTHER.host)["host"], "other");
        assert!(body(default_id().as_str()).get("host").is_none());
    }

    #[test]
    fn helper_keeps_the_turn_only_where_its_host_says_so() {
        let first = Profile {
            helper_keeps_turn: false,
            ..OTHER
        };
        let input = |v: Value| serde_json::from_value::<Input>(v).unwrap();
        let helper = input(json!({"agent_id": "a1"}));
        for main in [input(json!({})), input(json!({"agent_id": ""}))] {
            assert!(!HookName::Stop.keeps_turn(&main, &OTHER));
        }
        assert!(HookName::Stop.keeps_turn(&helper, &OTHER));
        assert!(!HookName::Stop.keeps_turn(&helper, &first));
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
