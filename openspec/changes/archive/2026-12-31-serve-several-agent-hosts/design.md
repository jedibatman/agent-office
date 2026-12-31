# Design: Serve Several Agent Hosts at Once

The service stops having one agent host and starts having a list. Each session's row says which host it belongs to, and every place that used "the host" looks up the session's own. Claude Code stays the only entry until the next change. An implementer needs only this folder, the repo and `AGENTS.md`.

## Context

- `host::default_host()` returns one `Arc<dyn AgentHost>`. The store thread, the runner, `AppState` and `agent-office update` each hold it.
- The CLI and the installer call plain functions in `host/mod.rs` that forward to `host::claude_code`. The comment there says one binary only ever runs one binding. That stops being true.
- `sessions` has no host column. Its rows are written in two places: `Store::record_signal` (`sessions.rs`) and the publish (`pages.rs`).
- The store holds one label rule and one open-label rule, neither told which host it is judging for.
- `quiet_candidates` compares host references across all sessions.

## Goals and Non-Goals

**Goals.** Each session served by its own host. Claude Code's behaviour, texts, files and requests byte for byte as today. A second host added by writing a binding and adding it to two lists.

**Non-goals.** Any Codex code, a `--host` flag, a hook that names its host (all in the next change). A third host. Hosts loaded at run time. Per-host settings.

## Decisions

