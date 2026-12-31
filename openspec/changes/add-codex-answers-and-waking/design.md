# Design: Add Codex Answers and Waking

Hooks deliver answers to a Codex session while it works, as they do in Claude Code. When a session is idle, the service runs `codex queue` once with a fixed message, which starts a turn, and the hooks deliver in that turn. An implementer needs only this folder, `serve-several-agent-hosts`, the repo and `AGENTS.md`.

## Context

Facts from the spike of 12/31/2026, with `codex-cli 0.180.0` and the desktop app's engine `0.180.0-alpha.5.1`. **Tested** was run on the owner's Mac. **Documented** is in Codex's docs. **Source** was read in Codex's code at tag `rust-v0.180.0`.

| Fact | Basis |
|---|---|
| SessionStart, UserPromptSubmit, PostToolUse and Stop fire, and accept the output our hook already writes | Tested |
| Stdin's `session_id` equals `CODEX_THREAD_ID` in a main session and stays the same after a resume | Tested |
| A helper agent's hooks carry its parent's `session_id`, and an `agent_id` | Documented |
| `CODEX_SESSION_ID` is the root session's id, and `CODEX_THREAD_ID` the thread's own | Source; equal in every test |
| Hooks run in a login shell, outside the sandbox | Source; tested |
| A background command that exits starts no turn | Tested |
| `codex queue --thread <id> --message <text>` starts a turn in an idle session: 10 s in the CLI, 7.7 s in the desktop engine, 3 s and 7 s in the desktop window with the owner watching | Tested |
| Sent during a turn, the message runs as its own turn afterwards | Tested |
| After the owner interrupts a turn, it is held until the next turn | Tested |
| Sent to a closed session, it stays queued. Two of them, and `codex exec resume` lost one | Tested |
| A queued message can't be taken back | Tested |
| Codex holds a file lock on `<CODEX_HOME>/thread-writer-locks/<id>.lock` while the session is open, and removes the file when it closes | Tested; source. Not documented |
| A session nobody is viewing closes after 60 s | Tested on the engines, not in the window |
| The owner must trust a plugin's hooks once. `codex exec` skips untrusted hooks and says nothing | Tested |
| Trust covers every file in the plugin, so any change to one cancels it | Tested; source |
| With the hooks in one plugin and the skill in another, updating the skill keeps the hooks trusted | Tested |
| Additional context over about 2,500 tokens is cut to a preview. `additionalContextLimit` raises that; nothing raises it for Stop's reason | Documented |

## Goals and Non-Goals

**Goals.** A Codex session publishes, gets answers during its turn and is woken when idle. At most one nudge for an answer. Claude Code unchanged. The page never says a session will get an answer that it won't.

**Non-goals.** Running `codex plugin` for the owner, a skill written for Codex throughout, a link to the session, live open and closed status, unattended reopen, sandbox setup. A setting to turn nudges off (D13).

## Decisions

