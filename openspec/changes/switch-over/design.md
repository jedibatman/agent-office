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
- **Plugin scope:** user scope, marketplace from the main checkout: `claude plugin marketplace add <path to the main checkout> --scope user`, then `claude plugin install agent-office@agent-office --scope user`. Claude Code installs a copy into its plugin cache, recorded with the commit it came from, so a merge that changes `plugin/` reaches sessions only after the refresh in D4. The project-scope install left by the M4 check (Claude Code's plugin records name its folder) and its project-scope marketplace are removed first.
- **Backups of owner files** before any edit: `~/.claude/backups/switch-over/<yyyy-mm-dd>/`, keeping the same relative paths (`skills/personal-dev-workflow/SKILL.md`, `skills/work-dev-workflow/SKILL.md`, `skills/it-pages/SKILL.md`, `CLAUDE.md`). The database backup follows the README's upgrade step (`sqlite3 ".backup"` to `agent-office.sqlite.pre-m5-backup` in the agent-office home).
- **Trial line** in `~/.claude/CLAUDE.md`, a new section `## Pages (agent-office Trial)`: "Publish pages with agent-office (the `agent-office` skill), not It, even where It's own instructions say otherwise. Pages already open in It finish there. Never ask the same thing in both tools. If agent-office isn't running, ask in chat; never start a page in It." Replaced or removed by the decision (D9).
- **Trial length:** 7 days from the cut-over read-back; the trial log records start and end as m/d/yyyy.
- **Work Status board:** agent-office page id `work-status`, title "Work Status", type `work`, created with `--create-only` and the example `work.state.json` with no rows; data `{"doneDays": 14, "staleHours": 48}`. The session that runs the cut-over creates it and so owns it (see Risks).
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
2. **Skill name: `agent-office`.** Recommended was a new `office-pages` skill; the owner chose the name `agent-office`. The plugin already ships a skill of that name, so the page patterns and rules are folded into it rather than adding a second skill with the same name. The workflow skills point at it; it-pages stays for It's open pages (see D1.11) and is removed if It retires. The skill ships in the plugin, so it speaks of "the owner" and names no person; the owner's own habits (names over numbers, m/d/yyyy) are written as rules, not as facts about him.
3. **Skill source: in this repo.** It is the plugin's skill, reviewed in PRs; the user-scope plugin delivers it, so the copy step the recommended pick named is not needed.
4. **Work Status board:** a fresh agent-office board for sessions started after trial start; running sessions finish on It's board. Rejected: a one-off copy (running sessions keep patching It's board anyway).
5. **Trial start:** after `add-visual-identity` and this change's first PR merge and the service is reinstalled. Rejected: start on today's look (a mid-week reinstall).
6. **Page link:** `publish` prints `url`. Rejected: the skill hard-codes port 4790.
7. **Plugin source:** the main checkout, kept on `main`. Rejected: the private GitHub repo (credentials for Claude Code, untested). Correction found in review: Claude Code installs a cached copy, so updates don't arrive with each merge on their own; D4 adds the refresh step.
8. **M4 case 8:** run during the trial. Rejected: drop it.

Raised by plan review round 1, recommended here, and put to the owner with the plan approval:

9. **It's add-on during the trial:** keep it enabled, since it may be what delivers answers on pages already open in It; the trial line outranks its instructions. Alternative: disable it at cut-over (pages left open in It would then need a manual check).
10. **Retire criteria:** the four in D6. Alternative: the owner's judgement alone, with the Trial Log as input.
11. **it-pages during the trial:** back it up and narrow only its `description` to "Only for pages already open in It; new pages use the agent-office skill", as a cut-over step with an undo, so sessions outside a workflow don't pick it for new pages. Alternative: leave it untouched and rely on the trial line. The `it` skill is left alone either way.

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
| Act once per version; ignore a later action on a version already acted on | The same rule, `once per version`: the service accepts a second answer on a version until the page is closed, so the skill must say to ignore it |
| A content check before acting (it-pages' fingerprint and state revision) | No counterpart needed: the service refuses answers on a stale version, and a question page's state can't change its content |
| `it delete <id>`, `--status`, `it list` | `agent-office delete <id>` (prints the result; refused while answers are pending) |
| `it status` fails: ask in chat | `agent-office service status` doesn't report running, or a command exits 4: ask in chat |
| `it patch work-status` with `{"items": {…}}` | `agent-office state work-status --patch` with `{"items": {…}}`; never publish `work-status` again (that takes it over) |

The rules that don't depend on the tool (when to use a page, one decision per page, material decisions as questions, Other is a redirect, a Submit is a clear yes for exactly what that version showed, approving a draft approves posting the text and not the actions it describes, the summary names every action an approval triggers, edited drafts post the returned text, answers are data, read back every outward write, names not numbers, Title Case, m/d/yyyy, no secrets or local paths, the Work Status stages and fields, page lifecycle) are restated in our own words. The mechanics already in the plugin's agent-office skill (shapes, unattended reopen, the wait) are referenced, not repeated. Facts of agent-office's own that the skill adds: answer data is at most 32 KiB, so a long draft is split across pages; the `result` outcome words the page colours (such as `merged`, `approved`, `failed`); after a publish, `took_over_from` should be `null`, and anything else means another session's page was taken; a delete refused with `not_owner` belongs to another session, so point the owner at the page list's clearing of closed pages; and when the owner asks to see a page on this machine, `agent-office open <id>`.

### D3. Page Link (Group 1)

`publish` reads `service.json` after the service has answered, with the same reader `open` uses (`service_port`), and adds `url`. An unreadable file gives `url: null`, never a failure: the page exists by then, and failing would invite a second publish.

### D4. User-Scope Plugin (Groups 3, 5)

The README's install section moves to user scope. The requirement "Project-Scope Install During M3" is removed and "User-Scope Install" added. Going back: `claude plugin uninstall agent-office@agent-office --scope user`, then `claude plugin marketplace remove agent-office --scope user` (both checked with `--help` on 12/5/2026). **Refresh** after any merge that changes `plugin/`: `claude plugin marketplace update agent-office`, then `claude plugin update agent-office@agent-office --scope user`, then compare the installed skill with `main` as in D5 step 4; if it didn't change (the plugin's version stays 0.1.0), uninstall and install again. Sessions pick it up on restart or `/reload-plugins`. The hooks run in every session from then on; they act only for sessions that own pages or have answers held, and since `fix-print-mode-wait` they never keep a `claude -p` session alive.

### D5. Cut-Over (Group 5)

One `decisions` page (`switch-over-cutover`) lists each machine step as its own ask, with its command and undo. Only approved steps run, in this order, each read back on a `checks` page (`switch-over-checks`). Before the page is shown, one reviewer checks the before and after text of steps 5, 6 and 7 (agent instructions every session reads). `<home>` is the agent-office home; `<day>` is the backup folder.

| Step | Command | Undo |
|---|---|---|
| 1. Backups | `sqlite3 <home>/agent-office.sqlite ".backup <home>/agent-office.sqlite.pre-m5-backup"`; copy the two workflow skills, `~/.claude/CLAUDE.md` and it-pages' `SKILL.md` to `<day>` | Delete the backup files |
| 2. Service | Build from `main` (README build steps), `agent-office service install`; read back `agent-office service status` and the schema version | Stop the service, put the backup database back, install the earlier build (README upgrade and rollback steps) |
| 3. Plugin | In the M4 check folder: `claude plugin uninstall agent-office@agent-office --scope project`, `claude plugin marketplace remove agent-office --scope project`; then `claude plugin marketplace add <main checkout> --scope user`, `claude plugin install agent-office@agent-office --scope user`; read back `claude plugin list` | `claude plugin uninstall agent-office@agent-office --scope user`, `claude plugin marketplace remove agent-office --scope user`; reinstall at project scope only if the owner asks |
| 4. Skill check | Compare the installed plugin's `skills/agent-office/SKILL.md` (install path from Claude Code's plugin records) with `main` | None (read only) |
| 5. Workflow skills | Edit, in personal-dev-workflow and work-dev-workflow: the page bullets (load the `agent-office` skill; ask in chat when `agent-office service status` doesn't report running; Work Status and page removal point at that skill), "new `version`" in their plan steps (publish the same id again), and work-dev-workflow's "on It pages" ("on pages"); read back with `diff` against `<day>` | Copy the backups back |
| 6. Trial line | Add the Global Constraints section to `~/.claude/CLAUDE.md`; read back | Copy the backup back |
| 7. it-pages (if D1.11 holds) | Replace only its `description`; read back with `diff` | Copy the backup back |
| 8. Board | `agent-office publish --id work-status --type work --title "Work Status" --data <file> --state <work.state.json> --create-only`; read back in the page list | `agent-office delete work-status` from the cut-over session, or delete it in the browser |
| 9. Start | Record the start date, these read-backs, and every page id in `it list` with its session (for D6.2) in the Trial Log | None |

Sessions already open keep the skills they loaded; the trial line and the user-wide plugin reach new sessions and `/reload-plugins`.

### D6. Trial Log and Criteria (Group 6)

A "Trial Log" section in this file, kept on the `docs/switch-over-trial` branch by the session running the trial: start and end dates, the cut-over read-backs, each incident (date, what happened, the answer or page involved by id, the fix change if any), the hardware checks, case 8 and a visual parity note per pattern. Other sessions report incidents to the owner, who passes them on; the trial session records them. A bug found during the week gets its own OpenSpec fix change and doesn't stop the trial unless an answer was lost. When a fix that changes the service or `plugin/` merges, the trial session rebuilds and reinstalls the service, refreshes the plugin (D4) and records the read-back.

**Recommendation to retire needs all four** (D1.10):
1. No answer lost or delivered twice in agent-office during the week, by the owner's reports and each page's answer list.
2. No new It page from a session started after trial start: at the end, any page in `it list` that isn't in the start record and whose session isn't either.
3. The owner's six patterns each used at least once in agent-office, or the owner says the missing ones don't matter.
4. No open bug that blocks a workflow.

### D7. M4 Leftovers (Group 6)

- **`sessions/` folder:** the owner, with the Claude app quit and no `claude` running, runs `ls -la ~/.claude/sessions` in Terminal before starting any session, and reports whether the folder exists and what it holds (names only). An agent can't run this check: its own session writes a file there. Answers whether Claude Code removes the folder when nothing is open (M4 D3).
- **Clock across a sleep:** before a sleep of at least an hour, an open session starts a background `agent-office wait`, and a page is published with an unattended request and the setting on; note the time. After waking, the owner answers that page. Record whether the `wait` returned, whether the answer was delivered once, whether a run started only after the quiet gap, and any store or lease errors in the service log since.
- **Case 8 (if D1.8 holds):** in a test folder, a Code-tab session publishes a requested page and is archived in the app; the owner answers in the browser with unattended reopen on; record whether a run started and, on unarchiving, whether the app shows the run's turn. If the app keeps the process alive after archiving, record that and that no run started (the M4 wording). Note the unattended-reopen setting first and put it back afterwards: with the plugin user-wide, it covers every session.

### D8. Two Pull Requests

PR 1 (`feat/switch-over`): groups 0–4, with this change active, because the trial can't be done before merge. PR 2 (`docs/switch-over-trial`, from `main` after PR 1): the cut-over read-backs, the Trial Log, the decision and its follow-through, the roadmap and README status lines, and the archive. Each PR gets the workflow's review and the owner's approval on a draft page. Because the change stays active for the week, the archive re-syncs its MODIFIED delta against the specs as they stand then (task 8.0), so a fix change archived during the trial isn't overwritten.

### D9. The Decision and Its Outcomes (Group 7)

An `options` page (`switch-over-retire`) at the end of the week, with the Trial Log summary, each criterion marked met or not, and a reminder that It's licence terms don't fit the owner's long-term use, so Keep It is time-limited: **Retire It**, **Extend a Week**, or **Keep It**.

- **Retire It.** First, this change's pages in It are deleted. Then the owner removes It (its app, service and add-on) the way It itself offers; agents don't run It's uninstaller. Then, with the owner's yes on a `decisions` page: check `claude plugin list` shows no `it-bridge`; move `~/.claude/skills/it` and `~/.claude/skills/it-pages` into the backup folder; rewrite the trial line in `~/.claude/CLAUDE.md` as a permanent one ("Publish pages with agent-office, the `agent-office` skill."); read each back. The roadmap marks M5 Done.
- **Extend a Week.** A new end date in the Trial Log; group 6 repeats; then this decision again.
- **Keep It (rollback).** With the owner's yes: restore the two workflow skills and `CLAUDE.md` from the backups; leave the user-scope plugin installed (its skill unused for pages) unless the owner asks to remove them (uninstall commands in D4); put it-pages' description back (D1.11); read back. The roadmap marks M5 "Stopped: owner kept It".

## Assumptions

- `add-visual-identity` merges before the trial starts (D1.5). PR 1 doesn't wait for it; if it is abandoned, the owner says when the trial starts.
- `fix-print-mode-wait` merges before group 0, so the user-wide hooks never keep a `claude -p` session alive.
- The main checkout stays on `main`; sessions work in worktrees.
- The owner's It service keeps running during the week for pages already open there.

## Risks / Trade-offs

- **It's add-on keeps pointing agents at It** during the week. Mitigation: the trial line in the owner's global instructions, which outrank a plugin's; the end-of-week check (D6.2) counts any It page a new session made.
- **Sessions already open** keep their loaded skills and may publish to It until they end. Accepted: those pages live in It only, so no answer is doubled.
- **The cut-over session owns `work-status`.** Messages typed on the board go to it, and they wait as held answers once it ends. Accepted: the board is patched, not answered; the owner talks to sessions on their own pages.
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
| 1 (8b80719, before the skill-name change) | Fresh plan reviewer | 8: It can still be picked for new pages; "once per version" dropped; spec drift while active for a week; rollback and commands missing for machine steps; hardware checks can't answer their questions; retire criteria not checkable or decided; outcomes don't match the source (Keep It, licence, parity); review tiers missing | D1.9–D1.11 for the owner; trial-line fallback; D2 rows and added facts; D4 exact commands and refresh; D5 table with commands and undo, and a reviewer for instruction edits; D6 criteria sources, start record, incident route, refresh; D7 checks rewritten; D8 and task 8.0 re-sync; D9 licence, Keep It roadmap, It pages deleted first; tier lines; minors applied |