- **D1 The host is a column on `sessions`, and the session id stays the only key.** Every known host uses random UUIDs, so two sessions sharing an id isn't a real risk. If it did happen, the later signal would win and the row would change hosts, which loses nothing already held. The alternative, a key of host and id together, means rebuilding `sessions`, `pages`, `answers` and `runs` and changing every route and command that names a session. What would change this: a host whose ids are short or counted.
- **D2 Existing rows become `claude-code`, in the migration.** It is true for every session but one kind: a Codex session that used the old plugin by hand. The first signal from Codex's own hooks corrects that row (D3). A NULL meaning "unknown" was the alternative. Every reader would then need a rule for it, and the rule would be "Claude Code".
- **D3 A signal always sets the host; a publish only while no signal has been heard.** This is today's rule for the folder. Hooks know which host runs them for certain, while a publish can carry a copied session id. The host moves together with `folder` and `records_dir`, since a records folder means nothing without its host.
- **D4 The wire field is optional and means `claude-code` when missing.** Between the moment an update swaps the app and the moment the service restarts, a client and the service can be different versions. The CLI therefore sends `host` only when it isn't `claude-code`, so Claude Code's requests stay as they are and no request fails in those seconds. Sending it always would be more uniform, but a new CLI's publish would get a 422 from the old service, because unknown fields are refused.
- **D5 An unknown host is stored, not refused.** The database can hold one anyway after a host is removed from a build, so every reader needs an answer for it. The answer is always the plain one: default label, no link, held back from a reopen. Looking the host up gives nothing, and the code does what it does today when a host has nothing to say; there is no special case for it beyond `no_host`. One test per layer is enough. Refusing at the socket would add a second behaviour and lose the page.
- **D6 A host program that isn't installed is not an error.** The binding is built in but its program is gone, as when the Claude subscription ends and `claude` is removed. `find_program` finds nothing, the run is held back as `no_program` as today, and pages and answers work as usual. Install still warns when `claude` is missing, as today; the installer change decides when to stop.
- **D7 Two traits.** `AgentHost` is what the service asks, as now. `HostTools` replaces the plain functions the CLI and the installer call. One trait for both would make the CLI carry the runner's types. An enum with a `match` per function would be shorter, but tests couldn't put a fake second host in, and a fake is the only proof this change has.
- **D8 The lists are fixed at build time**, in `host/mod.rs`. There is one owner and one Mac, so nothing needs to be loaded or configured.
- **D9 Migration 0012 also adds `woken_ms`, `interrupted` and `outer_session`, which the next change uses.** The start guard can put a failed update back only if the update didn't move the schema. With the columns here, the next change has no migration, so the riskier release is the one that can still be put back on its own. The cost is three unused columns for the time between two releases. If the next change is dropped, they stay, empty and harmless. The names say what happened, not how: `woken_ms` is when the service last set out to wake the session, by whatever command its host needs, and `outer_session` is another host's session id that this session's hooks found in their environment. That hooks see it was tested on 12/31/2026, in Codex and in Claude Code, each started with the other's variable in its environment, so the column doesn't rest on a guess. Recommended over a migration 0013 for that reason alone; if the next change's design stops needing one of them before this change merges, take that column out.
- **D10 The host id is a checked type, `HostId`.** Core knows its form and no names. `claude-code` appears in Rust only under `src/host/`, and in the SQL file, which `seam.rs` doesn't scan.
- **D11 The contract page is rewritten here, before Codex's binding is written against it.** Today's page was written with one host in view: it lists two needs that only a background wait has, and it misses four things Claude Code never raised. Written after the Codex binding, it would describe whatever that binding did. Contract Page below says what it must hold. It costs a documentation task in a change that is otherwise code, and the page names one way of waking that no host uses until the next change, which it says. If the next change is dropped, the page still holds for Claude Code.
- **D12 Pages stay with sessions, not with topics** (weighed 12/31/2026). A topic, meaning a strand of work that owns pages and outlives sessions, would let work move between apps by itself. Reading a page (`show-any-page`) and publishing it again gives the owner nearly the same result, with no new idea on screen and no change to who gets an answer. The need is about ten pages, once, and seldom after that. The cost is that each page is moved on purpose, and asks the owner afresh. A topic can still come later without rewriting a row: a new table, and an empty column on `pages` that means "belongs to its session, as today" until it is set. Answers name only their page, so they don't change. If the owner keeps moving pages between sessions, build it then.
- **D13 No JSON field for each host's own data.** It would let a third host store something without a migration. Nothing needs it today: `records_dir` and `host_ref` hold what both hosts have. The cost of waiting is one small migration on the day a host needs more. A second host-only fact would change this.
- **D14 A signal that changes the host drops the stored host reference** (12/31/2026, from the review of group 1). Until then a signal without a reference always left the stored one, which would have put one host's reference under another host's name, and that host's rule would judge it. A reference means nothing without its host, as with the records folder (D3). Nothing is lost for long: Claude Code's hooks send theirs again on every signal when they have one. A signal from the same host without one still leaves it. A publish needs no such rule, since it moves the host only before the first signal, when there is no reference yet.
- **D15 A run doesn't store its host** (12/31/2026, from the review of group 3). A run keeps the host its guards asked for as long as the service lives. Only the clean-up after a restart reads the session's row again, so a session that changed host in mid-run and then lost the service would leave its old process running; it never ends a wrong one. Only Claude Code runs can exist in this change: a session without its own host's transcript stops at `no_transcript`, and Codex can't be reopened yet. A `host` column on `runs` would close the gap, at the cost of a schema change that nothing uses until then. The step that reopens Codex sessions adds it, with NULL meaning "use the session's host".
- **D16 This change is released by itself, before the next one** (owner, 12/31/2026). It holds the migration, the one update the start guard can't put back, so nothing else should be in it. The cost is one more release.

## Global Constraints

- **Host id.** 1 to 32 characters of `a-z0-9-`, first one a letter. Claude Code is `claude-code`. The next change uses `codex`.
- **Migration.** `crates/ao-core/src/migrations/0012_session_host.sql`, `rebuild: false`, `SCHEMA_VERSION` 12. Take the number again from `origin/main` just before merging ([Migration Numbers](../../../../AGENTS.md)). Exactly:

  ```sql
  ALTER TABLE sessions ADD COLUMN host TEXT NOT NULL DEFAULT 'claude-code';
  ALTER TABLE sessions ADD COLUMN woken_ms INTEGER;
  ALTER TABLE sessions ADD COLUMN interrupted INTEGER NOT NULL DEFAULT 0;
  ALTER TABLE sessions ADD COLUMN outer_session TEXT;
  ```