- **D1 Hooks deliver and `codex queue` wakes** (owner, 12/31/2026: Design A of the spike). It beats a client of Codex's app server, which is experimental and can't reach sessions the desktop app has open, and it beats hooks alone, which leave an idle session's answer waiting until the owner types. It costs up to 10 s and one short turn per wake. Recorded as decision 0003. If OpenAI drops `codex queue`, the app server is the fallback.
- **D2 The session id is `CODEX_SESSION_ID`, then `CODEX_THREAD_ID`.** Hooks report the parent's id from a helper agent, while the helper's own `CODEX_THREAD_ID` is another one. A page published under that id would never get its answers. The two are equal in a main session. Task 8.3 checks a helper agent and a forked session for real. If a fork keeps its origin's `CODEX_SESSION_ID` while its hooks report a new id, swap the order.
- **D3 Two host variables and no `--host` is refused.** Codex started from Claude Code sees both sets of variables, and so does Claude Code started from Codex. The environment doesn't say which one is inside. A fixed order would be silently wrong in one direction, and the answer would go to the wrong agent. Walking up the process list could tell in most cases, but it depends on program names and on `ps` being allowed in the sandbox. A refusal costs the agent one repeat with the flag, and an agent always knows which program it is. It gives up a little: a Claude Code session started from inside Codex works today without a flag and won't after this. If nested sessions turn out to publish often, try the process list first and refuse only when it can't tell.
- **D4 Hooks never guess.** The Codex plugin's commands say `--host codex`, and a hook with no `--host` is Claude Code's, as installed today. A build from before this change ignores the new form, warns and exits 0.
- **D5 The hook code is shared.** `host/hooks.rs` gets today's gate, claim, write, ack and Stop logic, and each host gives it a profile: where the session comes from, the limits and the advice lines. A copy for Codex would be quicker to write, but the timing rules are the subtle part, and two copies would drift.
- **D6 A helper agent's hooks keep the turn as it is.** A helper's tool call after its parent stopped would mark the parent busy, and a busy session is never nudged. Claude Code's rule stays, since nothing there depends on it.
- **D7 The nudge uses the stored turn, without the 30-minute rule.** A turn that reads idle only because it went quiet may still be running, in one long command. It may also have been interrupted, when Codex would hold the message anyway. The cost: after an interruption, answers wait for the owner's next message.
- **D8 One timestamp per session limits the nudges.** An answer made after the session's last nudge may cause one, unless a nudge is still out. So no answer causes two, and an answer the agent leaves lying can't start a loop that spends turns. A mark on each answer would say the same with more writes. The time is written before the command starts, because a missed nudge costs a wait and a repeated one costs the owner's usage.
- **D9 A closed session is left alone, and looked at again every 30 s while it has answers held.** That covers a desktop chat the owner clicked away from. The chat may close after a minute; when the owner comes back to it, its lock is taken again and the nudge goes out within 30 s. The check is one file open, with no program run and no model use.
- **D10 "Can't tell" means no nudge.** For unattended reopen the same doubt counts as open. Both choose the side that does nothing. If Codex moves its lock folder, nudges stop, the log says `no_session_records` and pages say "not listening". Answers still come with the next prompt.
- **D11 Two plugins, in a marketplace of their own.** The hooks plugin is frozen, so the owner trusts it once. The marketplace is `agent-office-codex`, because `agent-office` may already be registered in Codex from the stopgap. A changed hooks plugin would need a new version and the owner's trust again, so a golden test guards it. It may still change until the first release that carries it.
- **D12 The first Codex skill is the shared text with a Codex section on top.** The full edition is a rewrite of a 55 KB file that another branch is editing now, and it has to be split so the two can't drift. The section says it wins over what follows, and the CLI backs it: `wait` is refused in Codex with what to do instead. The cost is a skill that says two things in five places. If the live check shows agents following the wrong one, the full edition moves ahead of the installer.
- **D13 Nudges are always on.** The owner's own answer starts them, as it wakes Claude Code today, and each answer can start only one turn. A setting needs a screen and a dialog for a thing that can be stopped by removing the hooks plugin: a session that sends no signals is never nudged. If the turns cost more than expected, a setting on `config` is a small change.
- **D14 An open Codex session reads "Idle" and a closed one "Idle, not listening".** These are the words the page has, and they are true: nothing wakes a closed one. The state is read with the page, and an answer that finds its session closed makes the page look again. A session that closes while its page is on screen shows it at the next read. Watching for that is a later step.
- **D15 The skill line stays out of Codex deliveries for now.** It names the skill in agent-office's folder, while Codex reads its own copy, which is only as new as the last by-hand `codex plugin add`. After every update the line would tell agents to reload a skill that hasn't changed for them. It comes with the installer change.

## Global Constraints

