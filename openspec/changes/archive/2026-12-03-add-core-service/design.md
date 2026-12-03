# Design: Add Core Service (M1)

## Context

See `proposal.md` for why. Sources: the approved design `docs/specs/2026-12-03-agent-office-design.md`, background in `docs/reference/`, and data shapes from the owner's it-pages skill `examples/*.json`. This design carries M1 of the reviewed build plan (converted to OpenSpec on 12/3/2026) without changing any decision.

**Architecture.** A single Rust binary is both the CLI and a per-user launchd service. The service keeps everything in one in-process SQLite database and is the only writer. After each change it sends an event, and those events drive real-time browser updates and agent waits. Agents and hooks reach it over an owner-only Unix socket, and the browser reaches it on loopback TCP.

**Tech stack.**
- **Service:** Rust (stable, edition 2024) with tokio, axum 0.8, rusqlite (bundled), serde/serde_json, clap 4, ulid, time, tracing, fs4 (file locks) and subtle (constant-time compare).
- **Browser UI (M2, not this change):** TypeScript with Preact and Vite, plus DOMPurify for sanitising reports.

## Goals / Non-Goals

**Goals:**
- M1 in full: schema, state machine, events, socket API, CLI and launchd, so M2–M4 add features without changing M1's core.
- Every state transition covered by tests.

**Non-Goals:**
- The browser UI, pairing and the browser API (M2). The schema for `browser_sessions` and `pair_codes` is created now; nothing uses it yet.
- The Claude Code plugin and wake mechanism (M3, after M0).
- The unattended runner, Stop and notifications (M4). The `runs` table, the confirmation columns and the claim filter are built now.

## Global Constraints

- **Clean room.** Follow `CLAUDE.md`. Never open It's source code, binary or repository.
- **Network.**
  - Loopback only: `127.0.0.1`.
  - Port 4790 by default, overridden by `AGENT_OFFICE_PORT`. `0` means any free port.
  - The service writes the port it actually bound to `<home>/service.json` (mode 0600).
  - Never use ports 4700–4741.
- **Paths.**
  - Home: `~/Library/Application Support/agent-office/` (mode 0700), overridden by `AGENT_OFFICE_HOME`. Every test uses a temporary home and port 0.
  - Logs: `~/Library/Logs/agent-office/`.
  - Installed binary: `<home>/bin/agent-office`.
  - launchd label: `local.agent-office`.
- **Single writer.**
  - Only one service runs per home. It holds an exclusive lock on `<home>/service.lock` for its whole life.
  - It owns the only SQLite connection: WAL mode, `busy_timeout` of 5000 ms. All store calls run on one dedicated thread.
  - `/ping` and `/healthz` never touch the store.
- **No polling.** Browsers, `wait` and hooks are woken by events.
- **Limits.**

  | Item | Limit |
  |---|---|
  | Page data | 512 KiB |
  | Page state | 512 KiB |
  | JSON depth | 32 |
  | JSON nodes | 20,000 |
  | Title | 200 characters |
  | Answer data | 32 KiB |
  | Typed message | 4,000 characters |
  | Versions kept per page | 10 |
  | Claim lease | 30 s |
  | Lease sweep interval | 5 s |
  | Taken and set-aside answers kept | 7 days |

  Timings can be overridden by `AGENT_OFFICE_SWEEP_MS`, `AGENT_OFFICE_PING_TIMEOUT_MS` and `AGENT_OFFICE_RECONNECT_MS`, read in every build and intended for tests. `AGENT_OFFICE_LEASE_MS` is reserved and not yet read (D5). (Corrected in the T3 review, 12/3/2026.)
- **Times.** Stored as integer milliseconds, UTC. `made_at` is always set by the service.
- **Logs.** Ids and error codes only. Never titles, data, or serde error text, which can echo values.
- **Rendering.** Agent strings always render as text, never as markup. Links and images allow only http, https and mailto. In M1 the service enforces the scheme rule on data (D2, Link Schemes); rendering, including Markdown links in `summary`, is M2's.
- **Socket authentication.**
  - The socket file is mode 0600, inside the 0700 home.
  - The service checks that the peer has the same user id (`getpeereid`).
  - It also checks a per-start token in `<home>/socket-token` (0600, written to a temp file and renamed), compared in constant time.
  - The token is rewritten on every start. It is not a long-lived secret, so it is not stored in the Keychain. Signed off by the owner 12/3/2026 (D5).
  - Nothing secret ever appears on a command line.
- **Git.** Commits are never signed. No absolute local paths in commits, docs or comments.

## Review Focus

1. **The service crashes or the Mac stalls while an answer is claimed.** The lease expires and the answer is held again. A late ack from the old claimer is refused, so the answer is never taken twice or lost. Tasks 3 and 5.
2. **Several hooks of one session take answers at the same moment.** Each answer is delivered exactly once. Task 5, a process-level concurrency test.
3. **An agent publishes huge, deeply nested, invalid or wrongly shaped data.** It gets `TooLarge{what}` for a size, depth or node limit, or `InvalidData` with a path for a shape error. Nothing is partly written. Task 2.
4. **The Mac is heavily loaded.** `status` says "running (slow)", never "not running", while the service holds its lock. `/healthz` answers while the store is busy. Tasks 5 and 7.
5. **A deep `AGENT_OFFICE_HOME` makes the socket path longer than macOS allows (103 bytes plus the terminator).** The service fails with an error that names the limit. Task 5.

## File Structure

```
Cargo.toml, rust-toolchain.toml        workspace: crates/ao-core, crates/agent-office
crates/ao-core/src/model.rs            ids, PageType, AnswerKind, AnswerStatus, views
crates/ao-core/src/db.rs               open(), pragmas, migration runner (PRAGMA user_version)
crates/ao-core/src/migrations/0001_init.sql
crates/ao-core/src/shapes.rs           per-type serde structs and validation (it-pages shapes)
crates/ao-core/src/pages.rs            publish, page, pages, patch_state (snapshot added in Task 4)
crates/ao-core/src/answers.rs          submit, claim, renew, ack, release, set_aside, expire_leases, held_summary, prune
crates/ao-core/src/events.rs           Event, Envelope, EventBus
crates/ao-core/src/store.rs            Store (connection; Task 2), plus the bus and post-commit event dispatch (Task 4)
crates/ao-core/src/error.rs            Error enum with stable codes
crates/agent-office/src/main.rs        clap entry
crates/agent-office/src/paths.rs       home, socket path check, service.json
crates/agent-office/src/service/{mod.rs,lock.rs,auth.rs,agent_api.rs,store_thread.rs}
crates/agent-office/src/cli/{mod.rs,client.rs,publish.rs,state.rs,answer.rs,take.rs,wait.rs,service.rs}
crates/agent-office/src/launchd.rs
crates/agent-office/tests/*.rs
```

## Decisions

### D1. Model, Errors and Schema (Task 1)

**Interfaces (produces):**