- **Unchanged for Claude Code:** `plugin/` and its `hooks.json`, `<home>/claude-plugin/`, every hook output, the run's argv and environment, every `--help` text, every warning text from install, the JSON each command prints, and the body of every request the CLI sends.
- **Held-back codes.** All of today's, plus `no_host` (`BLOCKED_RECHECK`, 30 s).
- **Browser.** No reply carries a host id. The seam's own rule stays: links and references never reach the browser.
- **Logs.** Ids and codes only. A host id may be logged; it is checked and holds no content.

## Contract Page

`docs/architecture/bindings/agent-host/README.md` after this change. It names no product and describes a need before any way of meeting it.

| Item | Required? | What Changes |
|---|---|---|
| Session Identity | Required | Where the host keeps its records moves to Liveness Check, the only thing that reads it. Adds: a helper agent and a fork must resolve to an id that the integration also reports, and the binding says whether the integration sees an id that another host left in the environment |
| Command Access | Required | Adds **how much of a command's output the agent sees**, and what happens to the rest. The Agent Client must not mark an answer taken that the agent can't have seen |
| Agent Instructions | Required | Unchanged |
| Lifecycle Signals | Optional | Adds **whether an interrupted turn ends with a signal**. Without one, the turn reads as running until it goes stale |
| In-Turn Delivery | Optional | Loses "no reminder to keep a wait", which goes under Wake |
| Wake | Optional | One need: an outside event starts a turn in an open, idle session. Two ways to meet it, side by side. **By the service:** the host has a command, run from outside, that starts a turn; it needs the Liveness Check, since a push to a closed session may look like success. **By the agent:** the host starts a turn when a command the agent left running ends. Only this way needs an **Attended Signal** and **Session Messaging**, so both move under it. For either way, the binding says how the office can tell that a session can be reached now, and if not, since when |
| Liveness Check | Optional | Serves both a reopen and a wake by the service. "Can't tell" means don't act, in both |
| Headless Resume | Optional | Adds **what limits a run nobody watches**: the binding must state a limit and enforce it. "The host's standing permissions" isn't one, since they can mean everything. The owner's consent names the hosts it covers |
| Integration Installer | Optional | Adds **whether the owner must approve the integration**, whether an update cancels that, how "installed but not running" shows, and whether the office can read and give that approval. It may give it only after a yes in the Consent Prompt that says what will run, and only for the office's own integration |
| Session Link | Optional | Unchanged |

`claude-code.md` gets the same order, and an answer for each new point. What Claude Code does with a long output hasn't been tested by us, so that row says "not known" unless the implementer checks it. `concepts.md`: Office Service to Agent Host gains Wake, for a host woken by the service, with a line that today's host is woken the other way. Its Headless Resume entry says today that a run is "bounded only by the host's standing permissions". It must agree with the row above: a run is bounded by the limit its host's binding states and enforces.

## Interfaces

### Group 1: Core

Consumes: nothing new. Produces:

```rust
// crates/ao-core/src/model.rs
pub struct HostId(String);                       // parse, as_str, Display, Serialize, Deserialize
impl HostId { pub fn parse(s: &str) -> Result<Self, Error>; } // InvalidData{path:"host"}
pub struct PageHost { pub host: Option<HostId>, pub host_ref: Option<String> }
// QuietSession gains `pub host: Option<HostId>`, sent on the socket.

// crates/ao-core/src/sessions.rs
pub type LabelRule = Box<dyn Fn(&HostId, &str) -> Option<String> + Send>;
pub type OpenLabelRule = Box<dyn Fn(&HostId, &str) -> Option<String> + Send>;
pub fn record_signal(&self, id, host: &HostId, folder, records_dir, signal, keep_turn, path, host_ref, now_ms)
pub fn page_host(&self, id: &PageId) -> Result<PageHost, Error>;   // replaces page_host_ref
pub fn session_label(folder: &str, id: &SessionId, host: &HostId, rule: Option<&LabelRule>) -> String;

// crates/ao-core/src/pages.rs: PublishInput gains `pub host: HostId`
// crates/ao-core/src/runs.rs:  RunCandidate gains `pub host: HostId`; OpenRun gains `pub host: Option<HostId>`
```

