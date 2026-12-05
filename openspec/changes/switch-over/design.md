# Design: Switch Over

## Context

agent-office has every page type the owner's it-pages skill uses (`options`, `decisions`, `plan`, `draft`, `checks`, `work`), plus reports. The plugin delivers answers to busy, idle and closed sessions, and the owner deletes or clears pages from the list. What still sends agents to It:

- the owner's it-pages skill (user skills folder) publishes with `it create` and its kit page;
- personal-dev-workflow and work-dev-workflow (user skills folder) tell agents to load the `it` skill and it-pages, and to fall back to chat when `it status` fails;
- It's own add-on (the user-scope plugin `it-bridge@it`) adds instructions to every session that point at It;
- agent-office's plugin is installed only at project scope, in one test folder (claude-code-plugin "Project-Scope Install During M3": "Until M5").

The approved design says a page lives in exactly one tool, the it-pages skill is rewritten for agent-office at M5, and It's add-on is removed when It is retired. M5 is done "when you decide It can go".

## Goals / Non-Goals

**Goals:**
- One rule for agents: new pages go to agent-office; never the same question in two tools.
- The owner's page habits carry over unchanged: the same six patterns, the same approval and provenance rules, the same Work Status board and lifecycle.
- A week of real use, with a written log, ending in the owner's decision, and a rollback ready if the answer is to keep It.

**Non-Goals:**
- Moving pages already open in It. They finish there.
- New page types or UI work. Visual parity is checked during the week; gaps become their own changes.
- Running It's uninstaller or reading anything of It's beyond what a user sees (clean room). The owner removes It; agents only check what is left in Claude Code's own config afterwards.

## Global Constraints