```rust
pub struct PageId(pub String);       // [a-z0-9-]{1,64}
pub struct AnswerId(pub ulid::Ulid);
pub struct SessionId(pub String);    // [A-Za-z0-9_-]{1,128}, not starting with '-' (T3 review)
pub struct ClaimToken(pub String);   // 128-bit random, lowercase hex
pub enum PageType { Options, Decisions, Plan, Draft, Checks, Work, Report }
pub enum AnswerKind { Answer, Message, Comment }
pub enum AnswerStatus { Held, Claimed, Taken, SetAside }
pub enum Error { NotFound, Exists, TooLarge{what}, InvalidData{path}, StaleVersion{current}, RevisionMismatch{current},
                 ClientIdReused, VersionGone, LeaseLost, BadTransition{from, op}, RunOpen, SocketPathTooLong{len, max}, AlreadyRunning, Io(..), Db(..) }
pub fn open(path: &Path) -> Result<rusqlite::Connection, Error>;

// Read-side views (model.rs). Claim tokens never appear in a view.
pub struct PageSummary { pub id: PageId, pub page_type: PageType, pub title: String, pub session: SessionId,
                         pub version: u32, pub revision: u64, pub closed: bool, pub created_ms: i64 }
pub struct PageView { pub id: PageId, pub page_type: PageType, pub title: String, pub session: SessionId,
                      pub version: u32, pub data: Value, pub state: Value, pub revision: u64, pub created_ms: i64,
                      pub unattended_requested_version: Option<u32>, pub confirmed_version: Option<u32>
                      /* boot: ulid::Ulid, seq: u64 are added in Task 4 (D4) */ }
pub struct AnswerView { pub id: AnswerId, pub page: PageId, pub version: u32, pub kind: AnswerKind, pub data: Value,
                        pub anchor: Option<Value>, pub made_ms: i64, pub made_by_person: bool, pub status: AnswerStatus,
                        pub taken_ms: Option<i64>, pub set_aside_ms: Option<i64>, pub set_aside_reason: Option<String> }
pub struct HeldSummary { pub count: usize, pub pages: Vec<PageId> }
pub struct Snapshot { pub boot: ulid::Ulid, pub seq: u64, pub pages: Vec<PageSummary> }   // filled by Store::snapshot (Task 4)
```

`TooLarge{what}` names the limit: `what` is `"bytes"`, `"chars"`, `"depth"` or `"nodes"`. `"chars"` is for the character limits on answer text (D3). `RunOpen` (code `run_open`) refuses a take-over while the owning session has an open run (D2; owner decision 12/3/2026). `InvalidData{path}` is for shape errors only.

**Wire format.** JSON on the socket and in CLI output uses snake_case field names.

Every `Error` maps to a fixed lowercase code string. Migrations are embedded with `include_str!` and applied in order; the migration runner uses `PRAGMA user_version`.

**Schema (decided now, so M2 and M4 need no migration; M3 adds a sessions route and may add turn tracking):**

- **`pages`:** id, type, title, session_id, current_version, created_ms, unattended_requested_version (nullable), confirmed_version (nullable), confirmed_ms (nullable), last_stop_ms (nullable).
- **`page_versions`:** page_id, version, data_json, created_ms.
- **`page_state`:** page_id, state_json, revision.
- **`answers`:** id, seq (INTEGER PRIMARY KEY AUTOINCREMENT, the delivery order), page_id, version, kind, client_id, data_json, anchor_json (nullable, comments only), made_ms, made_by_person, status, claim_token (nullable), lease_until_ms (nullable), taken_ms (nullable), set_aside_ms (nullable), set_aside_reason (nullable). UNIQUE(id), UNIQUE(page_id, client_id).
- **`sessions`:** id, folder, config_dir, first_seen_ms, last_seen_ms.
- **`runs`:** id, session_id, started_ms, ended_ms (nullable), exit_code (nullable), outcome (nullable), answer_ids_json.
- **`browser_sessions`:** token_hash, created_ms, last_seen_ms. Used by M2.
- **`pair_codes`:** code_hash, expires_ms, used_ms (nullable). Used by M2.

Answers reference a page and a version number, with no foreign key to `page_versions`. Pruning old versions therefore never deletes answers.

### D2. Pages, Shapes and State (Task 2)

**Interfaces:**
- Consumes: Task 1.
- Produces:

```rust
pub struct PublishInput { pub id: PageId, pub page_type: PageType, pub title: String, pub data: Value, pub state: Option<Value>,
                          pub create_only: bool, pub unattended_requested: bool, pub session: SessionId, pub folder: PathBuf, pub config_dir: PathBuf }
pub struct Published { pub id: PageId, pub version: u32, pub took_over_from: Option<SessionId> }
impl Store {
  pub fn open(path: &Path) -> Result<Store, Error>;               // db::open plus the store
  pub fn publish(&self, input: PublishInput) -> Result<Published, Error>;
  pub fn page(&self, id: &PageId) -> Result<PageView, Error>;            // boot, seq at read time added in Task 4
  pub fn pages(&self) -> Result<Vec<PageSummary>, Error>;
  pub fn patch_state(&self, id: &PageId, patch: Value, if_revision: Option<u64>) -> Result<u64, Error>;
}
```

Task 2 creates `store.rs` holding the connection only; there is no event bus yet (Task 4 adds it).

**Version data and live state are split by type.** Version data is what the agent publishes. State changes without a new version.

**Mapping from it-pages.**
- The service owns `pattern` (the page type), `title` (the page title) and `version` (a number), so those three are dropped from the data.
- `action` and the `content` fingerprint are dropped. Answers carry a kind, and versions are numeric.
- Every other it-pages field is kept, as listed below.
- Common data fields, all optional: `summary` (light Markdown, drawn by the UI and never as HTML), `item {name, url}`, `expires` (YYYY-MM-DD) and `submitLabel`.

| Type | Version data (published) | State (patched live) |
|---|---|---|
| options | questions[] {id, title, why?, optional?, other? (default true), options[] {id, name, summary?, pros?[], cons?[], cost?, recommended?}}, allowNote? (default true) | status, result, closed, updated |
| decisions | asks[] {id, name, url?, kind?, change, reason?, risk?, choices?[] (default Approve, Reject, Defer)}, allowPartial?, notePlaceholder?, emptyText? | status, result, closed, updated |
| plan | sections[] {heading, body, questions?[] (question ids)}, questions[] (as in options) | status, result, closed, updated |
| draft | drafts[] {id, target, name, url?, text, limit?, editable?, markdown?, why?}, questions?[] (as in options) | status, result, closed, updated |
| checks | (common fields only) | status, updated, order[], steps{id: {name, state ∈ pending, running, pass, fail or skipped, detail?, url?}} |
| work | doneDays? (default 14), staleHours? (default 48) | items{key: {name, url?, repo?, stage, pr? {name, url}, waitingOn?, next?, pageUrl?, updated}} |
| report | format ∈ markdown or html, body | status, closed |

`result` is `{heading, text, rows[{name, url?, outcome, note?}]}`. Ids must be non-empty and unique within their list. Map keys (`steps`, `items`) must be non-empty. A plan section's question ids must name questions on the same page. Unknown fields are rejected, and an array never stands in for an object.

**Error paths.** `InvalidData{path}` names the field, never its value: `questions[0].options`, `asks[1].url`. Keys of `steps` and `items` are bracketed and quoted, `items["a.b"].url`, so a key is never read as a field. An error at the top names `data` or `state`.

**Defaults.** Data is stored as published. Defaults (`other` true, `allowNote` true, `choices` Approve, Reject, Defer, `doneDays` 14, `staleHours` 48) are applied in validation and in the UI, not written into the stored data.

**Link schemes.** Any `url` or `pageUrl` field, in version data or in state, whose scheme isn't http, https or mailto is refused with `InvalidData{path}`. The link must start with the scheme (any case) and a colon, so relative links and leading spaces are refused. Rendering rules, including Markdown links in `summary`, belong to M2.

**Limits.** Data or state over 512 KiB, deeper than 32, or with more than 20,000 nodes is refused with `TooLarge{what: "bytes" | "depth" | "nodes"}`.

**Fixtures.** Adapted copies of the owner's it-pages examples, stored in `crates/ao-core/tests/fixtures/`, one file per page type (including a report example, e.g. `options.json`, `report.json`), each laid out as `{type, title, data, state}` where `state` is optional.

