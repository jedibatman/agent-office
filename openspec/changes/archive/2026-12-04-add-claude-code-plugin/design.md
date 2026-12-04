# Design: Add Claude Code Plugin (M3)

## Context

M1 stores pages and holds answers until the owning session claims them; `take` claims, prints and acks, and `wait` exits once something is held without taking it. Nothing in Claude Code calls them yet. M0's decision record [`docs/decisions/0001-wake-idle-session.md`](../../../../docs/decisions/0001-wake-idle-session.md) found that all four hooks work the same in the Code tab and the terminal, that `CLAUDE_CODE_SESSION_ID` matches the hook's stdin `session_id`, that `/clear` gives a new session id, and chose the background `wait` (b) to wake an idle session (owner, 12/3/2026).

Sources: the approved design's "Delivery to Claude Code" section, the roadmap's M3 section, decision 0001, the M1 specs in `openspec/specs/`, the plain-language reference `docs/reference/it-service-cli-and-agents.md` (Claude Code delivery and hook-only rules), Claude Code's hooks and plugin docs, and `add-wake-spike`'s `session-wake` delta, which this change implements and is archived with.

## Goals / Non-Goals

- **Goals:** deliver held answers through UserPromptSubmit, PostToolUse and Stop; register sessions on SessionStart; wake an idle open session through a background `wait`; record turn state and connected waits; a plugin and skill installable from the repo.
- **Non-goals:** the unattended reopen and its runner (M4); a user-wide install or removing It's add-on (M5); moving answers across `/clear` (owner decision below); interrupted-turn detection beyond the 30-minute rule.

## Global Constraints