`host_refs` partitions by `host, host_ref`. In `crates/agent-office/src/host/mod.rs`, `pub fn default_id() -> HostId` gives `claude-code`.

### Group 2: Socket

Consumes Group 1. Produces `host: Option<HostId>` on `PublishRequest` and `SignalRequest`, resolved with `host::default_id()`, and `host` on each quiet session.

### Group 3: Service

Consumes Groups 1 and 2. Produces:

```rust
// crates/agent-office/src/host/mod.rs
pub trait AgentHost { fn id(&self) -> &'static str; /* the rest as today */ }
pub struct Hosts(Vec<Arc<dyn AgentHost>>);
impl Hosts {
    pub fn built_in() -> Arc<Self>;                       // replaces default_host()
    pub fn of(list: Vec<Arc<dyn AgentHost>>) -> Arc<Self>; // panics on two equal ids
    pub fn get(&self, id: &HostId) -> Option<&Arc<dyn AgentHost>>;
    pub fn label_rule(&self) -> LabelRule;                // each host's own rule, by id
    pub fn open_label_rule(&self) -> OpenLabelRule;
}
```

`store_thread::start`, `start_counting`, `runner::spawn`, `end_orphan_runs` and `AppState` take `Arc<Hosts>` (or `&Hosts`) where they took a host. `HoldBack::NoHost`, code `no_host`.

### Group 4: CLI and Installer

Consumes Group 1's `QuietSession.host`. Produces:

```rust
// crates/agent-office/src/host/mod.rs
pub trait HostTools: Sync {
    fn id(&self) -> &'static str;
    fn session_from_env(&self) -> Option<String>;
    fn records_dir(&self) -> Result<PathBuf, CliError>;
    fn unattended(&self) -> bool;
    fn message_address(&self, host_ref: &str) -> Option<String>;
    fn reconnect_message(&self, session: &str) -> String;
    fn integration_version(&self, home: &Path) -> Option<String>;
    fn needs_write(&self, home: &Path) -> bool;           // the start-up check
    fn write_integration(&self, home: &Path) -> Result<(), String>;
    fn refresh_integration(&self, path_var: Option<&OsStr>) -> Vec<String>;
    fn remove_integration_leftovers(&self, home: &Path) -> io::Result<Vec<PathBuf>>;
}
pub fn tools() -> &'static [&'static dyn HostTools];
pub(crate) fn find_tools<'a>(tools: &[&'a dyn HostTools], id: &HostId) -> Option<&'a dyn HostTools>;
/// Writes each host's integration; returns the hosts written and the warnings.
pub fn write_all<'a>(tools: &[&'a dyn HostTools], home: &Path) -> (Vec<&'a dyn HostTools>, Vec<String>);
/// Removes each host's leftovers; returns what was removed and the first error.
pub fn sweep_all(tools: &[&dyn HostTools], home: &Path) -> (Vec<PathBuf>, io::Result<()>);
```

`install` keeps its order: write all before the plist, refresh only the written ones after the service has started. `SESSION_HELP`, `WAIT_TIMEOUT_HELP`, `UNATTENDED_DETAIL`, `HOOK_ABOUT`, `HookArgs` and `run_integration_hook` stay as they are; the next change touches them. `tools()[0]` is Claude Code; until the next change the CLI uses it for its own session.

### Group 5: Seam Test and Docs

Consumes everything above.

## Edge Cases

| Case | What Happens |
|---|---|
| A page whose session has no row | Label from the id, no link, as today |
| A page taken over by a session of another host | The page follows its new session, so its host does too. Held answers move with it, as today |
| Two sessions, one folder, two hosts | Separate, since pages belong to a session and not a folder |
| The stored host isn't built in | D5 |
| The host's program is gone | D6 |
| An older client on a newer service | No `host` field, so `claude-code` |
| A newer client on an older service | Claude Code: no field sent, works. The window closes when the service restarts |
| The service exits while the first host refreshes its integration at a start | **A known limit, for the change that adds a second host.** All integrations are written before any is refreshed, so the next start finds every version right and refreshes none: the hosts after the first keep running the old one until the next update or `service install`. With one host it is as it was before this change. The roadmap's Connect step closes it, by asking at each start which version a host really runs |