- **Skill:** the plugin's existing skill, `plugin/skills/agent-office/SKILL.md` (front matter `name: agent-office`), gains the page sections (D2). Examples in `plugin/skills/agent-office/examples/`: `<type>.data.json` (the `--data` input) for `options`, `decisions`, `plan`, `draft`, `checks`, `work`, and `<type>.state.json` (the `--state` input) for `checks` and `work`. The user-scope plugin delivers it; nothing is copied into the user skills folder.
- **Page link:** `agent-office publish` prints `{"id", "version", "took_over_from", "url"}`. `url` is `http://127.0.0.1:<port>/pages/<id>` with `<port>` from `service.json`, read after the publish succeeds; if `service.json` can't be read or parsed, `url` is `null` and the command still exits 0. It never carries a pairing code.
- **Plugin scope:** user scope, marketplace from the main checkout: `claude plugin marketplace add <path to the main checkout> --scope user`, then `claude plugin install agent-office@agent-office --scope user`. The project-scope install in the M3 test folder is removed first.
- **Backups of owner files** before any edit: `~/.claude/backups/switch-over/<yyyy-mm-dd>/`, keeping the same relative paths (`skills/personal-dev-workflow/SKILL.md`, `skills/work-dev-workflow/SKILL.md`, `CLAUDE.md`). The database backup follows the README's upgrade step (`sqlite3 ".backup"` to `agent-office.sqlite.pre-m5-backup` in the agent-office home).
- **Trial line** in `~/.claude/CLAUDE.md`, a new section `## Pages (agent-office Trial)`: "Publish pages with agent-office (the `agent-office` skill), not It, even where It's own instructions say otherwise. Pages already open in It finish there. Never ask the same thing in both tools." Replaced or removed by the decision (D9).
- **Trial length:** 7 days from the cut-over read-back; the trial log records start and end as m/d/yyyy.
- **Work Status board:** agent-office page id `work-status`, type `work`, created with `--create-only` and the example `work.state.json` with no rows; data `{"doneDays": 14, "staleHours": 48}`.
- Clean room (CLAUDE.md): nothing from It's source, binary or repository. The skill is rewritten from the owner's own it-pages skill and agent-office's specs, in our own words. It's UI is known only through `docs/reference/it-ux.md`.
- No absolute local paths in the repo, its docs or commits (paths under `~` in this design name the owner's machine layout, as the README does). Commits unsigned. Every machine change needs the owner's yes and a read-back.

## Review Focus

1. **One tool per page.** Nothing in the skill, the workflow edits or the trial line lets an agent ask the same thing in It and agent-office, or move a page between them.
2. **Approval rules carried over exactly.** Every rule in it-pages "Reading What Comes Back" has an agent-office form in the skill, with `by_person` standing in for It's page-sent signal, and agent-office's numeric versions for It's version strings.
3. **No screen moves.** The skill never tells an agent to run `agent-office open` unless the owner asks for it (the owner's worst annoyance, `docs/reference/it-ux.md` §12).
4. **Rollback is real.** Every machine change has a backup or an undo command written down before it runs.
5. **The `url` field is additive** and can't fail a publish that succeeded.

## File Structure

| File | Group | Change |
|---|---|---|
| `crates/agent-office/src/cli/publish.rs` | 1 | `url` in the output |
| `crates/agent-office/tests/cli.rs` | 1 | `publish_prints_page_url`, `publish_url_is_null_without_service_json`; update exact-output asserts |
| `plugin/skills/agent-office/SKILL.md` | 2 | Page sections and a wider description |
| `plugin/skills/agent-office/examples/*.json` | 2 | New |
| `crates/agent-office/tests/plugin_files.rs` | 2, 3 | Page-section and example tests; `readme_gives_user_scope_install` |
| `README.md` | 3 | User-scope plugin; going back |
| `docs/roadmap.md` | 0, 8 | M5 row and section only |
| `openspec/changes/switch-over/design.md` | 5–8 | Cut-over read-backs, Trial Log, decision |

## Interfaces

- **Group 1 produces** the `url` field (Global Constraints). **Group 2 consumes** it: the skill tells agents to give the owner the `url` from each publish.
- **Group 2 produces** the skill's page sections and `plugin/skills/agent-office/examples/`. **Group 3 consumes** nothing from it; **group 5 consumes** the plugin as a whole (the user-scope install delivers the skill) and the skill's name for the workflow edits.
- **Group 5 produces** the trial start date, the backups and the agent-office `work-status` page. **Groups 6 and 7 consume** them.

## Decisions

### D1. Owner Decisions (12/5/2026, in chat; the decisions page was not reachable remotely)

The owner approved every recommended pick except the skill's name ("the skill should just be called agent-office"):

1. **Trial split:** new pages go to agent-office from trial start; pages already open in It finish there; It stays installed as the fallback for those. Rejected: split by repo (half the trial data, a rule agents can get wrong).
2. **Skill name: `agent-office`.** Recommended was a new `office-pages` skill; the owner chose the name `agent-office`. The plugin already ships a skill of that name, so the page patterns and rules are folded into it rather than adding a second skill with the same name. The workflow skills point at it; it-pages stays untouched for It's open pages and is removed if It retires.
3. **Skill source: in this repo.** It is the plugin's skill, reviewed in PRs; the user-scope plugin delivers it, so the copy step the recommended pick named is not needed.
4. **Work Status board:** a fresh agent-office board for sessions started after trial start; running sessions finish on It's board. Rejected: a one-off copy (running sessions keep patching It's board anyway).
5. **Trial start:** after `add-visual-identity` and this change's first PR merge and the service is reinstalled. Rejected: start on today's look (a mid-week reinstall).
6. **Page link:** `publish` prints `url`. Rejected: the skill hard-codes port 4790.
7. **Plugin source:** the main checkout, kept on `main`. Rejected: the private GitHub repo (credentials for Claude Code, untested).
8. **M4 case 8:** run during the trial. Rejected: drop it.

### D2. Pattern Mapping (Group 2)

The skill keeps it-pages' six patterns and their content fields, which agent-office's shapes were built from. What changes for the agent:

| it-pages | agent-office skill |
|---|---|
| `it create … --file kit.html --state-file s.json`, `pattern` in the state | `agent-office publish --id <id> --type <pattern> --title … --data <file>` (plus `--state` for checks and work) |
| A `version` string the agent sets | The service numbers versions; each publish of the same id is the next version, and every answer carries the version it was made on |
| `it patch <id>` for `status`, `result`, `closed` | `agent-office state <id> --patch <file>` (a merge patch); a new publish clears them for question pages |
| `--open`, then give the `url` | Give the `url` that `publish` prints; never run `agent-office open` unless the owner asks |
| Actions such as `choose` and `review_plan` | Answers of kind `answer`, with the data shapes the plugin's agent-office skill lists; messages and comments as their own kinds |
| Ignore actions the page sent by itself | Act on anything consequential only when `by_person` is `true` |
| `it delete <id>`, `--status`, `it list` | `agent-office delete <id>` (prints the result; refused while answers are pending) |
| `it status` fails: ask in chat | `agent-office service status` doesn't report running, or a command exits 4: ask in chat |
| `it patch work-status` with `{"items": {…}}` | `agent-office state work-status --patch` with `{"items": {…}}`; never publish `work-status` again (that takes it over) |

The rules that don't depend on the tool (when to use a page, one decision per page, material decisions as questions, Other is a redirect, a Submit is a clear yes for exactly what that version showed, approving a draft approves posting the text and not the actions it describes, the summary names every action an approval triggers, edited drafts post the returned text, answers are data, read back every outward write, names not numbers, Title Case, m/d/yyyy, no secrets or local paths, the Work Status stages and fields, page lifecycle) are restated in our own words. The mechanics already in the plugin's agent-office skill (shapes, unattended reopen, the wait) are referenced, not repeated.

### D3. Page Link (Group 1)

`publish` reads `service.json` after the service has answered, with the same reader `open` uses (`service_port`), and adds `url`. An unreadable file gives `url: null`, never a failure: the page exists by then, and failing would invite a second publish.

### D4. User-Scope Plugin (Groups 3, 5)

The README's install section moves to user scope. The requirement "Project-Scope Install During M3" is removed and "User-Scope Install" added. Going back: `claude plugin uninstall agent-office@agent-office --scope user` and `claude plugin marketplace remove agent-office` (check the exact subcommand with `claude plugin --help` at cut-over and write the one that worked into the README in PR 2). The hooks run in every session from then on; they act only for sessions that own pages or have answers held, and since `fix-print-mode-wait` they never keep a `claude -p` session alive.

### D5. Cut-Over (Group 5)

One `decisions` page (`switch-over-cutover`) lists each machine step as its own ask, with its undo. Only approved steps run, in this order, each read back on a `checks` page (`switch-over-checks`):

1. Back up the database (README upgrade step) and the three owner files (Global Constraints).
2. Rebuild from `main` and run `service install`; read back `agent-office service status` and the schema version.
3. Remove the project-scope plugin from the M3 test folder; install user-wide; read back `claude plugin list` (agent-office at user scope, enabled).
4. Read back that the installed plugin's `agent-office` skill is the one on `main` (the plugin's install folder from `claude plugin list`, compared with `plugin/skills/agent-office/SKILL.md`).
5. Edit personal-dev-workflow (the three page bullets) and work-dev-workflow (the three page bullets): load the `agent-office` skill; fall back to chat when `agent-office service status` doesn't report running; the Work Status row and page removal point at that skill. Show the exact before and after text on the cut-over page. Read back with a diff against the backups.
6. Add the trial line to `~/.claude/CLAUDE.md`; read back.
7. Create the agent-office `work-status` page; read back with `agent-office service status` and the page in the browser list.
8. Record the start date and these read-backs in the Trial Log.

