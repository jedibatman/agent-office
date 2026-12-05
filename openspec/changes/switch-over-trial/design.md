# Design: Switch-Over Trial

## Context

`switch-over` (PR 1, archived with it) gave agent-office what the owner's page habits need: `publish` prints the page's `url`, the plugin's `agent-office` skill carries the owner's six page patterns and rules, and the README installs the plugin user-wide. Its D1 records the owner's decisions (12/5/2026) that this change carries out. What still sends agents to It after PR 1:

- the owner's workflow skills (personal-dev-workflow, work-dev-workflow) load the `it` skill and it-pages;
- it-pages and the `it` skill, whose descriptions match any page work;
- It's add-on (`it-bridge@it`), which adds instructions pointing at It to every session;
- agent-office's plugin, still installed only at project scope in the M4 check folder.

## Goals / Non-Goals

**Goals:**
- One rule for agents during the week: new pages go to agent-office; never the same question in two tools.
- A week of real use with a written log, ending in the owner's decision, and a rollback that can't overwrite the week's other edits.

**Non-Goals:**
- Moving pages already open in It. They finish there.
- Code or UI work. Bugs and visual gaps become their own changes.
- Running It's uninstaller, or reading anything of It's beyond what a user sees (clean room). The owner removes It.

## Global Constraints