## Upgrade and Way Back

- **Upgrade.** The first start of this build adds the four columns. That takes milliseconds and rebuilds nothing. Self-update writes `<home>/backups/agent-office-pre-<version>.sqlite` before it swaps the app; a by-hand `service install` doesn't, so back up first ([Back Up](../../../../docs/operations.md#back-up)).
- **If the new build fails to start** after migrating, the start guard can't put the old app back, by its own rule. It posts one notice and keeps trying. The fix is a newer build. The release notes say so before the owner installs it (task 5.4).
- **Way back.** There is no supported one, and this change adds none. In an emergency, and with the owner's yes: `agent-office service stop`, move `agent-office.sqlite` and its `-wal` and `-shm` files aside, copy the record backup in as `agent-office.sqlite`, and run the old release's `service install`. Every page, answer and setting changed since the backup is lost.

## Assumptions

- Nothing outside the CLI writes `sessions`. Checked: `record_signal` and the publish are the only product code that does.
- The menu bar app and the browser don't read a session's host. Checked by search; they never see one.
- Codex's session ids fit the session id rule (36-character UUID; tested in the spike).

## Ordering and Overlap

Checked 12/31/2026 against `origin/main` at `0667ba98`, which this branch has merged, and against every local and remote branch: `feat/change-page-type` at `c7960ed6`, `feat/ask-on-pages` at `eb26fbd3`.

| Branch | Overlap | What to Do |
|---|---|---|
| `feat/change-page-type` | **It claims migration 0012 too** (`0012_version_types.sql`: columns on `page_versions` and `answers`, none on `sessions`), since `660c8acd`. Also `publish` in `pages.rs`, `agent_api.rs`, `browser_api.rs`, `model.rs`, `db.rs` and the tests beside them | In either order. Whichever merges second merges `main` and takes the next migration number (below) |
| `feat/ask-on-pages` | A plan only. It adds a migration, `00NN_settings.sql`, with its `service-lifecycle` delta written for version 12; also `agent_api.rs`, `browser_api.rs`, `runner.rs`, `hook.rs`, `host/mod.rs`, the agent-host contract page and `plugin/` | It takes its number from `origin/main` just before it merges. Whichever merges second follows the rule below |
| `docs/connect-agent-apps` | Plans only, `docs/roadmap.md` included | Whichever lands second merges `main` |
| `docs/codex-full-skill` | Plans only: the two next changes as the owner approved them | Merged here at `512ddec9` |

`feat/separate-yes-no-from-choices` and `fix/comment-gaps` have merged and added no migration. "Resolve a comment" on the roadmap will want a number too.

**Two branches hold a migration 0012, and a third plans one.** Whichever merges second takes the next number; the other two plans say the same. If that is this change, 0012 becomes the next free number in:

- the file name `0012_session_host.sql` and the version in its first line;
- its entry in `crates/ao-core/src/db.rs`, which goes after the other one. `SCHEMA_VERSION` is the count, so it follows;
- `crates/ao-core/tests/db.rs`: every `user_version` check, `migration_0012_adds_session_host_and_wake`, `.pre-v12`, and the helpers and comments that say version 11 or migration 12. The new test's starting database must hold the other migration too;
- the specs: every "version 12", "version-11", "Migration 12", `.pre-v12` and the scenario name in `specs/service-lifecycle/spec.md`. First copy each MODIFIED requirement, in every spec file of this change, again from `openspec/specs/` and reapply this change's edits: archiving replaces a MODIFIED requirement whole, so an old copy would drop what the other change added;
- `docs/architecture/storage.md`: the migration's row and the "today" count (task 5.2);
- the number in this file, `proposal.md`, `tasks.md`, the roadmap row, and `add-codex-answers-and-waking/design.md`.

**Never open one home with builds of both branches.** Both call their schema 12, so the second build takes the first one's database as up to date and skips its own migration. It then fails on columns that aren't there, and no later build adds them. Give each branch's build its own scratch `AGENT_OFFICE_HOME`, and never point either at the live home before the numbers differ.

