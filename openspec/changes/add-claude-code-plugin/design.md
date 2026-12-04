# Design: Add Claude Code Plugin (M3)

## Context

M1 stores pages and holds answers until the owning session claims them; `take` claims, prints and acks, and `wait` exits once something is held without taking it. Nothing in Claude Code calls them yet. M0's decision record [`docs/decisions/0001-wake-idle-session.md`](../../../docs/decisions/0001-wake-idle-session.md) found that all four hooks work the same in the Code tab and the terminal, that `CLAUDE_CODE_SESSION_ID` matches the hook's stdin `session_id`, that `/clear` gives a new session id, and chose the background `wait` (b) to wake an idle session (owner, 12/3/2026).

Sources: the approved design's "Delivery to Claude Code" section, the roadmap's M3 section, decision 0001, the M1 specs in `openspec/specs/`, and `add-wake-spike`'s `session-wake` delta, which this change implements.

## Goals / Non-Goals

- **Goals:** deliver held answers through the four hooks; wake an idle open session through a background `wait`; record turn state and connected waits; a plugin and skill installable from the repo.
- **Non-goals:** the unattended reopen and its runner (M4); a user-wide install or removing It's add-on (M5); moving answers across `/clear` (owner decision below); interrupted-turn detection beyond the 30-minute rule.

## Global Constraints

- Hook commands: exactly `agent-office hook session-start`, `agent-office hook user-prompt-submit`, `agent-office hook post-tool-use`, `agent-office hook stop`; `timeout` 10 (seconds) each; PostToolUse matcher `*`.
- A hook always exits 0; on error, empty stdout and one stderr line. Its socket requests time out after 3 s.
- Delivery text: at most 9,000 characters (Claude Code caps hook context at 10,000 and moves anything larger to a file that Claude isn't told to read). A hook claims at most 8 answers.
- First line: `agent-office: <n> answer(s) arrived. Each is separate; act on each id once.`; overflow line: `More answers are held: run agent-office take.`
- Ack only after stdout is fully written and flushed; release on a write failure.
- A turn with no hook for 30 minutes (1,800,000 ms) reads as idle.
- Hook event names on the socket: `session_start`, `user_prompt_submit`, `post_tool_use`, `stop_delivered`, `stop_idle`.
- Session ids: M1's rule (1–128 of `[A-Za-z0-9_-]`, not starting with `-`). Folders and config dirs absolute.
- Plugin name `agent-office`; marketplace name `agent-office`; plugin source `./plugin`.
- Clean room: nothing from It's source, binary or repo. The skill's wording is our own.
- No absolute local paths in code, docs, comments or commits. Commits unsigned.

## Review Focus

1. **An answer delivered twice or lost** when a hook's stdout write fails, when the ack fails after the write, or when a hook and `take` (run by a woken agent) race for the same answers. The M1 claim/lease/ack fencing must carry through; tests cover each.
2. **A Stop hook loop:** an agent that never starts a `wait`, or answers that keep arriving, must not block a stop forever. `stop_hook_active` true always ends the turn.
3. **A hook that hangs or fails Claude Code** when the service is down, slow or holding a lock: the 3 s request timeout and exit-0 rule cover it.
4. **Oversized delivery** pushed into a file Claude never reads: the 9,000-character cap and the release of what doesn't fit.
5. **Wait count drift:** a dropped `/events` stream must decrement; a service restart starts at zero and a reconnecting `wait` counts again.

## File Structure

- `crates/ao-core/src/migrations/0002_session_turns.sql`: adds `turn TEXT NOT NULL DEFAULT 'idle' CHECK (turn IN ('busy','idle'))` and `last_hook_ms INTEGER` to `sessions`.
- `crates/ao-core/src/sessions.rs`: `Store::record_hook`, `Store::session_status`.
- `crates/ao-core/tests/sessions.rs`.
- `crates/agent-office/src/service/agent_api.rs`: the two session routes; `/events?session=`.
- `crates/agent-office/src/service/waiters.rs`: the in-memory connected-wait count.
- `crates/agent-office/src/cli/hook.rs`: the `hook` command. `crates/agent-office/src/cli/take.rs`: the claim–write–ack sequence moved into a function the hook shares.
- `crates/agent-office/tests/hooks.rs`; additions to `tests/service.rs` and `tests/cli.rs`.
- `plugin/.claude-plugin/plugin.json`, `plugin/hooks/hooks.json`, `plugin/skills/agent-office/SKILL.md`, `.claude-plugin/marketplace.json`.
- `crates/agent-office/tests/plugin_files.rs`: checks the plugin files, the skill and the README.

## Decisions

### D1. Session Tracking in the Store (Group 1)

- Migration `0002` adds `turn` and `last_hook_ms` to `sessions` (both nullable-safe for rows M1 wrote at publish: `turn` defaults to `idle`, `last_hook_ms` NULL).
- `record_hook` upserts in one transaction: on insert `first_seen_ms = last_seen_ms = now`; always sets `folder`, `config_dir`, `last_seen_ms`, `last_hook_ms` and `turn` per the event mapping in the spec.
- `session_status` reads the row, the held count and whether any page has `session = id`; it applies the 30-minute rule at read time. `waiting` is not stored; the service fills it in.

**Interfaces (produces):**
- `pub enum HookEvent { SessionStart, UserPromptSubmit, PostToolUse, StopDelivered, StopIdle }` with `HookEvent::parse(&str) -> Result<HookEvent, Error>` (snake_case names; anything else `InvalidData{path:"event"}`).
- `pub enum Turn { Busy, Idle }` (serde lowercase).
- `pub struct SessionStatus { pub id: SessionId, pub turn: Turn, pub last_hook_ms: Option<i64>, pub owns_pages: bool, pub held: usize }`.
- `impl Store { pub fn record_hook(&self, id: &SessionId, folder: &Path, config_dir: &Path, event: HookEvent, now_ms: i64) -> Result<(), Error>; pub fn session_status(&self, id: &SessionId, now_ms: i64) -> Result<SessionStatus, Error> }` (`NotFound` for an unknown id; `InvalidData` for a bad id or relative path).
- `pub const STALE_TURN_MS: i64 = 1_800_000;`

### D2. Socket Routes and Connected Waits (Group 2)

- `POST /sessions/hook` body `{session, folder, config_dir, event}` → 204. `GET /sessions/{id}` → `{id, turn, last_hook_ms, owns_pages, held, waiting}`.
- `Waiters` is an `Arc<Mutex<HashMap<String, usize>>>` in `AppState`. `/events?session=X` increments X when the stream starts and decrements in the stream's `Drop` guard, removing the key at zero. A bad `session` value gets 422 before the stream starts.
- **Consumes:** D1's `record_hook`, `session_status`. **Produces:** the two routes; `GET /events?session=`.

### D3. Hook Command (Group 3)

- `agent-office hook <EVENT>` (clap value enum, kebab-case). Reads all of stdin; parses `session_id`, `cwd`, `stop_hook_active` (default false). Uses a `Client` with a 3 s timeout. Every error path ends in `warn(...)` and exit 0 with nothing on stdout.
- **Delivery:** `take.rs` gains `pub async fn claim_write_ack(client, session, max, render: impl FnOnce(&[Value]) -> Rendered, out: &mut impl Write) -> Result<Delivered, CliError>`; `take` uses it with its JSON-lines renderer, the hook with its envelope renderer. The hook renderer adds answer lines in claim order while the text stays within 9,000 characters, then appends the overflow line if any were left out; left-out answers are released before the write; an answer whose line alone exceeds the cap is released and named by id in the overflow line.
- **Per event:** SessionStart records `session_start`, reads status, and prints context only when `owns_pages || held > 0`. UserPromptSubmit and PostToolUse record their event, then deliver. Stop follows the spec's four steps; step 3 reads `owns_pages` and `waiting` from `GET /sessions/{id}`.
- **Hook order of calls:** record the event first (so turn state is right even if delivery fails), then deliver, then (Stop only) record `stop_delivered` or `stop_idle`.
- `wait` passes `?session=` on `/events` (`Client::events_for(session)`).
- **Consumes:** D2 routes, M1 claim/ack/release. **Produces:** the `hook` subcommand; `claim_write_ack`.

### D4. Plugin, Skill and Install (Group 4)

- `plugin/hooks/hooks.json` uses Claude Code's plugin hooks format with `{"type":"command","command":"agent-office hook <event>","timeout":10}`. The CLI must be on PATH (M1's install links it into `~/.local/bin`).
- The skill is written fresh from the M1 specs (page types and shapes from `openspec/specs/page-store/spec.md`, CLI from `openspec/specs/cli/spec.md`) and the rules in the spec delta. Short main file; no copied text from It.
- **Install (owner decision 12/3/2026):** project scope in one test folder until M5: `claude plugin marketplace add <path to repo>` then `claude plugin install agent-office@agent-office --scope project`, run in the test folder. M5 does the user-wide install.