**Rules:**
- `state` seeds the state only when the page is created. The state revision starts at 1. On a republish, `state` is still validated, then ignored.
- An explicit `null` in a defaulted state field (`closed`, `order`, `steps`, `items`) reads as its default, the same as leaving it out.
- For the question types (options, decisions, plan, draft and report), a new version clears `status`, `result` and `closed` in the same transaction, so the new round is open and shows up in Waiting on You. A republish that clears state bumps the revision; if none of the three was set, the revision stays.
- For checks and work, publishing never touches state.
- With `create_only`, publishing a page that already exists returns `Exists`. This replaces it-pages' conflict answer.
- Republishing an existing page under a different type is refused with `InvalidData{path:"type"}`; nothing changes.
- A title over 200 characters is refused with `InvalidData{path:"title"}`.
- `unattended_requested` sets `unattended_requested_version` to the published version. A publish that doesn't ask again keeps the earlier value.
- Publishing from a different session takes the page over, and `took_over_from` is set. Answers belong to a session through their page. Take-over repoints held answers at once: they belong to the new session from the same transaction. Answers the old session has already claimed stay its claims, and its ack with the claim token stays valid, until they are acked or their lease expires; an expired one returns to Held under the new session. This keeps every answer used once (decided 12/3/2026). (Task 4 adds an `AnswerChanged` event per held answer repointed at take-over.)
- **Owner decision 12/3/2026:** a publish from a different session is refused with `RunOpen` while the page's owning session has an open run (`runs.ended_ms` is null). It is checked in the publish transaction before the take-over update, so nothing changes. The owner may still republish during its own run.
- State patches are JSON merge patches. `null` deletes a key and arrays are replaced whole. The result must still match that type's state shape.
- A patch with an `if_revision` that is not current fails with `RevisionMismatch{current}`.

**Implementation approach:** each method runs in one transaction. Validate depth and node count before parsing into the typed shape. The session row is inserted or updated on publish.

**Settled during implementation (T3 review, 12/3/2026):**
- **Session ids.** `SessionId::parse` accepts only 1 to 128 characters of `[A-Za-z0-9_-]`, not starting with `-`; anything else is `InvalidData{path:"session"}`. `publish`, `claim`, `held_count` and `held_summary` all check it, so the three socket routes that take a session agree. M4 passes the id to `claude --resume`, so nothing that could read as an option or break a line gets in. Claude Code's ids (UUIDs) pass.
- **Depth before parsing.** `shapes::check_text_depth` scans raw JSON text for array and object nesting (skipping string contents and escapes) before any parser runs, so input nested past serde's own 128-level limit gets `TooLarge{what:"depth"}` instead of a parse error. The service runs it on every request body and the CLI on `--data`, `--state`, `--patch` and `--anchor` input (D5, D6).
- **Folders.** `folder` and `config_dir` must be absolute (and UTF-8), else `InvalidData{path:"folder" | "config_dir"}`; an empty path counts as relative. M4 resumes the session in the recorded folder.

### D3. Answers and Their State Machine (Task 3)

**Answer payloads** are validated per type:

| Type | Payload |
|---|---|
| options | `{answers{questionId: optionId}, other?{questionId: text}, note?}` |
| decisions | `{decisions{askId: {choice, note?}}}` |
| plan | `{answers, other?, verdict ∈ approve or changes, note?}` |
| draft | `{answers?, other?, drafts{draftId: {verdict ∈ approve, change or skip, edited, text?, note?}}}` |

`Message` carries `{text}`, up to 4,000 characters. `Comment` carries `{text}`, also up to 4,000 characters, and needs an anchor `{start, end, quote}`: character offsets into the report's text content, plus the quoted text, at most 500 characters. An `Answer`-kind submit to a checks, work or report page is refused with `InvalidData{path:"kind"}`. A `Comment`-kind submit to anything but a report page is refused with `InvalidData{path:"kind"}`. A `Message` is accepted on any page type.

**Answer checks against the current version** (all `InvalidData{path}`):
- question, ask and draft ids in the payload exist in the answered version;
- a decision's `choice` is one of the ask's `choices` (default Approve, Reject, Defer);
- `other` text is allowed only for a question whose `other` isn't false;
- a `note` on an options page is allowed only when the page's `allowNote` isn't false, else `InvalidData{path:"note"}` (owner decision 12/3/2026);
- non-optional questions (and, on decisions pages, every ask) must be answered unless the page sets `allowPartial`.

**Transitions.** Any cell not listed returns `BadTransition`.

| From \ Operation | claim | renew(token) | ack(token) | release(token) | set_aside | lease expires |
|---|---|---|---|---|---|---|
| Held | → Claimed with a new token | LeaseLost | LeaseLost | LeaseLost | → SetAside | stays Held |
| Claimed (token matches) | not claimable | lease extended | → Taken | → Held | → SetAside | → Held, token cleared |
| Claimed (token differs) | not claimable | LeaseLost | LeaseLost | LeaseLost | → SetAside | → Held |
| Taken | not claimable | LeaseLost | no change (idempotent) with the token that took it; any other token LeaseLost | LeaseLost | BadTransition | stays Taken |
| SetAside | not claimable | LeaseLost | LeaseLost | LeaseLost | no change (idempotent) | stays SetAside |

**SetAside is final.**

**Take-over (from D2).** Take-over repoints held answers at once: they belong to the new session from the same transaction. Answers the old session has already claimed stay its claims, and its ack with the claim token stays valid, until they are acked or their lease expires; an expired one returns to Held under the new session. This keeps every answer used once (decided 12/3/2026). A claim by the new session never returns an answer still claimed by the old one.

**Submit rules, checked in this order:**
1. A `(page, client_id)` that already exists with identical kind, version, data and anchor returns the existing id. If any of those differ, it returns `ClientIdReused`.
2. Size limits: 32 KiB of data, and 4,000 characters of text for a message or comment, and 500 characters of anchor quote. Over 32 KiB gets `TooLarge{what:"bytes"}`; text or quote over its character limit gets `TooLarge{what:"chars"}`.
3. Version: an `Answer` must match the current version, or it gets `StaleVersion{current}`. A `Message` or `Comment` is accepted against any version that still exists, and keeps that version. If that version has been pruned, it gets `VersionGone`.
4. Payload: the data must match the type's answer payload shape, or it gets `InvalidData{path}`.
5. `made_ms` is set by the service.

Dedupe runs before the stale check (Review Record, round 1), so a resubmit after a republish still returns the same id.

**Interfaces:**
- Consumes: Task 2.
- Produces:

```rust
pub struct SubmitInput { pub page: PageId, pub version: u32, pub kind: AnswerKind, pub client_id: String, pub data: Value,
                         pub anchor: Option<Value>, pub made_by_person: bool }
pub struct Claimed { pub id: AnswerId, pub token: ClaimToken, pub page: PageId, pub version: u32, pub kind: AnswerKind,
                     pub data: Value, pub anchor: Option<Value>, pub made_ms: i64, pub made_by_person: bool }
impl Store {
  pub fn submit_answer(&self, input: SubmitInput) -> Result<AnswerId, Error>;
  pub fn claim(&self, session: &SessionId, max: usize, now_ms: i64) -> Result<Vec<Claimed>, Error>; // ordered by seq; filtered while an unattended run is open (below)
  // Batch calls apply each item on its own; one failure never rolls back the others.
  pub fn renew(&self, items: &[(AnswerId, ClaimToken)], now_ms: i64) -> Result<Vec<(AnswerId, Result<(), Error>)>, Error>;
  pub fn ack(&self, items: &[(AnswerId, ClaimToken)]) -> Result<Vec<(AnswerId, Result<(), Error>)>, Error>; // stamps taken_ms from the store clock
  pub fn release(&self, items: &[(AnswerId, ClaimToken)]) -> Result<Vec<(AnswerId, Result<(), Error>)>, Error>;
  pub fn set_aside(&self, ids: &[AnswerId], reason: &str, now_ms: i64) -> Result<Vec<(AnswerId, Result<(), Error>)>, Error>;
  pub fn expire_leases(&self, now_ms: i64) -> Result<usize, Error>;
  pub fn held_count(&self, session: &SessionId) -> Result<usize, Error>;   // Held only
  pub fn held_summary(&self, session: &SessionId) -> Result<HeldSummary, Error>; // Held only: count plus page ids
  pub fn answers_for_page(&self, page: &PageId) -> Result<Vec<AnswerView>, Error>;
  pub fn waiting_on_you(&self) -> Result<Vec<PageSummary>, Error>;
  pub fn prune(&self, now_ms: i64) -> Result<usize, Error>;               // Taken/SetAside older than 7 days, except below
}
```