## Review Focus

- **Claude Code untouched.** The tests in `hooks.rs`, `cli.rs`, `launchd.rs` and `runner.rs` pass with changed setup at most, never changed expectations. Any edited assertion needs a reason in the review.
- **The host and the folder never split.** Every write that moves one moves the other.
- **No fallback to Claude Code after the wire.** `default_id()` is called for a missing field and nowhere else. A reader that finds an unknown host must not reach for `tools()[0]`.
- **Install order.** All writes before the plist, all refreshes after the start, and a failed write skips only that host's refresh.
- **Migration.** Plain, second open does nothing, number still free.

## Baseline

Run 12/31/2026 on a Mac at `54c274e5`, before any code. Nothing under `crates/`, `web/`, `plugin/`, `macos/` or `scripts/` differed from `origin/main` at `3294e798`, so this is `main`'s own result too.

| Command | Result |
|---|---|
| `cargo fmt --check` | Passes |
| `cargo clippy --all-targets -- -D warnings` | Passes |
| `cargo test` | 1054 passed, 0 failed, 3 ignored (each run by hand or by another test) |
| `pnpm --dir web typecheck`, `test`, `build`, then `cargo build` | Pass; 643 unit tests in 89 files |
| `pnpm --dir web e2e` | Not run as written: the Chromium this Playwright wants (build 1255) isn't installed here, so every browser test stops at launch |
| The same suite on an installed older Chromium (build 1243) | 668 passed, 3 failed, in 12.3 minutes |
| `git diff --exit-code origin/main -- plugin web/src macos` | Passes |
| `sh scripts/docs/check-links.sh` | Passes |
| `openspec validate serve-several-agent-hosts --strict` | Passes |

The three failures are `find_in_page_reveals_a_folded_line` (`code.spec.ts`), `report_with_script_onerror_and_javascript_link_runs_nothing` and `markdown_report_renders_table_in_shadow_root` (`report.spec.ts`). They failed on both runs made here. The older Chromium is the likely cause, not a proven one. Task 6.1 stays on build 1243, with no download.

## Acceptance

Run 12/31/2026 on a Mac. The code is that of `9589c7f9`, with `origin/main` at `0667ba98` merged; the later commits change docs, plans, tests and comments, and remove `tools_for`, which nothing called. After them the Rust checks, the links and the strict validation were run again, with the same results; the web suites and 6.2 were not.

