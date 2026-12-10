# Design: An Explicit Agent Host Seam in Code

## Context

The [agent-host contract](../../../docs/architecture/bindings/agent-host/README.md) is neutral, but the code that meets it for Claude Code is spread across the core crate, the wire format, the database and shared service code ([claude-code.md](../../../docs/architecture/bindings/agent-host/claude-code.md), [Where the Binding Reaches Into Core](../../../docs/architecture/bindings/agent-host/claude-code.md#where-the-binding-reaches-into-core)). Only owner notification has an explicit seam (the `Notifier` trait in `service/notify.rs`). An independent discovery pass on 12/10/2026 confirmed the listed tangles and found four more:

- orphan cleanup matches `--resume` on a process's command line;
- the runner's fallback `PATH` folders are Claude Code install locations;
- the `wait` refusal text names `claude -p`;
- `process_start_local_s`, a general `ps` helper, sits in the liveness module.

## Goals and Non-Goals

**Goals.**
- Every Claude Code term and assumption lives in `crates/agent-office/src/host/claude_code/`.
- Core and shared service code talk to the binding only through `host`.
- Wire and storage names are neutral.
- The Liveness Check never fails open.

**Non-goals.**
- A second host, or naming one.
- Changing the plugin's `hooks.json`, the `agent-office hook <event>` command or the skill.
- Making a capability optional at run time (no host lacks one today).
- Splitting a crate.

## Decisions

- **D1 One `AgentHost` trait plus a Claude Code module** (owner, 12/10/2026). The service-side host work goes behind one trait, built at service start the way `notify::notifier_from_env` builds the notifier. The CLI and installer parts are plain functions in `host` that call `host::claude_code`; they have no trait, because the CLI process only ever runs one binding. The alternatives were per-capability traits (several one-implementation trait objects, and the runner's guard order split across them) and module moves with no trait (no checked boundary).
- **D2 Full rename on the wire and in storage, with a hard cut** (owner, 12/10/2026). The owner asked for the cleanest option and said older versions and rollback don't matter, since agent-office runs only on one machine.
  - `config_dir` becomes `records_dir`: migration 0007 renames the `sessions` column, and `POST /pages` and the signal route take the new field.
  - `POST /sessions/hook` with `event` and `source` becomes `POST /signals` with `signal` and `keep_turn`.
  - Old names are refused: the old route answers 404, and an old field fails the body (`deny_unknown_fields`).
  - The special `GET /sessions/hook` route goes away, so `hook` is an ordinary session id again.
  - This reverses the round-1 recommendation to keep the names.
- **D3 Fix the liveness fail-open here, as its own task group** (owner, 12/10/2026). A missing `<records_dir>/sessions` folder returns `Liveness::NoRecords`, and the runner holds the run back with `HoldBack::NoSessionRecords` (code `no_session_records`, 30 s recheck). Evidence: `~/.claude/sessions` on the owner's Mac was created 8/26/2026 and has survived months of use and reboots, so a missing folder means a wrong or moved records folder, not "nothing open". The independent reviewer preferred a separate change; the owner chose this one.
- **D4 The binding supplies the label rule** (owner, 12/10/2026). The core default labels a session by its folder's last component, else the first 8 characters of the id. The binding's rule (a folder inside `<repo>/.claude/worktrees/<name>` is `<repo>`) is handed to the store when the store thread opens it. Labels look exactly as before.
- **D5 Neutral signal names** (owner approved with the plan, 12/10/2026).
  - `session_start` becomes `start`, `user_prompt_submit` becomes `prompt`, and `post_tool_use` becomes `step`; `stop_delivered` and `stop_idle` stay.
  - `keep_turn: true` records the signal and leaves the stored turn as it was, whatever the signal. The Claude Code binding sets it for SessionStart with `source: "compact"`.
  - The `SessionChanged` event and its rules are unchanged.
- **D6 Names in tests and logs follow D2's cut** (owner approved with the plan, 12/10/2026).
  - The debug-only test hook `AGENT_OFFICE_CLAUDE` becomes `AGENT_OFFICE_RESUME_PROGRAM`.
  - `RunnerConfig::claude_override` becomes `program_override`.
  - `HoldBack::NoClaude` (code `no_claude`) becomes `HoldBack::NoProgram` (code `no_program`).
  - Every other held-back code is unchanged.
- **D7 Shared process helpers move out of the binding, unmerged.** `service/process.rs` gets the two existing pid checks under separate names, each keeping its own semantics: the liveness one as `pid_exists_or_eperm(pid_t)` (a process this user can't signal still exists) and the runner's as `can_signal(u32)` (`pid > 1` and `kill(pid, 0)` succeeds). It also gets `process_start_time`, `parse_start_time`, `process_start_local_s` and `process_command_line(pid)`. The runner keeps running `ps` for a leftover run's command line and asks the host whether that line is a resume of the session. (Plan review round 1: merging the two pid checks would change one path.)
- **D8 What stays in the runner.**
  - Run timing, the process group, the stdio setup, the guard order, the claim and lease rules, and the run note (`NOTE`, `CUT_OFF_NOTE`, which name only `agent-office`).
  - The host builds the program, arguments and environment; the runner adds the folder, `process_group(0)` and the stdio.
- **D9 `launchd.rs` stays the platform binding and keeps its install order.** It calls `host::write_integration(home)` before the plist and bootstrap, then `host::refresh_integration(path_var)` only after the service has started and only if the write succeeded, and `host::remove_integration_leftovers(home)` on uninstall, instead of `plugin_install`. The warning texts are unchanged and now come from the binding. (Plan review round 1: one combined call would reorder install.)
- **D10 Help and doc text.** Clap help that names the host (`--session`, `wait --timeout`, the `hook` command's about line) takes its text from constants in `host::claude_code`, so `--help` output is unchanged. Comments in core and shared code are reworded in neutral terms; that changes no behaviour.

## Global Constraints

Exact values carried from today's code, which must not change unless a decision above says so:

- **Run flags.** `RUN_FLAGS` = `--print --permission-mode dontAsk --allowedTools Bash(agent-office:*)`, after `--resume <id>`.
- **Run environment.** `CLAUDE_CONFIG_DIR` is set only when the records folder isn't `<home>/.claude`, and is removed otherwise. `PATH` is the session's, else the fallback folders (`<home>/.local/bin`, `/opt/homebrew/bin`, `/usr/local/bin`) then `/usr/bin:/bin:/usr/sbin:/sbin`.
- **Delivery text.** `MAX_TEXT_UNITS` = 9,000 UTF-16 units, and `MAX_ANSWERS` = 8. The delivery text is byte-identical to today's for the same claims.
- **Runner timing.** `BLOCKED_RECHECK` = 30 s, `TIMING_RECHECK` = 5 s, and `QUIET_MS` = 20,000.
- **Liveness limits.** `MAX_SESSION_FILE` = 64 KiB, the reread after 50 ms, and the start-time tolerance of 2 s on 15-minute steps within 26 h.
- **Hook timing.** The hook timeouts are 3 s per request, 6 s before writing and 3 s for the ack. `STALE_TURN_MS` = 1,800,000 and `TURN_REFRESH_MS` = 300,000.
- **Store limits.** `MAX_PATH_ENV_BYTES` = 16 KiB, the label is at most 64 characters, and the id fallback is the first 8 characters.
- **Schema.** `SCHEMA_VERSION` becomes 7. Migration 0007 is plain (`rebuild: false`): `ALTER TABLE sessions RENAME COLUMN config_dir TO records_dir;`.
- **Held-back codes.** `settle`, `gap`, `slots`, `not_opened`, `no_folder`, `no_program`, `live`, `live_unknown_file`, `no_session_records`, `no_transcript`, `quiet`, `store_error` and `shutting_down`.
- **Seam gate.** No `.rs` file under `crates/ao-core/src` or `crates/agent-office/src` outside `src/host/` names Claude Code (`claude`, case-insensitive). Inside `src/host/`, `host/mod.rs` names Claude Code only through `claude_code::` paths and `ClaudeCode`; `seam.rs` checks that too.

## Interfaces

### Group 1: Host Module and Service Seam

Consumes: nothing new. Produces:

```rust
// crates/agent-office/src/host/mod.rs
pub mod claude_code;

/// What the liveness check found. `NoRecords` is added in Group 5.
pub enum Liveness { Closed, Open, OpenUnknownRecord }

pub trait AgentHost: Send + Sync + 'static {
    /// The resume program on `path_env`, then the binding's fallback folders.
    fn find_program(&self, path_env: Option<&str>, home: Option<&Path>) -> Option<PathBuf>;
    /// Blocking: reads files, may sleep 50 ms and run `ps`.
    fn liveness(&self, records_dir: &Path, session: &SessionId) -> Liveness;
    /// How long since the session's record last changed; None when none exists.
    fn quiet_age_ms(&self, records_dir: &Path, session: &SessionId, now: SystemTime) -> Option<i64>;
    /// Program, args, PATH and host env for a headless resume of `run`.
    fn resume_command(&self, program: &Path, run: &RunCandidate, home: Option<&Path>) -> tokio::process::Command;
    /// Whether a process command line is a resume of `session`.
    fn is_resume_command(&self, command_line: &str, session: &SessionId) -> bool;
    /// Delivery text for a run's input, and the answers it shows.
    fn delivery_text(&self, claimed: &[Claimed]) -> (String, Vec<AnswerId>);
    // Group 3 adds: fn label_rule(&self) -> ao_core::sessions::LabelRule;
}

pub fn default_host() -> Arc<dyn AgentHost>; // ClaudeCode
```

- `Liveness::Closed` and `NotLive` are the same verdict. `Open` maps to `HoldBack::Live` and `OpenUnknownRecord` to `HoldBack::LiveUnknownFile`. `NoRecords` is added in Group 5; until then the binding returns `Closed` for a missing folder.
- `service/process.rs` gets `pid_exists_or_eperm(pid_t) -> bool`, `can_signal(u32) -> bool`, `process_start_time(pid_t) -> Option<String>`, `parse_start_time(&str) -> Option<i64>`, `process_start_local_s(pid_t) -> Option<i64>` and `process_command_line(u32) -> Option<String>` (D7).
- The new signatures: `runner::spawn(store, bus, config, host: Arc<dyn AgentHost>)`, `store_thread::start(db, hooks_enabled, orphan_grace, host)` and `runner::end_orphan_runs(store, grace, host: &dyn AgentHost)`.

### Group 2: CLI and Installer Through `host`

Consumes Group 1. Produces:

```rust
// crates/agent-office/src/host/mod.rs (forwarding to claude_code)
pub use claude_code::hook::HookArgs;
pub fn session_from_env() -> Option<String>;
pub fn records_dir() -> Result<PathBuf, CliError>;
pub fn unattended() -> bool;
pub const UNATTENDED_DETAIL: &str;      // the wait refusal text, unchanged
pub const SESSION_HELP: &str;           // `--session` help, unchanged
pub const WAIT_TIMEOUT_HELP: &str;      // `wait --timeout` help, unchanged
pub const HOOK_ABOUT: &str;             // `hook` command about text, unchanged (added in group 2)
pub fn run_integration_hook(args: HookArgs) -> ExitCode;
pub fn write_integration(home: &Path) -> Result<(), String>;        // Err holds today's warning
pub fn refresh_integration(path_var: Option<&OsStr>) -> Vec<String>; // today's warnings
pub fn remove_integration_leftovers(home: &Path) -> io::Result<Vec<PathBuf>>;
```

- `cli/hook.rs` moves to `host/claude_code/hook.rs`, and `plugin_install.rs` moves to `host/claude_code/plugin.rs`.
- `AgentCommand::Hook` keeps its clap shape and calls `host::run_integration_hook`.

### Group 3: Neutral Core

Consumes nothing from Groups 1 and 2. Produces (ao-core):

```rust
string_enum!(Signal, "signal" { Start => "start", Prompt => "prompt", Step => "step",
                                 StopDelivered => "stop_delivered", StopIdle => "stop_idle" });
pub type LabelRule = Box<dyn Fn(&str) -> Option<String> + Send>;
impl Store {
    pub fn record_signal(&self, id: &SessionId, folder: &Path, records_dir: &Path,
                         signal: Signal, keep_turn: bool, path: Option<&str>, now_ms: i64) -> Result<(), Error>;
    pub fn set_label_rule(&mut self, rule: LabelRule);
}
pub fn session_label(folder: &str, id: &SessionId, rule: Option<&LabelRule>) -> String;
```

- Until Group 4, the parameter is still named `config_dir`, and the service maps `HookRequest.event` and `source` to `Signal` and `keep_turn` through `host::signal_from_hook(event, source) -> Result<(Signal, bool), Error>`, which refuses an unknown event with `InvalidData{path:"event"}`. Group 4 removes it.
- `AgentHost` gains `fn label_rule(&self) -> LabelRule`; `ClaudeCode::label_rule()` returns the worktree rule. A label from the rule is cut to 64 characters like any other.

### Group 4: Rename and Hard Cut

Consumes Group 3. Produces:

- **Migration.** `0007_records_dir.sql`, giving `SCHEMA_VERSION` 7.
- **Signal route.** `POST /signals` with body `{session, folder, records_dir, signal, keep_turn?, path?}` (deny unknown fields), replying 204.
- **Publish.** `POST /pages` takes `records_dir`.
- **Rust names.** `PublishInput.records_dir`, `RunCandidate.records_dir`, and `record_signal(.., records_dir, ..)`.
- **Old route.** `POST /sessions/hook` answers 404 (no route).

### Group 5: Liveness Fails Closed

Consumes Groups 1 and 4. Produces `Liveness::NoRecords`, and `HoldBack::NoSessionRecords` with code `no_session_records` and `BLOCKED_RECHECK`.

### Group 6: Docs

Consumes everything above. Produces the binding page statuses, the README sections, and the storage, runtime and flows pages, plus the `add-self-update` note.

## Review Focus

- **Byte-identical delivery text and run argv and environment.** `hooks.rs` and `runner.rs` assert the exact text and argv.
- **Turn and event rules.** `keep_turn` keeps the turn exactly as `compact` did, and the `SessionChanged` rules are untouched.
- **The migration.** It renames without losing rows, and a database at version 6 opens and migrates on the first start.
- **Ordering at start.** The host exists before the store thread starts, and orphan cleanup uses it.
- **Seam gate holes.** No Claude Code term survives in core or shared code; check with the grep in the acceptance section.
- **The fail-closed path.** It holds and rechecks but never starts a run, and the runner and e2e setups create an empty `sessions/` folder.
- **Test strength.** The fake host in the runner unit test proves the runner obeys the trait's verdicts.

## Assumptions

- `rusqlite`'s bundled SQLite supports `RENAME COLUMN` (3.25 or later).
- The plugin's `hooks.json` keeps calling `agent-office hook <event>`, so the plugin needs no change.
- Upgrading means running `service install`, which restarts the service with the same binary the hooks then run.
- No browser code reads `config_dir` or the hook route.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| Discovery | Independent Plan agent, 12/10/2026 | Four more tangles; `process_start_local_s` is shared; the tests constrain the import paths | Folded into D6–D9 and the groups |
| Plan 1 | Fresh general-purpose reviewer, 12/10/2026 | M1 two pid checks differ; M2 one install call would reorder install; M3 the seam gate couldn't pass; M4 Group 1 trait named later types; M5 the fail-closed setup named the wrong files and skipped e2e; M6 missing plugin delta, docs and migration recheck; 12 minor | D7, D9, D10 and the seam gate revised; Group 1 interface trimmed; claude-code-plugin and owner-status deltas added; tasks rewritten |
| Plan 1 confirmation | Same reviewer, 12/10/2026 | None; all 6 material and 12 minor findings confirmed fixed. Note: copy the help texts into `help_text_is_unchanged` literally before Group 2 | No further material findings |
| Owner | Plan page v1, 12/10/2026 | Approved; all six decision picks as recommended | None |
| Implementation | Group 1–6 task reviews (one fresh reviewer per group, T0–T3 per group) | None in any group | Minor findings fixed in fe03a1f, 46bb900, 46f700d, 271cfc1 or moved into later tasks (dd6af73, a8ba5af, 47b8b49, 15953ba) |
| Branch review, T3 | 6 independent reviewers + coordinator verification | 1, raised by 3 of 6: concepts.md rule 11 still described the closed fail-open | Minors: development.md table, claude-code.md take.rs sentence, design/task link to the binding section, add-self-update D4 wording, browser_api.rs comment, seam-scope wording, browser-api spec term, PR body mixed-version wording. All repo fixes in 16187bc; the PR body is outside the repo |
| Verify | openspec-verify-change | None | 29/30 tasks (7.4 at push), 21/21 requirements, 1 removal and 3 renames verified, no warnings |