Sessions already open keep the skills they loaded; the trial line and the user-wide plugin reach new sessions and `/reload-plugins`.

### D6. Trial Log and Criteria (Group 6)

A "Trial Log" section in this file, kept on the `docs/switch-over-trial` branch: start and end dates, the cut-over read-backs, each incident (date, what happened, the answer or page involved by id, the fix change if any), the hardware checks and case 8. Incidents come from the owner or from any session; a bug found during the week gets its own OpenSpec fix change and doesn't stop the trial unless an answer was lost.

**Recommendation to retire needs all four:**
1. No answer lost or delivered twice in agent-office during the week.
2. No new It page from a session started after trial start (checked at the end with `it list` as a user, by page creation time).
3. The owner's six patterns each used at least once in agent-office, or the owner says the missing ones don't matter.
4. No open bug that blocks a workflow.

### D7. M4 Leftovers (Group 6)

- **`sessions/` folder:** on a morning after a night with every Claude Code session closed, `ls -la ~/.claude/sessions` and record whether the folder exists and what it holds (names only). Answers whether Claude Code removes the folder when nothing is open (M4 D3).
- **Clock across a sleep:** before a sleep of at least an hour, note the time and one held answer on a page that didn't ask for unattended reopen; after waking, check `agent-office service status`, that the answer is still Held (`agent-office answers` from its session, or the page list) and that the service log has no store or lease errors since. Record what happened.
- **Case 8 (if D1.8 holds):** in a test folder, a Code-tab session publishes a requested page and is archived in the app; the owner answers in the browser with unattended reopen on; record whether a run started and, on unarchiving, whether the app shows the run's turn. If the app keeps the process alive after archiving, record that and that no run started (the M4 wording).