| Command | Result |
|---|---|
| `cargo fmt --check` | Passes |
| `cargo clippy --all-targets -- -D warnings` | Passes |
| `cargo test` | 1088 passed, 0 failed, 3 ignored (the baseline's three) |
| `pnpm --dir web typecheck`, `build`, `test`, then `cargo build` | Pass; 643 unit tests in 89 files |
| `pnpm --dir web e2e` on the installed Chromium build 1243, no download | 671 passed, 3 failed, in 12.0 minutes. The three are the ones under Baseline, and no other. The three more that pass came with `main` |
| `git diff --exit-code origin/main -- plugin web/src macos` | Passes |
| `sh scripts/docs/check-links.sh` | Passes |
| `openspec validate serve-several-agent-hosts --strict` | Passes |

Chromium build 1255, which this Playwright wants, isn't installed here, so the suite hasn't run on it.

**The upgrade (6.2).** The database was made by a copy of the installed release, 0.3.0, in a scratch home on port 48731; the owner's home and service weren't touched. It held 2 sessions, 7 pages of 7 types, 3 messages (one of them taken and replied to) and a deleted page. It held no run and no image.

| Step | Result |
|---|---|
| Schema before | 11 |
| This build's `service check` | `integrity: ok`, schema 12 |
| Every table's row count, and a hash of every row's old columns | The same before and after, in all 15 tables |
| `sessions.host` | `claude-code` on both rows; the other three columns at their defaults |
| This build's `service run`, `GET /sessions/<id>` | The same reply as from 0.3.0 |
| A page through the browser's API | The same, except the change position, the boot id, and since when no wait is connected, which each start sets again |
| `take` on this build | Hands over the message held since 0.3.0 |
| 0.3.0's `service check` and `service run` on the upgraded database | Both refuse: "database schema is newer than this build" |

**The migration number (6.3).** `origin/main` holds no 0012. `feat/change-page-type` still does, unmerged. The top-level session makes this check again right before the merge.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1, plan, 12/31/2026 | A fresh reviewer | None. Minor: group 3 edits `update/` and was T2; a test was named in the wrong file; no release notes; too much for an unknown host | Group 3 is T3; the test's file corrected; a release notes task added (now 5.4); an unknown host has one rule and at most one test per layer. From the review of the next change: migration 0012 also adds `interrupted` |
| 2, confirmation, 12/31/2026 | The same reviewer | None. "No further material findings" | None |
| 3, architecture, 12/31/2026 | The owner asked whether the shape leans too much on Claude Code. Two independent evaluations, a design from scratch and an audit of the code, neither of which saw this plan | The foundation is neutral. The bend is in how waking and "listening" are described, and in the contract page | `nudged_ms` is now `woken_ms`; the contract page is rewritten here (D11, Contract Page, task 5.3); D12 and D13 record what was weighed and left out |
| 4, architecture confirmation, 12/31/2026 | Two reviews of the round 3 revision | Neither found the design still leaning on Claude Code in a way that holds Codex back. `concepts.md` would have contradicted the new contract page on what limits a reopened run; round 3 named the wrong task | Task 5.3 and Contract Page bring `concepts.md` into line; the task number corrected; D12 points at `show-any-page`, which replaces `hand-over-pages` |
| 5, the owner's comments, 12/31/2026 | The owner, on the plan page | None for this change. The next one records which of two sessions is inside the other, and a later step connects a host, its approval included, by one act of the owner | Migration 0012 also adds `outer_session` (D9); two lines in Contract Page. Reviewed, nothing material; the approval in Contract Page now rests on the Consent Prompt, not the Owner Channel |
| 6, the code of groups 0 and 1, 12/31/2026 | A fresh reviewer | The code is sound. The overlap record missed that `feat/change-page-type` claims migration 0012 too. Minor: `default_id_is_the_migrations_default` would break at the next migration; a changed host kept the old host's reference | Ordering and Overlap corrected, with what a renumber touches; task 6.3; the test reads a fresh row; D14 and task 1.7 |
| 7, the code of groups 2 and 3, 12/31/2026 | A fresh reviewer | No material findings in either. Two of 13 deliberate mistakes in group 3 went uncaught: `agent-office update` with no host list, and a lead answer that goes alone asked from another host. `runs` stores no host | A test for each mistake; D15 and the roadmap's step for reopening Codex |
| 8, the code of group 4, 12/31/2026 | A fresh reviewer | None. "No further material findings". Minor: nothing tested the warning when a write fails at start; `needs_write` stated Claude Code's rule as every host's; the plugin spec and the binding page named functions that are gone. A limit to record | The log is tested; the rule moved to Claude Code's binding; a `claude-code-plugin` delta names `HostTools::integration_version`; the limit is under Edge Cases |
| 9, the whole branch, 12/31/2026 | Tier T3: six reviewers, on `96b54162` | 1 material: the release notes covered only this change, and a stable tag publishes them in place of GitHub's list. No code defect. Minor: a test passed with writes and refreshes interleaved; `Codex` in a string passed the seam test; one macOS test wasn't listed on Linux; the `live-updates` spec left out a changed host; the run-limit gap stood only on the binding page; a few stale lines in the docs and records; `tools_for` had no caller | `0.4.0.md` covers everything since 0.3.0, and Releasing has a step to compare the notes with the merges; each test catches its mistake; a `live-updates` delta; the gap is in Known Gaps and planned with the Codex reopen step; `tools_for` is gone, since the Codex plan doesn't name it; the plans the owner approved are merged in |
| 10, confirmation, 12/31/2026 | A confirmation pass over the fixes | None. "No further material findings"; all nine items closed. Minor: the seam test's string rule missed an escaped quote and the second line of a continued string | A bare `Codex` is judged by the characters beside it, and both lines are in the refused list |