### D5. Owner Decisions (12/3/2026)

- **Wake:** background `wait` (decision 0001).
- **After `/clear`:** answers held for the old id stay with it; the cleared conversation gets them only by republishing the page (M1 take-over). No adoption logic.
- **Install during M3:** project scope in one test folder; user scope at M5.

### Settled by the Planner

- Hooks run a CLI subcommand rather than scripts, so the plugin has no runtime of its own.
- The Stop-hook wait nudge applies only to sessions that own a page, so sessions that never use agent-office are untouched.
- SessionStart takes nothing: a resumed session gets its answers at the next prompt or tool use, where the agent can act on them.
- Turn state is recorded now for M4's guards; nothing in M3 acts on it except reporting.

## Risks / Trade-offs

- Waking when a background task ends is documented only for `-p`; it works in the Code tab today (decision 0001). If it stops, the hooks still deliver on the next message or turn.
- The Stop nudge spends one extra model turn when a session owns pages but has no wait. It runs at most once per stop because of `stop_hook_active`.
- M2 (`feat/add-browser-ui`) also changes `cli/take.rs`, `service/agent_api.rs` and `tests/common/mod.rs`. Whichever branch merges second brings `main` in with one merge commit and resolves there.

## Migration Plan

Migration `0002` only adds columns with defaults; M1 rows read as idle with no hook time. No data is rewritten.

## Open Questions

None.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