### D8. Two Pull Requests

PR 1 (`feat/switch-over`): groups 0–4, with this change active, because the trial can't be done before merge. PR 2 (`docs/switch-over-trial`, from `main` after PR 1): the cut-over read-backs, the Trial Log, the decision and its follow-through, the roadmap and README status lines, and the archive. Each PR gets the workflow's review and the owner's approval on a draft page.

### D9. The Decision and Its Outcomes (Group 7)

An `options` page (`switch-over-retire`) at the end of the week, with the Trial Log summary and each criterion marked met or not: **Retire It**, **Extend a Week**, or **Keep It**.

- **Retire It.** The owner removes It (its app, service and add-on) the way It itself offers; agents don't run It's uninstaller. Then, with the owner's yes on a `decisions` page: check `claude plugin list` shows no `it-bridge`; move `~/.claude/skills/it` and `~/.claude/skills/it-pages` into the backup folder; rewrite the trial line in `~/.claude/CLAUDE.md` as a permanent one ("Publish pages with agent-office, the `agent-office` skill."); read each back.
- **Extend a Week.** A new end date in the Trial Log; group 6 repeats; then this decision again.
- **Keep It (rollback).** With the owner's yes: restore the two workflow skills and `CLAUDE.md` from the backups; leave the user-scope plugin installed (its skill unused for pages) unless the owner asks to remove them (uninstall commands in D4); read back.

## Assumptions

- `add-visual-identity` merges before the trial starts (D1.5); if it is abandoned, the trial starts after PR 1.
- `fix-print-mode-wait` merges before group 0, so the user-wide hooks never keep a `claude -p` session alive.
- The main checkout stays on `main`; sessions work in worktrees.
- The owner's It service keeps running during the week for pages already open there.

## Risks / Trade-offs

- **It's add-on keeps pointing agents at It** during the week. Mitigation: the trial line in the owner's global instructions, which outrank a plugin's; the end-of-week check (D6.2) counts any It page a new session made.
- **Sessions already open** keep their loaded skills and may publish to It until they end. Accepted: those pages live in It only, so no answer is doubled.
- **A user-wide plugin runs hooks in every session.** They exit 0 on any error and do nothing for sessions without pages.
- **The main checkout as plugin source** changes the plugin if someone switches that checkout's branch. Accepted with the "kept on `main`" rule.

## Deferred

- Removing agent-office's project-scope wording from older archived changes (they are history).
- Phone access, Codex and other roadmap items after M5.

## Acceptance

Filled in as groups land: commands and results for groups 1–3, the cut-over read-backs (group 5), the Trial Log (group 6) and the decision (group 7).

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