- **Hooks plugin**, in `codex/hooks-plugin/`, name `agent-office-hooks`, version `1.0.0` for good. Each command is exactly this, with the event's name:

  ```sh
  PATH="$PATH:$HOME/.local/bin" agent-office hook --host codex <event>
  ```

  Events `session-start`, `user-prompt-submit`, `post-tool-use` (matcher `*`) and `stop`; `timeout` 10; `additionalContextLimit` 5000 on all but Stop. No `statusMessage`.
- **Layout** of `<home>/codex-plugins/`: `.agents/plugins/marketplace.json`, `agent-office-hooks/` and `agent-office/`, each with `.codex-plugin/plugin.json`. This is Codex's documented layout, and the spike tested the `.claude-plugin/` one. Task 4.1 tries it before the files are frozen. If Codex refuses it, use `.claude-plugin/` for all three. Folders 0700, files 0600, swapped in one step.
- **Delivery limits, Codex.** 12,000 bytes as context, 6,000 as Stop's reason, 8 answers. That is 2.4 bytes a token against limits of 5,000 and 2,500, so dense text still fits. An answer cut to a preview would already count as taken.
- **Delivery limits, Claude Code.** Unchanged: 9,000 UTF-16 units, 8 answers.
- **Hook timing, both.** 3 s a request, 6 s before the write, 3 s for the ack.
- **Nudge message**, exactly:

  ```text
  agent-office: answers are waiting for this session. If none came with this message, run `agent-office take` and act on each.
  ```

- **Nudge command.** `<codex> queue --thread <session> --message <message>`. Working folder: the user's home. Input, output and errors: null. Own process group. `PATH`: the session's, else the fallback folders and then `/usr/bin:/bin:/usr/sbin:/sbin`. `CODEX_HOME`: set only when the records folder isn't `<user home>/.codex`, else removed. Removed always: `CODEX_THREAD_ID`, `CODEX_SESSION_ID`, `CLAUDE_CODE_SESSION_ID`.
- **Finding `codex`.** The absolute folders of the session's `PATH`, then `<user home>/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`. The copy inside the desktop app isn't used, since its place isn't documented.
- **Nudge timing.** Settle 3 s after the last signal; limit 10 s; "out" for 2 minutes; recheck 30 s; 3 tries. The timers run only while an answer is held for a nudged host's session.
- **Session id.** Only a UUID (36 characters, hex and `-` in the usual places) reaches the command, because `--thread` also takes a session's name.
- **Log codes.** `nudged`, `nudge_failed`, `nudge_timeout`, and held back as `nudge_out`, `settle`, `closed`, `no_session_records`, `liveness_unknown`, `no_program`, `bad_session_id`, `update_hold`. Ids and codes only.
- **CLI codes.** `wait_not_needed` (exit 3), `hooks_not_heard` (exit 0, stderr).
- **No migration.** `sessions.nudged_ms` exists since 0012.

## How a Nudge Runs

1. The loop wakes on `AnswerChanged` to Held, `SessionChanged` to idle, `Resync`, start, or its timer.
2. It reads the candidates: sessions of nudged hosts with a signal, a stored turn of idle, no open run, and a Held answer with `made_ms` later than `nudged_ms`.
3. For each it checks, in this order: the update hold, whether a nudge is out, the settle time, the id's form, the program, and the lock. One held back is looked at again after 30 s, or when its settle time ends.
4. `begin_nudge` repeats step 2 for that session in a write transaction, checks again that no nudge is out, and sets `nudged_ms`. If it says no, nothing runs.
5. The command runs. Exit 0 is done. A timeout counts as sent. A failed start or a non-zero exit calls `cancel_nudge` and tries again after 30 s; the third failure leaves the time set and notes the session as unreachable until its next signal.

A nudge that crosses a hook's delivery costs one short turn with nothing to do. That can't be prevented, because Codex can't take a message back; steps 3 and 4 keep the gap to milliseconds.

If the service is down when the nudged turn starts, the hook gives nothing, and the message itself tells the agent to run `take`.

## Interfaces

### What This Needs From `serve-several-agent-hosts`