- Hook commands: exactly `agent-office hook session-start`, `agent-office hook user-prompt-submit`, `agent-office hook post-tool-use`, `agent-office hook stop`; `timeout` 10 (seconds) each; PostToolUse matcher `*`.
- A hook always exits 0; on error or timeout, empty stdout and one stderr line. Each socket request times out after 3 s; a hook that hasn't started writing by 6 s gives up; after writing, one ack attempt of at most 3 s.
- Delivery text: at most 9,000 characters. Claude Code caps hook context at 10,000 and moves anything larger to a file Claude isn't told to read; Stop's `reason` cap is undocumented, so the same cap applies (planner's call). A hook claims at most 8 answers.
- First line: `agent-office: <n> answer(s) arrived. Each is separate; act on each id once.`; overflow line: `More answers are held: run agent-office take.`
- Ack only after stdout is fully written and flushed; release on a write failure; release left-out answers before the write.
- A hook with a non-empty stdin `agent_id` (inside a subagent) delivers nothing.
- A turn with no hook for more than 30 minutes (`STALE_TURN_MS = 1_800_000`) reads as idle.
- Hook event names on the socket: `session_start`, `user_prompt_submit`, `post_tool_use`, `stop_delivered`, `stop_idle`.
- Session ids: M1's rule (1–128 of `[A-Za-z0-9_-]`, not starting with `-`). Folders and config dirs absolute. Folder: `CLAUDE_PROJECT_DIR`, else stdin `cwd`, else the current directory.
- Schema version 2 after this change.
- `/events` keep-alive comment every 15 s.
- Plugin name `agent-office`; marketplace name `agent-office`; plugin source `./plugin`.
- Clean room: nothing from It's source, binary or repo. The skill's wording is our own.
- No absolute local paths in code, docs, comments or commits. Commits unsigned.

## Review Focus

1. **An answer delivered twice or lost** when a hook's stdout write fails, when the ack fails after the write, or when a hook and `take` (run by a woken agent) race for the same answers. M1's claim/lease/ack fencing carries through; each case has a test.
2. **A Stop hook loop:** an agent that never starts a `wait`, or answers that keep arriving, must not block a stop forever. `stop_hook_active` true always ends the turn.
3. **A hook that hangs or fails Claude Code** when the service is down, slow or holding a lock: the 3 s request timeout, the 6 s pre-write deadline, the single 3 s ack and the exit-0 rule cover it (`hook_gives_up_before_writing_on_slow_service`).
4. **Answers swallowed by a subagent** through PostToolUse with matcher `*`: the `agent_id` rule.
5. **Wait count drift:** a dropped `/events` stream must decrement (keep-alive makes the drop visible); a service restart starts at zero and a reconnecting `wait` counts again.

## File Structure

- `crates/ao-core/src/migrations/0002_session_turns.sql`: adds `turn TEXT NOT NULL DEFAULT 'idle' CHECK (turn IN ('busy','idle'))` and `last_hook_ms INTEGER` to `sessions`.
- `crates/ao-core/src/sessions.rs`: `HookEvent`, `Turn`, `SessionStatus`, `Store::record_hook`, `Store::session_status`.
- `crates/ao-core/tests/sessions.rs`; `crates/ao-core/tests/db.rs` updated for version 2.
- `crates/agent-office/src/service/waiters.rs`: the in-memory connected-wait count.
- `crates/agent-office/src/service/agent_api.rs`: the two session routes; `/events?session=` with keep-alive.
- `crates/agent-office/src/cli/client.rs`: `Client::with_timeout`, `Client::events_for`.
- `crates/agent-office/src/cli/take.rs`: the claim–write–ack sequence as a shared function.
- `crates/agent-office/src/cli/hook.rs`: the `hook` command.
- `crates/agent-office/tests/hooks.rs`; additions to `tests/service.rs` and `tests/cli.rs`.
- `plugin/.claude-plugin/plugin.json`, `plugin/hooks/hooks.json`, `plugin/skills/agent-office/SKILL.md`, `.claude-plugin/marketplace.json`.
- `crates/agent-office/tests/plugin_files.rs`: checks the plugin files, the skill and the README.

## Decisions

### D1. Session Tracking in the Store (Group 1)

- Migration `0002` adds `turn` and `last_hook_ms` to `sessions`. M1 rows (written at publish) read `turn = 'idle'` and `last_hook_ms` NULL. The schema version becomes 2; M1's `db.rs` tests that assert version 1 and the `sessions` columns are updated (the scenario `open_creates_schema_v1` keeps its name).
- `record_hook` upserts in one transaction: on insert `first_seen_ms = last_seen_ms = now`; always sets `folder`, `config_dir`, `last_seen_ms` and `last_hook_ms`; sets `turn` per the spec's mapping (`session_start` with `source = "compact"` leaves it).
- `session_status` reads the row, the held count, and whether any `pages` row has `session_id = id`; it applies the stale-turn rule at read time. `waiting` is not stored; the service fills it in.

**Interfaces (produces):**
- `pub enum HookEvent { SessionStart, UserPromptSubmit, PostToolUse, StopDelivered, StopIdle }` with `HookEvent::parse(&str) -> Result<HookEvent, Error>` (snake_case names; anything else `InvalidData{path:"event"}`).
- `pub enum Turn { Busy, Idle }` (serde lowercase).
- `pub struct SessionStatus { pub id: SessionId, pub turn: Turn, pub last_hook_ms: Option<i64>, pub owns_pages: bool, pub held: usize }`.
- `impl Store { pub fn record_hook(&self, id: &SessionId, folder: &Path, config_dir: &Path, event: HookEvent, source: Option<&str>, now_ms: i64) -> Result<(), Error>; pub fn session_status(&self, id: &SessionId, now_ms: i64) -> Result<SessionStatus, Error> }` (`NotFound` for an unknown id; `InvalidData` for a bad id or relative path).
- `pub const STALE_TURN_MS: i64 = 1_800_000;`

### D2. Socket Routes and Connected Waits (Group 2)

- `POST /sessions/hook` body `{session, folder, config_dir, event, source?}` → 204. `GET /sessions/{id}` → `{id, turn, last_hook_ms, owns_pages, held, waiting}`. Both are new requirements in `agent-socket-api` (ADDED, so they don't touch the "Socket Routes" requirement that M2 also modifies).
- `Waiters` is an `Arc<Mutex<HashMap<String, usize>>>` in `AppState`. `/events?session=X` checks X (422 before the stream starts), increments X, and decrements in a guard dropped with the stream, removing the key at zero. The stream uses `Sse::keep_alive` with a 15 s interval so a closed client is noticed.
- **Consumes:** D1. **Produces:** the two routes; `GET /events?session=`.

### D3. Hook Command and Wait Session (Group 3)

- **Client:** `Client::with_timeout(self, Duration) -> Self` sets the per-request timeout (the hook uses 3 s; other commands keep 10 s). `Client::events_for(&self, session: &str) -> Result<Events, CliError>` opens `/events?session=`; `wait` uses it for its first subscribe and every reconnect.
- **Shared delivery in `take.rs`:**
  ```rust
  pub struct Rendered { pub bytes: Vec<u8>, pub included: Vec<AnswerId> }
  pub struct Delivered { pub taken: Vec<AnswerId>, pub ack_failed: bool }
  pub async fn claim_write_ack<W: Write + Send + 'static>(
      client: &Client, session: &str, max: usize,
      render: impl FnOnce(&[Claimed]) -> Rendered, out: W,
  ) -> Result<Delivered, CliError>
  ```
  It claims; calls `render`; releases claimed answers not in `included`; writes `bytes` with M1's `write_while_renewing` (renewing every 10 s); acks `included`; on a write failure releases `included`. `take` uses it with its JSON-lines renderer, so the cli spec's Take Command is unchanged.
- **Hook renderer:** adds answer lines in claim order while the text stays within 9,000 characters, then appends the overflow line if anything was left out; an answer whose line alone exceeds the cap is left out and named by id.
- **Hook flow:** `agent-office hook <EVENT>` (clap value enum, kebab-case) reads all stdin and parses `session_id`, `cwd`, `source`, `stop_hook_active` (default false) and `agent_id`. Everything before the write runs under `tokio::time::timeout(6 s)`; after the write, one ack attempt with a 3 s timeout. Every error or timeout before the write ends in `warn(...)` and exit 0 with nothing on stdout; after the write the output stands.
  - SessionStart: record `session_start` with `source`; read status; print context only when `owns_pages || held > 0`.
  - Any hook with `agent_id` set: record its event (Stop records `stop_idle`) and print nothing.
  - UserPromptSubmit, PostToolUse: record the event, then deliver.
  - Stop: decide per the spec, then record only the final event (`stop_idle` or `stop_delivered`).
- **Consumes:** D2 routes, M1 claim/renew/ack/release. **Produces:** the `hook` subcommand; `claim_write_ack`; `Client::with_timeout`; `Client::events_for`.

### D4. Plugin, Skill and Install (Group 4)

- `plugin/hooks/hooks.json` uses Claude Code's plugin hooks format with `{"type":"command","command":"agent-office hook <event>","timeout":10}`. The CLI must be on PATH (M1's install links it into `~/.local/bin`).
- The skill is written fresh from the M1 specs (page types and shapes from `openspec/specs/page-store/spec.md`, commands from `openspec/specs/cli/spec.md`) and the rules in the spec delta. Short main file; no text from It.
- **Install (owner decision 12/3/2026):** project scope in one test folder until M5: `claude plugin marketplace add <path to repo> --scope project`, then `claude plugin install agent-office@agent-office --scope project`, run in the test folder. M5 does the user-wide install.

### D5. Owner Decisions (12/3/2026)

- **Wake:** background `wait` (decision 0001).
- **After `/clear`:** answers held for the old id stay with it; the cleared conversation gets them only by republishing the page (M1 take-over). No adoption logic.
- **Install during M3:** project scope in one test folder; user scope at M5.
- **Stop wait nudge:** nudge once per stop (plan approval, 12/3/2026), as specified in "Stop Nudges a Background Wait".
- **Plan:** approved 12/3/2026, including archiving this change and `add-wake-spike` on the branch once review is clean.

### Settled by the Planner

- Hooks run a CLI subcommand rather than scripts, so the plugin has no runtime of its own.
- The Stop wait nudge (its existence is the owner's call above) applies only to sessions that own a page, so sessions that never use agent-office are untouched. It re-reads the status after 500 ms so a `wait` started just before the stop isn't doubled.
- SessionStart takes nothing: a resumed session gets its answers at the next prompt or tool use, where the agent can act on them. The `session-wake` "Hook Delivery Points" requirement is updated to match.
- The 3 s request timeout, the 6 s pre-write deadline, the 8-answer claim and the 9,000-character cap on Stop's `reason`.
- Turn state is recorded now for M4's guards; nothing in M3 acts on it except reporting.

## Risks / Trade-offs

- Waking when a background task ends is documented only for `-p`; it works in the Code tab today (decision 0001). If it stops, the hooks still deliver on the next message or turn.
- The Stop nudge spends one extra model turn when a session owns pages but has no wait. It runs at most once per stop because of `stop_hook_active`.
- The `agent_id` field marks a subagent per Claude Code's hooks docs; acceptance step 5.2 checks it in a real session.
- **Overlap with M2** (`feat/add-browser-ui`, in flight): it also changes `cli/take.rs`, `cli/mod.rs` (a new `CliError::Launch`), `service/agent_api.rs`, `service/mod.rs`, `tests/common/mod.rs`, `tests/cli.rs` and `tests/service.rs`. Whichever branch merges second brings `main` in with one merge commit and resolves there. In specs, M2 MODIFIES "Socket Routes"; this change only ADDS requirements to `agent-socket-api`, so the two deltas don't collide.

## Inputs for Later Milestones

1. `publish` records the shell's current folder, while hooks record `CLAUDE_PROJECT_DIR`, so a session's folder can flip between the two. M4 must pick one before it resumes a session in its folder.
2. `owns_pages` counts closed pages too, so a session that ever published is nudged on every stop with no wait connected. Revisit at M4 or M5.
3. An older CLI on `PATH` makes every hook exit 2 (block). M5's user-wide install should consider ending each hook command with `|| true`.
4. Claude Code also sets `agent_id` for `--agent` sessions and teammates, which then get no answers through hooks. Acceptance covers the Code tab's main agent only.

## Migration Plan

Migration `0002` only adds columns with defaults; M1 rows read as idle with no hook time. No data is rewritten.

**Rollback.** The upgrade is one-way: an older build refuses a version-2 database ("database schema is newer than this build"). To go back, uninstall the plugin from the test folder first (an older CLI has no `hook` command and exits 2, which Claude Code reads as "block"), stop the service, and either restore the backup made in task 5.1 with `sqlite3 agent-office.sqlite ".restore agent-office.sqlite.m2-backup"` or run, also through `sqlite3`, `ALTER TABLE sessions DROP COLUMN turn; ALTER TABLE sessions DROP COLUMN last_hook_ms; PRAGMA user_version = 1;`. Setting `user_version` alone breaks the next upgrade with "duplicate column name". The database runs in WAL mode and the service is stopped without a checkpoint, so recent writes can sit in `agent-office.sqlite-wal`: never copy the main file alone, and never copy a backup over it by hand while a `-wal` file is present, or the newer log is replayed onto it. `.backup` and `.restore` go through SQLite and handle the log. The in-flight M2 branch has only migration `0001`, so its acceptance install must run before M3's task 5.1, or M2 must carry `0002`.

## Acceptance (12/4/2026)

**Setup (5.1).** The service was stopped and the M2 database backed up with `sqlite3 ".backup"` to `agent-office.sqlite.m2-backup` (owner-only) in the service's home, then reinstalled from this branch. A test folder outside the repo got the plugin at project scope; `claude plugin list` there shows `agent-office@agent-office`, project scope, enabled.

**Hands-on check (5.2).** A Code-tab session in the test folder followed a scripted checklist (publish a `checks` page, log each answer id it acts on with how it arrived), while a tester script sent messages to its page with `agent-office answer` on cue.

| Case | Answers | How They Arrived | Result |
|---|---|---|---|
| Busy (10 × `sleep 3`) | 3 | PostToolUse | Passed |
| Idle with a background `wait`, 5 rounds | 5 | Wait woke the session; delivered by UserPromptSubmit. Send-to-hook time 0.03–0.08 s (rounds 2–5; round 1 not timed) | Passed |
| Idle with no wait | 1 | Stop hook asked once for a wait, as designed; delivered by UserPromptSubmit on the next message | Passed |
| During a subagent's tool calls (2 rounds) | 3 | Main agent only (PostToolUse, UserPromptSubmit); both subagents reported no agent-office text | Passed |

All 12 answer ids are in the log exactly once, and `agent-office answers` reports none held afterwards. `agent-office take` was never needed: hooks delivered every answer first.

Two notes from the run. The desktop app's Agent tool runs subagents in the background, so the main agent was idle rather than blocked on a tool call while each subagent worked; the property that matters (subagent hooks carry `agent_id` and get no delivery, and the main agent gets each answer once) held both times. The Stop hook also asked for a wait right after a background subagent was spawned, which is the intended behaviour for a session that owns pages.

## Open Questions

None.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| Branch 2 | 2 confirmation reviewers | 1, raised by 2 of 2: backup and restore ignored the WAL file | Backup and restore through `sqlite3 .backup`/`.restore`; Context Discovery exempts `hook` fully |
| Branch 1 | 6 independent reviewers (T3) | 1, raised by 6 of 6: schema v2 is one-way and an older CLI makes hooks exit 2, with no way back written down | Rollback paragraph, backup step in 5.1, README warnings; also UTF-16 cap, Stop wait reminder, full-claim overflow line, idle record on Stop give-up, skill wording, race test split, cli spec exemptions, later-milestone inputs |
| Impl G1–G4 | One reviewer per task group | G3: 1 (hook deadlines untested); G4: 1 (skill claimed an undefined `edited` meaning) | Deadline tests with a debug-only request delay; unknown events exit 0; skill line removed; marketplace scoped to the project. Minor fixes applied in each group |
| 2 | Same reviewer | 0 (minor: deadline split around the write, one subagent rule, stronger ack-failure test, session-wake wording) | Applied |
| 1 | Fresh plan reviewer | 8: schema-version spec and tests; SessionStart vs session-wake; tests without scenarios; hook could outrun its timeout; `claim_write_ack` lost renewals; PostToolUse inside subagents; spec collision with M2; skill test too weak | MODIFIED `service-lifecycle` for version 2; session-wake "Hook Delivery Points" updated and fallback removed; a scenario for every test; 3 s per request plus 8 s deadline with a test; new `claim_write_ack` signature; `agent_id` rule; socket changes now ADDED; skill test checks every rule. Minor: Stop order clarified, nudge re-read, keep-alive, compaction keeps the turn, `CLAUDE_PROJECT_DIR`, planner calls marked, column name, ack-failure test method, acceptance logs ids, group 4 is T2, roadmap row |