- **Owner decisions:** `switch-over` design D1 (in `openspec/changes/archive/*-switch-over/design.md` after PR 1), including D1.9–D1.11 as the owner settles them with the plan approval.
- **Main checkout first.** Before any build, install or plugin refresh: `git -C <main checkout> fetch`; check that `git -C <main checkout> branch --show-current` is `main` and `status --porcelain` is empty (if not, stop and ask); `git -C <main checkout> merge --ff-only origin/main`; read back that `rev-parse HEAD` equals `rev-parse origin/main`. A fast-forward needs no undo.
- **Backups** in `~/.claude/backups/switch-over/<yyyy-mm-dd>/` (`<day>`), keeping relative paths: `skills/personal-dev-workflow/SKILL.md`, `skills/work-dev-workflow/SKILL.md`, `skills/it-pages/SKILL.md`, `CLAUDE.md`. Each edit is also saved as `<day>/<path>.patch` (`diff -u <backup> <new>`). An undo is `patch -R <file> <day>/<path>.patch`, which refuses if the text around the edit has changed since; then the owner decides. Before any rollback or Retire edit, copy the current files to a new folder `~/.claude/backups/switch-over/<yyyy-mm-dd-hhmm>/` first. **Service backup**, before every service install (cut-over and mid-trial), into its own folder `~/.claude/backups/switch-over/<yyyy-mm-dd-hhmm>/` (`<svc>`): record the installed build's commit (the Trial Log's last install, or at cut-over the main checkout's `rev-parse HEAD` noted before step 0's fast-forward); copy `<home>/bin/agent-office` to `<svc>/bin/agent-office` and `<home>/AgentOfficeNotifier.app` to `<svc>/notifier/AgentOfficeNotifier.app` (`service uninstall` removes both); record `PRAGMA user_version`; then `agent-office service uninstall` to stop it and, in the agent-office home, `sqlite3 agent-office.sqlite ".backup agent-office.sqlite.pre-<yyyy-mm-dd-hhmm>-backup"` (the README's upgrade step). **Service undo:** `<svc>/bin/agent-office service uninstall`; only if `PRAGMA user_version` went up, `sqlite3 agent-office.sqlite ".restore <backup name>"` (never copy the database file by hand while a `-wal` file is beside it), which loses every answer made since the backup and so needs its own yes naming that loss; then `<svc>/bin/agent-office service install`.
- **Skill name:** the plugin's skill is named `agent-office` and is listed as `agent-office:agent-office`; every edited instruction gives both.
- **Trial line** in `~/.claude/CLAUDE.md`, a new section `## Pages (agent-office Trial)`: "Publish pages with agent-office (the `agent-office` skill, listed as `agent-office:agent-office`), not It, even where It's own instructions say otherwise. Pages already open in It finish there. Never ask the same thing in both tools. If agent-office isn't running or its skill is missing, ask in chat; never start a page in It." Replaced or removed by the decision (D4).
- **Trial length:** 7 days from the cut-over read-back; dates as m/d/yyyy.
- **Work Status board:** as in `switch-over`'s Global Constraints, created with the command the `agent-office` skill gives. Deleting it (step 8's undo, Keep It) is an owner-approved exception to the skill's rule never to delete `work-status`.
- **Where this change's pages go:** before the trial starts (D1 step 9), on It (`switch-over-cutover`, `switch-over-checks`), or in chat when the owner says they are away from the machine; from the start, on agent-office (`switch-over-retire`, the outcome's `decisions` page `switch-over-outcome`, `switch-over-trial-pr`); after Keep It, on It or in chat.
- Clean room (CLAUDE.md). No absolute local paths in the repo or commits (paths under `~` name the owner's machine layout). Commits unsigned. Every machine change needs the owner's yes and a read-back.

## Review Focus

1. **Rollback is real.** Every machine step has its undo written before it runs, and no undo can overwrite edits made after it.
2. **One tool per page.** Nothing here lets an agent ask the same thing in It and agent-office.
3. **Nothing outward without the owner's yes.** Partial approval can't leave a broken state.
4. **The criteria can be checked** from what the Trial Log records.

## Decisions

### D1. Cut-Over (Group 1)

One `decisions` page (`switch-over-cutover`) lists each step as its own ask, with its command and undo. **If a step fails,** stop and report on `switch-over-checks`. A failed optional step (7 or 8) undoes only itself (its yes covers its undo), then the next step goes on. For a required step, ask once, naming the database restore's loss if the service undo would restore; on a yes, run the failed step's own undo, then each completed step's, in reverse order, and read back; if an undo fails, stop the chain there and ask; backups are deleted only after every read-back passes; on a no, leave everything as it is, the trial doesn't start, and the owner decides. Ask before trying again. Notifications not showing after step 2 is not a failure until the owner has switched the helper on in System Settings › Notifications, as the README says, and it still doesn't show. Before it is shown, one reviewer checks the before and after text of steps 5–7 (agent instructions every session reads). **Steps 0, 1, 2, 3, 5 and 6 are all required:** a Reject or Defer on any of them stops the cut-over, and the page is asked again. Steps 7 and 8 are optional; step 4 only reads. They run in this order, each read back on a `checks` page (`switch-over-checks`). `<home>` is the agent-office home.

| Step | Command | Undo |
|---|---|---|
| 0. Main checkout | Note `rev-parse HEAD` (the installed build's likely commit), then the Global Constraints update; read back `rev-parse HEAD` equals `origin/main` and contains PR 1's merge commit | None (fast-forward) |
| 1. Build and back up | Build from the main checkout (README build steps) first, so a failed build changes nothing; then the owner-file backups and the service backup (Global Constraints), which stops the service | If the service was stopped and step 2 never ran: `<svc>/bin/agent-office service install` (the database is untouched); delete the backup files |
| 2. Service | The new build's `agent-office service install`; read back `agent-office service status` (state starts with `running`), `sqlite3 <home>/agent-office.sqlite "PRAGMA user_version"` (expect the number of migrations in `crates/ao-core/src/db.rs` on `main`: 5 today), and that notifications still show (the README says a rebuilt helper may need switching on again) | Service undo (Global Constraints) |
| 3. Plugin | In the M4 check folder (Claude Code's plugin records name it): `claude plugin uninstall agent-office@agent-office --scope project`, `claude plugin marketplace remove agent-office --scope project`; then `claude plugin marketplace add <main checkout> --scope user`, `claude plugin install agent-office@agent-office --scope user`; the owner types `/reload-plugins` in the cut-over session (an agent can't); read back `claude plugin list` | `claude plugin uninstall agent-office@agent-office --scope user`, `claude plugin marketplace remove agent-office --scope user`; reinstall at project scope only if the owner asks |
| 4. Skill check | Compare the installed plugin's `skills/agent-office/SKILL.md` (install path from Claude Code's plugin records) with `git show origin/main:plugin/skills/agent-office/SKILL.md` | None (read only); a difference counts as a failure of step 3 |
| 5. Workflow skills | In personal-dev-workflow and work-dev-workflow: the page bullets (load the `agent-office` skill; ask in chat when `agent-office service status` doesn't start with `running`; Work Status and page removal point at that skill), "new `version`" in their plan steps (publish the same id again), and work-dev-workflow's "on It pages" ("on pages"); save the patches; read back with `diff` | `patch -R` with the saved patches |
| 6. Trial line | Add the Global Constraints section to `~/.claude/CLAUDE.md`; save the patch; read back | `patch -R` |
| 7. it-pages (if D1.11 holds) | Replace only its `description` with "Only for pages already open in It; never for a new question. New pages use the agent-office skill."; save the patch; read back | `patch -R` |
| 8. Board | The `agent-office` skill's create command for `work-status`, from the cut-over session; read back in the page list | `agent-office delete work-status --force` from the cut-over session, or delete it in the browser |
| 9. Start | Record the start and end dates, these read-backs and the first It snapshot (D2) in the Trial Log | None |

Sessions already open keep the skills they loaded; the trial line and the user-wide plugin reach new sessions and `/reload-plugins`. The `it` skill is left alone: it is It's own file, which It's updates may rewrite, and the trial line and the wider `agent-office` description outrank it.

### D2. Trial Log and Criteria (Group 2)

The "Trial Log" section below, kept on the `docs/switch-over-trial` branch by the session running the trial: start and end dates, the cut-over read-backs, each incident (date, what happened, the answer or page involved by id, the fix change if any), a daily It snapshot, the hardware checks, case 8 and a visual parity note per pattern. Other sessions report incidents to the owner, who passes them on; the trial session records them. A bug found during the week gets its own OpenSpec fix change and doesn't stop the trial unless an answer was lost. When a fix that changes the service or `plugin/` merges, the trial session (with the owner's yes) runs D1 step 0, builds, takes a service backup (Global Constraints), reinstalls the service with step 2's read-backs, refreshes the plugin (`switch-over` D4), repeats step 4 and records the read-back. Undo: the service undo; for the plugin, uninstall it at user scope until a fix or revert merges, then install again (answers stay held meanwhile and are taken with `agent-office take`).

**Daily It snapshot:** once a day, the trial session runs `it list` (as a user) and records each page's id, title and conversation. A page whose conversation's transcript (`~/.claude/projects/*/<session>.jsonl`) starts after the trial start counts as made by a new session. If `it list` doesn't show the conversation, the owner says whether the page was new work.

**Recommendation to retire needs all four** (`switch-over` D1.10):
1. No answer lost or delivered twice in agent-office during the week: no such incident in the Trial Log, and no unexplained problem in `~/Library/Logs/agent-office/service.log` since the start date: at the end, `grep -E " (ERROR|WARN) "` on the trial's lines; every `ERROR`, and every `WARN` other than a request refusal, is explained in the Trial Log. Pages and their answers are deleted as work closes, so the log and the Trial Log are the record.
2. No It page from a new session in any snapshot.
3. The owner's six patterns each used at least once in agent-office, or the owner says the missing ones don't matter.
4. No open bug that blocks a workflow.

### D3. M4 Leftovers (Group 2)

- **`sessions/` folder:** the owner, with the Claude app quit and no `claude` running, runs `ls -la ~/.claude/sessions` in Terminal before starting any session, and reports whether the folder exists and what it holds (names only). An agent can't run this check: its own session writes a file there. Answers whether Claude Code removes the folder when nothing is open (M4 D3).
- **Clock across a sleep, two cases** before one sleep of at least an hour, noting the time:
  - *Open session:* a session starts a background `agent-office wait` and publishes a page. After waking, the owner answers it. Record whether the `wait` returned and the answer was delivered once.
  - *Closed session:* another session publishes a page with an unattended request (the setting on) and ends. After waking, the owner answers it. Record whether a run started only after the quiet gap and handled the answer once.
  - Both: any store or lease errors in the service log since. Note the unattended-reopen setting before and put it back afterwards: with the plugin user-wide, it covers every session.
- **Case 8 (if `switch-over` D1.8 holds):** note the unattended-reopen setting first. In a test folder, a Code-tab session publishes a requested page and is archived in the app; the owner answers in the browser with unattended reopen on; record whether a run started and, on unarchiving, whether the app shows the run's turn. If the app keeps the process alive after archiving, record that and that no run started (the M4 wording). Put the setting back afterwards: with the plugin user-wide, it covers every session.

### D4. The Decision and Its Outcomes (Group 3)

An `options` page (`switch-over-retire`) at the end of the week, with the Trial Log summary, each criterion marked met or not, and a reminder that It's licence terms don't fit the owner's long-term use, so Keep It is time-limited: **Retire It**, **Extend a Week**, or **Keep It**.

- **Retire It.** First, `it list`: every page that isn't closed goes on the outcome's `decisions` page (`switch-over-outcome`), and the owner finishes or drops each; this change's It pages are deleted. Retire goes on only when no It page is waiting. Then the owner removes It (its app, service and add-on) the way It itself offers; agents don't run It's uninstaller. Then, with the owner's yes on that page and fresh backups (`<now>` = `~/.claude/backups/switch-over/<yyyy-mm-dd-hhmm>/`): check `claude plugin list` shows no `it-bridge` (if it does, stop and ask the owner); `mv ~/.claude/skills/it <now>/retired-it` and `mv ~/.claude/skills/it-pages <now>/retired-it-pages`; rewrite the trial line as a permanent one ("Publish pages with agent-office, the `agent-office` skill (`agent-office:agent-office`)."), saving the patch; read each back. Undo: move the two folders back and `patch -R` the line. The roadmap marks M5 Done.
- **Extend a Week.** A new end date in the Trial Log; group 2 repeats; then this decision again.
- **Keep It (rollback).** First, every agent-office page that isn't closed (the owner reads the browser's page list; apart from `work-status` and this change's `switch-over-*` pages, which task 4.4 deletes) goes on the outcome's `decisions` page, and the owner finishes or drops each; the plugin is uninstalled only when none is waiting, since without its hooks answers can't reach their sessions. Then, with the owner's yes and fresh backups: `patch -R` the trial line, the two workflow skills and (if step 7 ran) it-pages' description with the saved patches (a refused patch comes to the owner); uninstall the user-scope plugin and its marketplace (`switch-over` D4), since its skill claims page work, unless the owner asks to keep it; after the owner has seen it, delete the agent-office `work-status` board (`--force`, from the cut-over session or in the browser) so no stale board remains; read back. The README and the plugin spec still describe the user-scope install; the roadmap says so and a follow-up change is proposed. The roadmap marks M5 "Stopped: owner kept It".

### D5. Why a Change of Its Own

Plan review round 2 found that keeping `switch-over` open for the week would leave its new skill requirements out of `openspec/specs/`, so a fix change could only collide with them, and the main specs would say "project scope" while the machine ran user-wide. So `switch-over` archives with PR 1 and this records-only change carries the rest, archived with `--skip-specs` in its own PR at the end.

## Assumptions

- `switch-over` (PR 1) and `add-visual-identity` merge before group 1. If visual identity is abandoned, the owner says when the trial starts.
- The main checkout stays on `main` with no local changes; sessions work in worktrees.
- The owner's It service keeps running during the week for pages already open there, with its add-on on (`switch-over` D1.9).

## Risks / Trade-offs

- **It's add-on and the `it` skill keep pointing agents at It.** Mitigation: the trial line in the owner's global instructions, it-pages' narrowed description (D1.11), and the daily snapshot that catches any slip.
- **Sessions already open** keep their loaded skills and may publish to It until they end. Accepted: those pages live in It only, so no answer is doubled.
- **The cut-over session owns `work-status`.** Messages typed on the board go to it and wait as held answers once it ends. Accepted: the board is patched, not answered.
- **User-wide hooks run in every session.** They exit 0 on any error and do nothing for sessions without pages, but if the service hangs, each hook waits up to its give-up time on every tool call. Remedy: `claude plugin uninstall agent-office@agent-office --scope user`, then fix the service.
- **The main checkout as plugin source** changes the plugin if someone switches its branch. Accepted with the step-0 checks.

## Acceptance

Filled in as groups land: the cut-over read-backs (group 1), the Trial Log (group 2), the decision and its read-backs (group 3), PR 2 (group 4).

## Trial Log

Not started.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 2 (of the `switch-over` plan, which held this work as its groups 5–8) | Fresh plan reviewer | See `switch-over`'s Review Record, round 2 | Split into this change; step 0 updates the main checkout; required and optional steps; patches as undo; daily It snapshot; Retire lists every open It page first |