`HostId`, `Hosts`, `HostTools` and `tools()`, the `host` field on signals and publishes, `RunCandidate.host`, `sessions.host` and `sessions.nudged_ms`. Nothing else in this plan hinges on how that change turns out. If its names change, only the names here do. If the two are merged into one release, order the groups the same way.

### Group 1: Shared Hook Code

Consumes `HostTools`. Produces:

```rust
// crates/agent-office/src/host/hooks.rs
pub struct Limit { pub max: usize, pub measure: fn(&str) -> usize }
pub struct Profile {
    pub host: &'static str,
    pub context: Limit,
    pub stop: Limit,
    pub helper_keeps_turn: bool,
    pub waits: bool,                                   // advice to keep a background wait
    pub resolve: fn(&Input) -> Result<Origin, CliError>, // session, folder, records folder, host_ref
    pub unattended: fn() -> bool,
    pub skill_version: fn(&Path) -> Option<String>,
    pub session_start_text: fn(held: u64) -> Option<String>,
}
pub fn run(profile: &'static Profile, event: &str) -> ExitCode;
// crates/agent-office/src/host/delivery.rs: today's delivery_text, taking a &Limit
```

### Group 2: Codex Binding

Consumes Group 1. Produces `host/codex/{mod,env,hook,liveness,nudge}.rs`, `Codex` in both lists, and on `AgentHost`:

```rust
fn wake(&self) -> Wake;                 // Wake::Wait (Claude Code) or Wake::Nudge (Codex)
fn can_resume(&self) -> bool;           // false for Codex
/// Program, arguments and environment; None when the id isn't in the host's form.
fn nudge_command(&self, program: &Path, session: &SessionId, records_dir: &Path, home: Option<&Path>)
    -> Option<tokio::process::Command>;
```

`resume_command` returns an `Option`, `None` for Codex. Codex gives no session label of its own, no link, no message address and no record age. `Liveness` gains `Unknown`, for a check that failed; the runner treats it as `Open`.

### Group 3: CLI

Consumes Group 2's `HostTools`. Produces:

```rust
// crates/agent-office/src/cli/mod.rs
pub struct Caller { pub host: &'static dyn HostTools, pub session: String }
impl SessionArg { pub fn resolve(&self) -> Result<Caller, CliError>; } // --session and --host
/// Pure: the flags and each host's own session id in, the choice out.
pub fn pick_host(flag: Option<&str>, session: Option<&str>, found: &[(&'static str, Option<String>)])
    -> Result<(&'static str, String), PickError>;
```

`HostTools` gains `wake()`, `can_resume()`, `wait_refusal() -> Option<(&'static str, &'static str)>` (code and detail) and `run_hook(event)`.

### Group 4: Plugins and Skill