`Store::close_open_runs(now_ms) -> Result<usize, Error>` is also produced here (see the unattended filter below), along with:

```rust
pub const LEASE_MS: i64 = 30_000;                       // claim lease
pub const KEEP_FINISHED_MS: i64 = 7 * 24 * 60 * 60 * 1_000; // Taken/SetAside retention
pub const MAX_CLIENT_ID_BYTES: usize = 128;
pub type BatchResult = Vec<(AnswerId, Result<(), Error>)>; // what renew, ack, release and set_aside return
```

**Settled during implementation (Task 3, reviewed 12/3/2026):**
- Re-ack: a Taken answer acked again succeeds, with no change, only with the token that took it; the token is kept on Taken for this and never shown. Any other token gets `LeaseLost`, so a claimer whose lease ran out never sees success after someone else took the answer.
- Versions: a message or comment naming a version newer than the current one gets `StaleVersion{current}`; a pruned version, or version 0, gets `VersionGone`.
- `client_id` must be 1 to 128 bytes, or `InvalidData{path:"client_id"}`.
- Lease expiry: a lease has ended when `lease_until_ms <= now`. Only the sweep (`expire_leases`) moves Claimed to Held, so a renew or ack before the sweep runs still succeeds with the matching token.
- Other text alone answers a required question; a picked option must be listed under its question.
- A comment anchor needs `start <= end`. The offsets are not checked against the report's text until M2.
- `held_summary` lists pages in the order their first Held answer arrived (`seq`).
- Retention exception (decided 12/3/2026, to preserve the Waiting on You rule): `prune` keeps a Taken, person-made `Answer` to its page's current version past 7 days, since deleting it would put an answered page back on Waiting on You. Once a newer version is published it no longer counts, and the next prune removes it. Set-aside answers are pruned as before, since they never count.
- `ack` stamps `taken_ms` from the store clock.
- Idle sweep (T3 review, 12/3/2026): `expire_leases` first reads whether any Claimed answer's lease has ended, and returns 0 without opening a write transaction when none has, so the 5 s sweep of an idle service takes no write lock.

**How `claim` works (claim SQL approach):**
- It runs in an IMMEDIATE transaction: `UPDATE answers SET status='claimed', claim_token=lower(hex(randomblob(16))), lease_until_ms=? WHERE seq IN (SELECT seq FROM answers WHERE status='held' AND page_id IN (pages owned by session) ORDER BY seq LIMIT ?) RETURNING …`.
- Results are sorted by `seq` afterwards.
- `SET` evaluates `randomblob` once per row, so each row gets its own token.
- **Unattended filter (M4 relies on it; built now):** while `runs` has an open row (no `ended_ms`) for the session, `claim` returns only answers that pass all of these. Everything else stays Held for the next attended turn.
  - the page's `confirmed_version` equals its current version;
  - the answer is person-made;
  - it was made after `confirmed_ms`;
  - it was made after `last_stop_ms`.

  The runner, the run's own hooks and any `take` the agent runs all go through this same filter.

  - **Ordering:** the runner writes its open `runs` row before it claims.
  - **Recovery:** at startup the service closes any open runs with the outcome `service-restarted`. This is done by `Store::close_open_runs(now_ms)`, and the M4 runner also kills any leftover process.

**Waiting on You** lists pages of type options, decisions, plan or draft where `state.closed` is not true and the current version has no person-made `Answer`-kind answer that is Held, Claimed or Taken. Messages, comments and agent-made answers don't count, and neither do set-aside answers (owner decision 12/3/2026), so a page whose only person-made answers were set aside stays on the list.

### D4. Event Model and Catch-Up (Task 4)

**Interfaces:**
- Consumes: Tasks 2 and 3 (the `Store`).
- Produces:

```rust
pub enum Event {
  PageChanged { page: PageId, version: u32, revision: u64, session: SessionId },
  AnswerChanged { answer: AnswerId, page: PageId, session: SessionId, status: AnswerStatus },
  Resync,                                  // sent to a subscriber that lagged
}
pub struct Envelope { pub boot: ulid::Ulid, pub seq: u64, pub event: Event }
impl Store {
  pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<Envelope>;
  pub fn position(&self) -> (ulid::Ulid, u64);
  pub fn snapshot(&self) -> Result<Snapshot, Error>;   // (boot, seq) read in the same store call as the pages
}
// PageView gains `pub boot: ulid::Ulid, pub seq: u64`, read at the same moment as the page.
```

Task 4 modifies `store.rs` (from Task 2) to add the bus, adds `(boot, seq)` to `page()`, adds `snapshot()`, and adds the take-over `AnswerChanged` event (one per held answer repointed at take-over, carrying the new session; a claimed answer sends its event when it is later acked or its lease expires).

**Rules:**
- Events are queued inside a transaction and sent only after it commits. A rollback sends none.
- Lease expiry, take-over and set-aside each send `AnswerChanged`.
- A new `boot` id is made on every service start.
- `seq` counts up from 1 within each `boot`.
- **Catch-up:**
  - A client subscribes first, then reads a snapshot, which carries `(boot, seq)`. It then applies only events with a higher `seq`.
  - If `boot` changes, or the client receives `Resync`, it reads a fresh snapshot.
  - The SSE layer (Task 5) turns a `Lagged` error into a `Resync`.

**Implementation approach:** a broadcast channel of capacity 1024.