Consumes `HostTools`. Produces `codex/hooks-plugin/`, `codex/skill-section.md`, `host/plugin_files.rs` (today's build, swap and sweep, taking a folder name and a builder) and `host/codex/plugin.rs`. Codex's `needs_write` is true when the skill plugin is missing or at another version; its `refresh_integration` returns no warnings and runs nothing.

### Group 5: Store

```rust
// crates/ao-core/src/sessions.rs
pub struct NudgeCandidate { pub session: SessionId, pub host: HostId, pub records_dir: PathBuf,
    pub path_env: Option<String>, pub last_hook_ms: i64, pub nudged_ms: Option<i64> }
pub struct Nudge { pub at_ms: i64, pub before: Option<i64> }
pub fn nudge_candidates(&self, hosts: &[HostId]) -> Result<Vec<NudgeCandidate>, Error>;
pub fn begin_nudge(&self, session: &SessionId, out_ms: i64, now_ms: i64) -> Result<Option<Nudge>, Error>;
pub fn cancel_nudge(&self, session: &SessionId, nudge: &Nudge) -> Result<(), Error>; // only while nudged_ms is at_ms
// OwnerStatus gains #[serde(skip)] host: Option<HostId> and records_dir: Option<PathBuf>
```

### Group 6: The Nudge Loop

Consumes Groups 2 and 5. Produces `service/nudge.rs`: `NudgeConfig::from_vars`, `spawn(store, bus, config, hosts, runner) -> Nudges`, and `Nudges::unreachable_since(&SessionId) -> Option<i64>`.

### Group 7: Honest Status

Consumes Group 6. Produces `service/reach.rs`: `Reach { waiters, hosts, nudges }` with `fill(&SessionId, &mut OwnerStatus)`, which the three owner reads call instead of `Waiters::fill`. The lock check opens one file and takes microseconds, so it runs in the handler.

## Edge Cases

| Case | What Happens |
|---|---|
| Hooks not trusted yet | The session publishes and gets `hooks_not_heard`, which tells the agent what to ask the owner. The page reads "Idle, not listening". No nudge. Answers are held, and `take` works |
| Trust lost later | Codex skips the hooks silently, so the turn never reads busy again. The next publish says `hooks_not_heard`. A nudge still works, through `take` |
| The Claude Code plugin is also in Codex (the stopgap) | Its hooks mark the session as Claude Code's and race with ours. The install steps remove it first |
| `codex exec` | Hooks deliver during the run. Afterwards its lock is free, so no nudge. The 3 s settle keeps one from going out while it exits |
| `/clear` | A new session id. The old session's answers stay held for it, as in Claude Code |
| A page taken over by a Claude Code session | It and its answers follow the new session, which is woken its own way |
| An answer made by an agent | Nudges like any other, as it wakes a Claude Code session's wait |
| Codex uninstalled | `no_program`. The answers stay held |
| The Mac sleeps after a nudge | Codex reads its queue on waking. A newer answer may then cause a second nudge, and one short turn |

## Upgrade and Way Back

- **Upgrade.** No schema change. The start after a self-update writes `<home>/codex-plugins/`. Nothing happens in Codex until the owner adds the plugins.
- **If the build fails to start**, the start guard puts the previous app back by itself, because the schema hasn't moved, as long as the previous app is `serve-several-agent-hosts` or later. That is a reason to release that change on its own first.
- **Going back by hand.** The previous build ignores Codex's hooks (they exit 0) and sends no nudges. Remove the two plugins from Codex if they are in the way.

## Assumptions

- Codex takes the lock again when a closed chat is opened. The source says every writer does; task 8.3 checks it in the window.
- The owner's Homebrew `codex` and the app's own engine keep sharing the queue. They did on 12/31/2026.
- `$HOME` is set in Codex's hook shell. If not, the command still finds `agent-office` on `PATH`.
- The id survives compaction. The docs say SessionStart fires with `compact` for the same session. Task 8.3 checks.

## Ordering and Overlap

| Work | What to Do |
|---|---|
| `serve-several-agent-hosts` | Must be merged first |
| `feat/separate-yes-no-from-choices` | It edits `SKILL.md`. This change doesn't, so either order works. If it lands first, the Codex skill gets its text by itself |
| `feat/change-page-type` | Also changes `SKILL.md`, not here |
| `fix/run-feed-on-linux` | `docs/roadmap.md`, `docs/architecture/flows.md` and `docs/operations.md`; merge by hand |

## Review Focus

- **Never two nudges for one answer**: the transaction in `begin_nudge`, the crash between it and the spawn, and the retry path.
- **Never into a turn, a closed session or a doubt.** Read the candidate query and the order of checks.
- **Nothing leaks** into the arguments, environment or log.
- **No test can reach a real Codex session.** Look for any path that finds `codex` with test hooks on.
- **Claude Code's hook output is byte-identical** after Group 1. No expectation in `hooks.rs` changes.
- **The frozen plugin.** Check it as if it could never be fixed: quoting, `PATH`, timeouts, limits.
- **The skill section and the CLI agree** on every command and code.

## Baseline

Filled in by task 0.2.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