**Settled during implementation (Task 4):**
- **Which calls send what.** One event per visible change, sent in the order queued, with consecutive `seq`s:
  - `publish`: `PageChanged` (the revision after any reopen), then on a take-over one `AnswerChanged` (Held, new session) per answer held at that moment, in `seq` order.
  - `patch_state`: `PageChanged` with the new revision.
  - `submit_answer`: `AnswerChanged` Held. An identical resubmit sends nothing.
  - `claim`: `AnswerChanged` Claimed per answer, in `seq` order.
  - `ack`, `release`, `set_aside`, `expire_leases`: `AnswerChanged` Taken, Held, SetAside and Held respectively, per answer that changed (expiry in `seq` order). A repeat ack, an already set-aside answer and a refused batch item send nothing.
  - No event: `renew` (only the lease moves; the status stays Claimed), `prune` (it removes answers already Taken or SetAside, whose last event was already sent; it keeps the Taken person-made `Answer` that keeps a page off Waiting on You, per D3, so no page's Waiting on You standing changes), `close_open_runs` (runs are in no view, and it runs before anything is served), and the session row update.
- **Session.** `AnswerChanged.session` is the page's owner when the change commits, so an old session's claim that is acked or expires after a take-over carries the new session.
- **Position.** `seq` is used up whether or not anyone is subscribed. `position()` is the last `seq` sent, `0` before any. Numbering and sending happen under one lock, so the position and the channel never disagree.
- **Resync.** `EventBus::resync()` makes the `Resync` envelope the service hands a lagged subscriber: it carries the current position and uses up no `seq`. That `seq` is information only: never a resume point, and never used as an SSE event id.
- **Malformed stored ids.** Take-over and `expire_leases` parse the answer ids they announce; an id that isn't a ULID aborts the whole call as `Db` and nothing commits. The store only ever writes ULIDs, so this means the database was changed outside the store.
- **Wire format.** `Event` is tagged by a snake_case `type`: `{"type": "page_changed", "page", "version", "revision", "session"}`, `{"type": "answer_changed", "answer", "page", "session", "status"}`, `{"type": "resync"}`. An `Envelope` is `{boot, seq, event}`.
- **Interface additions.** `pub const EVENT_BUFFER: usize = 1024`; `EventBus` is `Clone` and shareable across threads, with `subscribe()`, `position()` and `resync()`; `Store::bus() -> &EventBus` lets the service subscribe and read the position without a trip to the store thread.

### D5. Service, Socket Authentication and Agent API (Task 5)

**Interfaces:**
- Consumes: the `Store` from Tasks 2–4.
- Produces:
  - **Start-up:** `service::run(home)`, in this order:
    1. Take the lock on `<home>/service.lock`, or exit with `AlreadyRunning`.
    2. Remove any stale socket.
    3. Write the token atomically.
    4. Bind the socket, mode 0600.
    5. Bind TCP and write `service.json` with the actual port and pid.
    6. Start the store thread, the lease sweeper and the 1-hourly prune.
       - 6a. The store thread's first action after `open()` is `Store::close_open_runs(now_ms)`, before it serves any request and before the lease sweeper starts.
  - **Every socket request** must pass the same-user check and carry the `X-Agent-Office-Token` header, or it gets 401.
  - **Socket routes (JSON):**
    - `POST /pages` (publish)
    - `GET /pages`
    - `GET /pages/{id}`
    - `PATCH /pages/{id}/state?if_revision=`
    - `POST /answers`: submit. The service always forces `made_by_person=false` here.
    - `POST /answers/claim {session, max}`
    - `POST /answers/renew {items}`, `POST /answers/ack {items}` and `POST /answers/release {items}`, each replying `{done: [ids], lost: [{id, code}]}`.
    - `GET /answers/held?session=`: returns `{count, pages: [id]}` from `Store::held_summary` (Held answers only).
    - `GET /events`: SSE of `Envelope`, sending `Resync` on lag. A `Resync` envelope's `seq` is information only, never a resume point or an SSE event id (D4).
    - **Position reads.** Anything that pairs data with a `(boot, seq)` reads it on the store thread (as `page()` and `snapshot()` do), or reads `bus().position()` before it reads the data, never after: a position read after the data could claim events the data doesn't include.
    - `GET /ping`
  - **TCP:** only `GET /healthz` in M1. Health and ping are answered without the store thread.
  - **Errors** are JSON: `{code, detail}`, where `detail` never contains page data. All JSON field names are snake_case.
  - **Error to HTTP status:**

    | Error | HTTP Status |
    |---|---|
    | `NotFound` | 404 |
    | `Exists`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `LeaseLost`, `BadTransition`, `VersionGone`, `RunOpen` | 409 |
    | `TooLarge` | 413 |
    | `InvalidData` | 422 |
    | All others (`SocketPathTooLong`, `AlreadyRunning`, `Io`, `Db`) | 500 |

    Authentication failures are 401 (above).
  - `paths::socket_path(home)` returns `SocketPathTooLong{len, max: 103}`.

**Implementation approach:**
- axum 0.8 serves a `tokio::net::UnixListener` and a `TcpListener`.
- The store runs on one `std::thread`, and requests reach it over an mpsc channel with oneshot replies.
- Test-only hooks (hold the store thread; fail the next store call with an internal error) are switched on by the hidden environment variable `AGENT_OFFICE_TEST_HOOKS=1`, and only in debug builds. `cfg(test)` doesn't reach the binary that integration tests spawn. The hook code is compiled only under `cfg(debug_assertions)`, so a release binary has no hook to switch on.

**Socket authentication.**
- Two checks on every socket request: the peer's user id must match (`getpeereid`), and the `X-Agent-Office-Token` header must match `<home>/socket-token`, compared in constant time (subtle).
- The token is per start: rewritten on every start, written to a temp file and renamed, mode 0600, inside the 0700 home. The socket file is mode 0600.
- Nothing secret ever appears on a command line; the CLI reads the token from the file.
- **Deviation from the design doc, signed off by the owner on 12/3/2026: owner-only 0600 file, not the Keychain.** The design doc's Security section says secrets are stored in the macOS Keychain. M1 keeps the socket token in an owner-only 0600 file instead, because it is rewritten on every start and is not a long-lived secret, and Keychain prompts after unsigned updates would break hooks that run constantly.

**Settled during implementation (Task 5):**
- **Files in the home.** `agent-office.sock`, `agent-office.sqlite`, `service.lock`, `socket-token` (32 random bytes from the OS as 64 lowercase hex characters) and `service.json` (`{port, pid}`). The token and `service.json` are written to `.<name>.<pid>.tmp` in the home and renamed into place. The service sets its umask to 0077 and sets the home to 0700, even when the home already exists.
- **Start-up.** The socket path length is checked before anything is created. The lock comes before the token write, so a second service never touches the first one's token or socket. Only a socket is removed as stale; anything else at that path fails the start with `io`. `AGENT_OFFICE_PORT` that isn't a number, or is in 4700–4741, fails the start with `io`. A port already in use fails the start with `io` whose detail names `127.0.0.1:<port>` (T3 review, 12/3/2026). A failed `service run` exits 1 and prints `{code, detail}` on stderr; for `SocketPathTooLong` the detail names the length and the limit 103.
- **Relative home (T3 review, 12/3/2026).** A relative `AGENT_OFFICE_HOME` is refused by `paths::home()` with an `io` error naming the variable and its value: `service run` exits 1 before creating anything, and the agent commands exit 2. The service, the CLI and launchd can each run from a different directory, so a relative home would point each at a different place.
- **Entry point.** Task 5 adds a minimal clap entry with only `service run`, because the service tests spawn it; Tasks 6 and 7 extend it.
- **Wire shapes.**
  - `POST /pages` takes `{id, page_type, title, data, state?, create_only?, unattended_requested?, session, folder, config_dir}` and returns `{id, version, took_over_from}`. `page_type` matches the field name in the views.
  - `GET /pages` returns the snapshot `{boot, seq, pages}`, read in one store call, so the listing doubles as the catch-up read.
  - `GET /pages/{id}` returns the page view, including `boot` and `seq`. An id that isn't `[a-z0-9-]{1,64}` gets `InvalidData{path:"id"}`, and so does a segment that can't be decoded at all, such as `%FF`, on this route and on `PATCH /pages/{id}/state` (T3 review, 12/3/2026; it was axum's plain-text 400).
  - `PATCH /pages/{id}/state` takes the merge patch as its body and returns `{revision}`. An `if_revision` that isn't a number gets `InvalidData{path:"if_revision"}`.
  - `POST /answers` takes `{page, version, kind, client_id, data, anchor?, made_by_person?}` and returns `{id}`. `made_by_person` is accepted and ignored.
  - `POST /answers/claim` returns `{answers: [...]}`, each with its `token`.
  - Renew, ack and release take `{items: [{id, token}]}`. An unknown id is listed under `lost` with the code `not_found`.
  - `GET /answers/held` without a `session` gets `InvalidData{path:"session"}`.
  - `/ping` and `/healthz` return `{"ok": true}`.
- **Request bodies.** Unknown fields are refused. A body that doesn't parse gets `InvalidData{path}`, naming the field path only (or `body`), never the parser's text. Bodies over 4 MiB get `TooLarge{what:"bytes"}`.
- **Deep bodies (T3 review, 12/3/2026).** A body nested deeper than 33 levels is refused with `TooLarge{what:"depth"}` before it is parsed. That is one more than the store's 32, since data, state and answers sit one object inside the body; the store still checks them at exactly 32.
- **Replies.** `detail` is the error's display text: the code plus the variant's own fields, such as the data path. A data path longer than 200 characters is cut to 200 with an ellipsis (T3 review, 12/3/2026), so a long `steps` or `items` key, or a deep path, can't grow the reply. An unknown socket route gets 404 `not_found`, after the auth check. Auth failures are 401 `{code: "unauthorized", detail}`. TCP serves only `/healthz`; anything else is 404.
- **Events.** Every envelope except `Resync` carries its `seq` as the SSE id. No keep-alive comments are sent, so an idle stream costs nothing. After a `Resync`, the stream carries on from the oldest envelope still buffered.
- **Logs.** Logs go to stderr (launchd sends them to the logs folder) at INFO. A refused or failed request logs its route, the page id once parsed, and the code, never the `detail`, because a path can name a `steps` or `items` key. The lease sweep logs `expired=n` and the prune `pruned=n` at INFO when n > 0: counts only, never ids or data (T3 review, 12/3/2026).
- **Store thread.** A store call that panics is caught. The caller gets a 500 `io` and the thread keeps serving.
- **Timers.** The lease sweep (every 5 s, or `AGENT_OFFICE_SWEEP_MS`) and the prune (hourly) run first at start-up, after `close_open_runs`, and then on their intervals. Test hooks never affect them. Timing overrides are read in every build: they change timings, not behaviour.
- **`AGENT_OFFICE_LEASE_MS` is not read yet.** The lease is ao-core's `LEASE_MS` constant and no Task 5 test needs a shorter one. It needs a store change, so it's left for the first test that does. `AGENT_OFFICE_PING_TIMEOUT_MS` belongs to `status` (Task 7).
- **Test hooks** (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only, behind the same auth):
  - `POST /test-hooks/hold-store {ms}` queues a job that keeps the store thread busy, capped at 30 s.
  - `POST /test-hooks/fail-next-store-call` fails the next request's store call with `io`, giving a 500.
- **Same-user check.** `getpeereid` runs once per connection at accept (`auth::Peer`) and is checked on every request by the `auth::require_owner` middleware, along with the token. If `getpeereid` fails, the request gets 401.
- **Concurrency test.** The claimers are separate processes: the test re-runs its own binary on the ignored helper test `claimer_process`.

### D6. CLI (Task 6)

**Interfaces:**
- Consumes: the socket API from Task 5.
- Produces the commands below.

**How the CLI finds context:**
- **Session:** `--session`, else `CLAUDE_CODE_SESSION_ID`. If neither is set, exit 2 with "no session id".
- **Folder:** the current directory.
- **Config dir:** `CLAUDE_CONFIG_DIR`, else `~/.claude`.
- **Requests:** go over hyper on a `UnixStream`, with a 10 s timeout and the same token file. The `/events` stream is exempt from the 10 s timeout.
- **Output:** JSON field names are snake_case.

**Commands.** All output is JSON lines on stdout.
- `agent-office publish --id <id> --type <type> --title <t> --data <file|-> [--state <file>] [--create-only] [--request-unattended]` prints `{"id", "version", "took_over_from"}`. `--request-unattended` sets `unattended_requested_version` to the published version.
- `agent-office state <id> --patch <file|-> [--if-revision N]` prints `{"revision"}`.
- `agent-office answer <page> --version N [--kind answer|message|comment] --data <file|-> [--anchor <file|->] [--client-id X]` prints `{"id"}`. `--anchor` is a comment's `{start, end, quote}`, passed through as `anchor` (owner decision 12/3/2026, group 6 review). `--client-id` defaults to a generated ULID. Answers made this way are never person-made. Used by tests and M1 acceptance.
- `agent-office take [--max N]` (`--max` defaults to 8):
  1. Claims.
  2. Writes one JSON line per answer: `{"id", "page", "version", "kind", "data", "anchor", "made_ms", "by_person"}`.
  3. Flushes, then acks with the tokens.
  4. If writing fails, it releases them.
  5. It renews every 10 s while still writing.
- `agent-office wait [--timeout SECS]` claims nothing. With no `--timeout` it waits forever:
  1. Subscribes.
  2. Checks the held count.
  3. Exits 0 printing `{"held": n}` as soon as n > 0, or on timeout exits 0 printing `{"held": 0, "timed_out": true}`, or `{"timed_out": true}` when no count is current (T3 review; see Settled below).

  If the service restarts while it waits, it re-reads `socket-token`, because the token changes on every start. It reconnects for up to 30 s, checks the held count again, and goes on waiting. If it can't reconnect, it exits 4.

  This satisfies the spec's rule for option (b): it never marks anything taken, and never competes with the hooks.
- `agent-office answers` prints `{"count", "pages"}` for the session: the held count and the ids of pages with held answers (from `GET /answers/held`).

**Exit codes:** 0 ok, 1 service error (a 5xx reply), 2 usage, 3 refused (a 4xx reply; `{code}` on stderr), 4 service unreachable. A 5xx maps to 1 only when no other code covers the case (an unreachable service is still 4).

**Settled during implementation (Task 6):**
- **Layout.** The commands are top-level (`agent-office publish …`) next to `service run`; clap lives in `cli/mod.rs` (`AgentCommand`) and is flattened into `main.rs`. `answers` sits in `cli/answer.rs`. Each command runs on a current-thread tokio runtime. The client is hyper 1 (`client::conn::http1`) on a tokio `UnixStream`, one connection per request; the token file is read afresh for every request.
- **Session.** `--session` is accepted by the commands that need one: `publish`, `take`, `wait` and `answers`. `state` and `answer` need none. An empty value counts as unset.
- **Session id and config dir (T3 review, 12/3/2026).** The resolved session id is checked with the service's rule (`SessionId::parse`, D2) before any request; a bad one exits 2 with "invalid session id", without echoing it. A relative `CLAUDE_CONFIG_DIR` is joined to the current directory before it is sent, since the service refuses relative paths.
- **stderr.** Written without panicking: a closed stderr is ignored, so the exit code still holds. A usage error is plain text (`error: no session id`), as clap's own are. Everything else is one JSON line: the service's `{code, detail}` for exits 1 and 3, `{"code": "unreachable", detail}` for exit 4, and `{"code": "output", detail}` when stdout can't be written (exit 1). A reply without a `code` becomes `{"code": "unexpected_reply", "status"}`.
- **What counts as unreachable (exit 4).** A missing or unreadable token file, a socket that refuses or drops the connection, a socket path over the limit, and a request that doesn't finish in 10 s. For `/events` only the reply head is under the 10 s limit; the stream itself has none.
- **A timeout doesn't mean nothing happened (T3 review, 12/3/2026).** The 10 s limit ends the wait for a reply, not the request: a request the service has already queued on a busy store still runs. So a timed-out `publish` may still add a version, a timed-out `answer` may still be stored (and a retry with a fresh client id would store it twice), and a timed-out claim sits Claimed until its lease runs out. The exit 4 detail says so ("no reply within 10 s; the request may still have been applied"). When retrying, pass the same `--client-id` to `answer`, and read the page (`GET /pages/{id}`) before republishing.
- **Input.** `--data`, `--state`, `--patch` and `--anchor` take a file or `-` for stdin. One that can't be read or isn't JSON is a usage error (exit 2); `--data -` with `--state -` or `--anchor -` is refused the same way. Values are checked by the service, not the CLI, so a bad page id or payload is a refusal (exit 3).
- **Deep input (T3 review, 12/3/2026).** `--data`, `--state`, `--patch` and `--anchor` input nested deeper than 32 is refused before it is parsed, as the service would refuse it: exit 3 with `{"code": "too_large", "detail": "too_large: depth"}` on stderr, and nothing is sent.
- **401 retry.** A request refused with 401 is sent once more with the token read again, since the service may have restarted between the read and the request. A 401 comes from the auth check before any route runs, so the retry never repeats a change.
- **Choices.** `--type` and `--kind` list their valid values on a bad one (clap, exit 2). `take --max` must be at least 1.
- **Output.** `publish`, `state`, `answer` and `answers` print exactly the fields in the command list. `take` prints nothing when nothing is held, and never prints a claim token.
- **`take` write failure.** The whole batch is written and flushed in one go on a blocking thread, with renews every 10 s while it runs. If that fails, every claimed answer is released and `take` exits 1, so an answer is never lost; a reader that got part of the output may see those answers again. If the release fails too, the leases run out.
- **`take` after printing (any ack failure).** Once the write has succeeded, `take` always exits 0, because a non-zero exit could make a hook drop lines that were printed. A lost lease writes `{"code": "lease_lost", "lost": [...]}` on stderr; any other ack failure (unreachable, a 4xx or 5xx, or an unparseable reply) writes `{"code": "ack_failed", "detail"}`. Unacked answers are Held again once their lease ends (or are already someone else's), so they may be delivered twice, never lost.
- **`wait` triggers.** It subscribes, then reads the held count; it reads it again only on an `answer_changed` event with this session and status `held`, on `resync`, or on a frame it can't parse. It never polls on a timer.
- **`wait` start and reconnect.** If `/events` can't be opened at start, `wait` exits 4 at once, like the other commands. Opening `/events` retries a 401 once with the token read again, as every other request does; a 401 that persists also exits 4 (T3 review, 12/3/2026). After a drop it retries with a backoff from 100 ms up to 1 s, re-reading the token each time; a 401 is retried too, since the token may have been read just before the new service replaced it. These retries are connection attempts during an outage, not reads of the store. The window runs from the moment the connection was first lost and is cleared only by a successful held read, so a service that keeps accepting `/events` but never answers the read still ends the wait with exit 4. The 30 s window can be shortened for tests with `AGENT_OFFICE_RECONNECT_MS` (a timing override, read in every build). `--timeout` counts from the start and applies throughout, reconnects included, so whichever ends first decides.

- **`wait` timeout output (T3 review, 12/3/2026).** `timed_out` is printed with a count only when one was actually read: `{"held": 0, "timed_out": true}` when the last held read on a live connection returned 0. If the timeout fires before any held read has succeeded (the first read is still waiting on a busy store), or while `wait` is reconnecting after a drop (the earlier count is stale and the service may be down), it prints `{"timed_out": true}` without `held`. Both exit 0.

### D7. Launchd and Status (Task 7)

**Interfaces:**
- Consumes: `service::run(home)` (Task 5) and the CLI (Task 6).
- Produces:
  - **`agent-office service install`** does the following, and running it twice is safe:
    1. Copies the running binary to a temp file in `<home>/bin/` and renames it into place as `<home>/bin/agent-office` (overwriting a running signed binary in place can get it killed), and symlinks `~/.local/bin/agent-office` to it. If `~/.local/bin` isn't on `PATH`, it prints a warning. Hooks and `Bash(agent-office:*)` rely on the bare name.
    2. Writes `~/Library/LaunchAgents/local.agent-office.plist`, rendered by the pure function `launchd::render_plist(home, logs) -> String`, with ProgramArguments `[<home>/bin/agent-office, service, run]`, RunAtLoad, KeepAlive, ThrottleInterval 10, and StandardOutPath/StandardErrorPath in the logs folder.
    3. Runs `launchctl bootout` (errors ignored), then `launchctl bootstrap gui/<uid>`.
  - **`uninstall`** reverses install: `launchctl bootout`, then removes the plist, the `~/.local/bin/agent-office` symlink only if it points to `<home>/bin/agent-office`, and from `<home>/bin` only `agent-office` and install's temp files, then the folder if it is empty. It never deletes the database or anything else in the home.
  - **`run`** runs the service in the foreground.
  - **`status`** prints `{"state": "running" | "running (slow)" | "not running", "pid"}`:
    - The service is alive if `fcntl(F_GETLK)` for a write lock over the whole of `service.lock` reports a conflicting lock, because the service holds it. The check takes no lock itself.
    - If it is alive, `/ping` gets 10 s to answer. A timeout means "running (slow)".
    - The pid from `service.json` is shown only for display.

**Implementation approach:** `std::process::Command` for `launchctl`.

**Test safety:** tests exercise `render_plist`, the status logic, and install and uninstall against temporary target paths with a fake `launchctl`. They never call `launchctl` and never write under the real `~/Library` or `~/.local/bin`; the run on the real machine stays a manual verification (7.4–7.6).

**Settled during implementation (Task 7):**
- **Seams.** `launchd::Targets {home, logs, launch_agents, local_bin}` holds every path install and uninstall touch; `Targets::from_env()` takes the home from `paths::home()` and the rest from `HOME`. `launchctl` sits behind the `Launchctl` trait (`bootout`, `bootstrap`, `is_loaded`, and `sleep`, so tests never wait); `SystemLaunchctl` runs `launchctl bootout gui/<uid>/local.agent-office`, `launchctl print gui/<uid>/local.agent-office` (for `is_loaded`: non-zero once the job is gone) and `launchctl bootstrap gui/<uid> <plist>`, arguments passed one by one, never through a shell. Its errors (`LaunchctlError`) carry the exit status. `launchd::install(targets, source, path_var, launchctl)` and `launchd::uninstall(targets, launchctl)` take them as arguments; the CLI passes the real targets, `current_exe()` and `PATH`. So besides `render_plist` and status, `tests/launchd.rs` also runs install and uninstall against a temporary folder with a fake `launchctl` (copy by rename, the symlink rule, never deleting the database).
- **Plist.** Besides the keys above, it sets `EnvironmentVariables.AGENT_OFFICE_HOME` to the home it was installed for, so an install with `AGENT_OFFICE_HOME` set runs on that home. stdout and stderr both go to `<logs>/service.log`. Home paths are XML-escaped. It is written mode 0644 through a temp file and a rename.
- **Install.** Creates the home (and sets it to 0700, as the service does), `<home>/bin`, the logs folder, `~/Library/LaunchAgents` and `~/.local/bin` as needed. The binary is written by `paths::write_atomic` (shared with `write_private`): `.agent-office.<pid>.tmp` in `<home>/bin/`, mode 0755, synced, then renamed over `<home>/bin/agent-office`. The symlink is made only when nothing is at `~/.local/bin/agent-office`; our own symlink is kept; anything else (another symlink or a file) is left alone with a warning that names what is there. Warnings go to stderr as `{"warning"}` lines. A failed `bootout` is ignored. Install then polls `is_loaded` every 100 ms for up to 5 s until the old job is gone, and bootstraps; a `bootstrap` that exits 5, 36 or 37 (launchd still busy with the old job) is retried up to 4 times after 250 ms, 500 ms, 1 s and 2 s. Any other failure, or the last retry's, exits 1 with `{code: "io", detail}`. Success prints `{"binary", "plist", "link"}`, where `link` is `created`, `already_ours` or `left_alone`.
- **What counts as our symlink.** Its target, resolved against `~/.local/bin` when relative, is `<home>/bin/agent-office` once `.` and `..` are folded, or resolves to the same file.
- **Uninstall.** A failed `bootout` is ignored too, since the service may not be loaded, so uninstall is safe to repeat. In `<home>/bin` it removes only `agent-office` and `.agent-office.<pid>.tmp` files, then the folder with a non-recursive remove; a folder that still holds something, or a `<home>/bin` that isn't a real folder, is listed in `left_alone`. The logs folder is kept along with everything else in the home. It prints `{"removed": [...], "left_alone": [...]}`.
- **Status.** The probe opens `service.lock` read-only and asks `fcntl(F_GETLK)` whether a write lock over the whole file would conflict. On macOS F_GETLK reports `flock` locks, which is what the service takes (on Linux it would not). It takes no lock, so it never blocks a service that is starting or another `status`. A missing lock file means not running, and status creates nothing. When not running, `pid` is `null`, since the pid in `service.json` may belong to another process by now. Any HTTP reply to `/ping` (even a 401) means "running"; no reply within the timeout, or no connection at all (a service still starting, or stalled), means "running (slow)". The ping is not retried on 401. Status exits 0 in all three states. Trade-off: the check is macOS-specific, which matches launchd.
- **Timing overrides.** `AGENT_OFFICE_PING_TIMEOUT_MS`, like the other timing overrides, is read in every build: it changes timings, not behaviour.
- **Layout.** All four `service` subcommands, `run` included, live in `cli/service.rs`; `main.rs` only dispatches. The CLI client gained `ping(limit)`, a single request with its own time limit.

## Risks / Trade-offs

- [Service crash or Mac stall while an answer is claimed] → leases expire back to Held; fencing tokens refuse late acks (Review Focus 1).
- [Several hooks of one session claim at once] → IMMEDIATE-transaction claim with per-row tokens; process-level concurrency test (Review Focus 2).
- [Huge, deep or malformed agent data] → depth and node checks before typed parsing; one transaction per call (Review Focus 3).
- [Heavy load makes the service look dead] → lock-based liveness, `/healthz` and `/ping` off the store thread (Review Focus 4).
- [Deep `AGENT_OFFICE_HOME` breaks the socket path] → `SocketPathTooLong{len, max: 103}` (Review Focus 5).
- [Socket token in a file, not the Keychain] → owner-only 0600 file, rewritten each start; owner signed off 12/3/2026 (D5).
- [Schema decided before M2–M4 exist] → the schema includes their tables and columns now, so M2 and M4 need no migration; M3 adds a sessions route and may add turn tracking.
- [Install overwrites a running binary] → copy to a temp file in the target folder, then rename (D7).
- [Uninstall deletes your data] → it removes only the plist, our own symlink and `<home>/bin`; never the database (D7).
- [A later migration rebuilds a table while foreign keys are on] → a future migration that rebuilds a table must turn foreign keys off before its transaction and run `foreign_key_check` before commit.

**Deferred from the T3 review (12/3/2026), no code yet:**
- [`status` and `uninstall` read the caller's `AGENT_OFFICE_HOME`, not the one in the installed plist] → documented: run them with the same home that `install` used.
- [No log line on SIGTERM] → a stop by launchd leaves no closing line in `service.log`; deferred.
- [A crash loop under KeepAlive, and `service.log` without rotation] → ThrottleInterval 10 bounds the restart rate, but the log can still grow; rotation is deferred.
- [`install` reports success while a hand-started `service run` holds the lock] → the launchd job then exits `already_running` until that process stops; deferred.
- [Io and Db errors are logged by code only, without their source] → logging the source would loosen the codes-only log rule, so it waits for the owner's OK.

## Migration Plan

New install; no existing data. `agent-office service install` is idempotent and `uninstall` reverses it. No It pages are imported (design doc, Non-Goals).

## Open Questions

None.

## Execution Note

Execute with the personal-dev-workflow skill. Steps use checkbox syntax for tracking; `tasks.md` keeps them.

## Review Record

| Round | Reviewer Lane | Result | Changes Made |
|---|---|---|---|
| 1 | Independent subagent: spec coverage, M1 correctness, Rust feasibility, tests, security | 12 material, 12 minor | Fenced claims with tokens, renew and LeaseLost; a socket submit route that is never person-made; an explicit transition table; answer kinds (answer, message, comment) and anchors; the version-data/state split per type, plus create-only and state seeding; a single-instance lock and lock-based status; catch-up with (boot, seq) and Resync; `wait` that never claims; per-type shape validation with depth and node limits; port 0 for tests; M4 wake rules, schema and allowedTools syntax; argv-only osascript. Minor fixes: concurrency tested across processes, claim SQL, dedupe before the stale check, a same-user socket check, health off the store thread, test timing overrides, retention, logs with codes only, M0 session-id stability, and M2 and M3 details. |
| 2 | Same reviewer, re-review | 4 material, 10 minor | Per-item batch results for renew, ack, release and set-aside; the full it-pages field mapping, answer payload shapes and fixtures; a new version reopens closed question pages; the M4 runner renews its claims and allows one run per session; per-row claim tokens; only person-made answers clear Waiting on You; schema additions (set_aside_ms, browser sessions, pair codes, run outcome); `VersionGone`; test hooks behind an environment variable; the concurrency test loops; `wait` reconnects; the `~/.local/bin` symlink; Stop covers all of the session's pages; a cap on retries. Still open: owner sign-off on the token file. |
| 3 | Same reviewer, third pass | 1 material, 7 minor | `claim` is filtered by the wake rules while an unattended run is open, so the run's hooks and the agent can't take unconfirmed answers (tested in M1 and M4); hex claim tokens; `updated` kept in question-type state; message and comment limits and the anchor shape; Answer-kind submits refused on checks, work and report; Stop sets aside the run's claimed answers and doesn't count toward the failure cap; `wait` re-reads the token after a restart. Still open: owner sign-off on the token file. |
| 4 | Same reviewer, fourth pass | No material findings; 3 minor | The runner writes its run row before it claims; open runs are closed at startup, with a test; the comment length limit is worded consistently. The token file is left for owner sign-off. Closeout: no further material feedback. |
| 5 | Fresh subagent, OpenSpec conversion review | 7 material, plus minors | 7 material (wake spec conditional, read-side interfaces, answers route, startup close_open_runs, installer safety, link-scheme check, Task 3 tier) plus minors; all applied. |
| 6 | Same reviewer, confirmation pass | No material findings; 3 minor | A fail-next-store-call test hook for the 5xx exit test; hooks compiled only under `cfg(debug_assertions)`, with a release-build test in acceptance; roadmap M3 notes the sessions route. Closeout: no further material feedback. |
| 7 | Branch review at c552d5d, tier T3: 6 independent reviewers, then 1 verifier | 1 material in code (session ids and folders accepted unchecked, ahead of M4's `claude --resume`); all 6 also flagged the PR draft and status docs as stale; 11 minor confirmed by the verifier | Session ids limited to 1–128 characters of `[A-Za-z0-9_-]`, not starting with `-`, on publish, claim and held, with absolute folders required; roadmap, README and task text brought up to date; the 11 minor fixes listed in the Settled lists; 5 items deferred (Risks). |
| 8 | Fresh reviewer, confirmation pass over c552d5d..0459630 | No material findings; 1 minor, 1 nit | 8.1's evidence re-recorded at 0459630; roadmap wording on the M4 claim filter clarified. `take_exits_0_when_ack_fails` judged a test-timing flake (27/27 passes), not a product defect. |
