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
- A week of real use with a written log, ending in the owner's decision to retire It or extend the trial.
- Fail forward (owner, 12/5/2026: "there is no going back, we will just fail forward"): nothing here is rolled back; a failed step or a bug is fixed and the work goes on.

**Non-Goals:**
- Moving pages already open in It. They finish there.
- Code or UI work. Bugs and visual gaps become their own changes.
- Running It's uninstaller, or reading anything of It's beyond what a user sees (clean room). The owner removes It.

## Global Constraints

- **Owner decisions:** `switch-over` design D1 (in `openspec/changes/archive/*-switch-over/design.md` after PR 1), including D1.9–D1.12, settled 12/5/2026.
- **Main checkout first.** Before any build, install or plugin refresh: `git -C <main checkout> fetch`; check that `git -C <main checkout> branch --show-current` is `main` and `status --porcelain` is empty (if not, stop and ask); `git -C <main checkout> merge --ff-only origin/main`; read back that `rev-parse HEAD` equals `rev-parse origin/main`.
- **Backups, as a record, not a way back:** before editing, copy `skills/personal-dev-workflow/SKILL.md`, `skills/work-dev-workflow/SKILL.md`, `skills/it-pages/SKILL.md` and `CLAUDE.md` into `~/.claude/backups/switch-over/<yyyy-mm-dd>/`, keeping relative paths; every read-back is a `diff` against them. Before every service install (cut-over and mid-trial), the README's upgrade step: `agent-office service uninstall` to stop it, then, in the agent-office home, `sqlite3 agent-office.sqlite ".backup agent-office.sqlite.pre-<yyyy-mm-dd-hhmm>-backup"`, so the data survives a broken migration while the fix goes forward; starting a fix from that copy needs the owner's yes.
- **Skill name:** the plugin's skill is named `agent-office` and is listed as `agent-office:agent-office`; every edited instruction gives both.
- **Trial line** in `~/.claude/CLAUDE.md`, a new section `## Pages (agent-office Trial)`: "Publish pages with agent-office (the `agent-office` skill, listed as `agent-office:agent-office`), not It, even where It's own instructions say otherwise. Pages already open in It finish there. Never ask the same thing in both tools. If agent-office isn't running or its skill is missing, ask in chat, but never re-ask a question already on an open agent-office page: wait for agent-office to be fixed; never start a page in It." Made permanent by the decision (D4).
- **Trial length:** 7 days from the cut-over read-back; dates as m/d/yyyy.
- **Work Status board:** as in `switch-over`'s Global Constraints, created with the command the `agent-office` skill gives.
- **Where this change's pages go:** before the trial starts (D1 step 9), on It (`switch-over-cutover`, `switch-over-checks`), or in chat when the owner says they are away from the machine; from the start, on agent-office (`switch-over-retire`, the outcome's `decisions` page `switch-over-outcome`, `switch-over-trial-pr`).
- Clean room (CLAUDE.md). No absolute local paths in the repo or commits (paths under `~` name the owner's machine layout). Commits unsigned. Every machine change needs the owner's yes and a read-back.

## Review Focus

1. **Fail forward.** A failed step stops, is reported and is fixed forward; nothing tells an agent to roll back.
2. **One tool per page.** Nothing here lets an agent ask the same thing in It and agent-office.
3. **Nothing outward without the owner's yes.**
4. **The criteria can be checked** from what the Trial Log records.

## Decisions

### D1. Cut-Over (Group 1)

One `decisions` page (`switch-over-cutover`) lists each step as its own ask, with its command. **If a step fails,** stop and report on `switch-over-checks`, find the cause, fix it forward (a fix change if it is in agent-office's code or plugin), and ask before running the step again, resuming at the command that failed; nothing is undone. Until a failed required step is fixed, the machine may be half switched (for example, the plugin user-wide while the workflow skills still point at It); that is accepted, since each page still lives in one tool. Notifications not showing after step 2 is not a failure until the owner has switched the helper on in System Settings › Notifications, as the README says, and it still doesn't show. Before the page is shown, one reviewer checks the before and after text of steps 5–7 (agent instructions every session reads). **Steps 0, 1, 2, 3, 5 and 6 are all required:** a Reject or Defer on any of them stops the cut-over, and the page is asked again. Steps 7 and 8 are optional; step 4 only reads. They run in this order, each read back on a `checks` page (`switch-over-checks`). `<home>` is the agent-office home.

| Step | Command and read-back |
|---|---|
| 0. Main checkout | The Global Constraints update; read back that `rev-parse HEAD` equals `origin/main` and contains PR 1's merge commit |
| 1. Build and back up | Build from the main checkout (README build steps) first, so a failed build changes nothing; then, once the reinstall gate (D2) holds, the backups (Global Constraints), which stop the service |
| 2. Service | The new build's `agent-office service install`; read back `agent-office service status` (state starts with `running`), `sqlite3 <home>/agent-office.sqlite "PRAGMA user_version"` (expect the number of migrations in `crates/ao-core/src/db.rs` on `main`: 5 today), and that notifications still show |
| 3. Plugin | In the M4 check folder (Claude Code's plugin records name it): `claude plugin uninstall agent-office@agent-office --scope project`, `claude plugin marketplace remove agent-office --scope project`; then `claude plugin marketplace add <main checkout> --scope user`, `claude plugin install agent-office@agent-office --scope user`; the owner types `/reload-plugins` in the cut-over session (an agent can't); read back `claude plugin list` |
| 4. Skill check | Compare the installed plugin's `skills/agent-office/SKILL.md` (install path from Claude Code's plugin records) with `git show origin/main:plugin/skills/agent-office/SKILL.md`; a difference counts as a failure of step 3 |
| 5. Workflow skills | In personal-dev-workflow and work-dev-workflow: the page bullets (load the `agent-office` skill; ask in chat when `agent-office service status` doesn't start with `running`; Work Status and page removal point at that skill), "new `version`" in their plan steps (publish the same id again), and work-dev-workflow's "on It pages" ("on pages"); read back with `diff` |
| 6. Trial line | Add the Global Constraints section to `~/.claude/CLAUDE.md`; read back with `diff` |
| 7. it-pages (D1.11) | Replace only its `description` with "Only for pages already open in It; never for a new question. New pages use the agent-office skill."; read back with `diff` |
| 8. Board | The `agent-office` skill's create command for `work-status`, from the cut-over session; read back in the page list |
| 9. Start | Record the start and end dates, these read-backs and the first It snapshot (D2) in the Trial Log |

Sessions already open keep the skills they loaded; the trial line and the user-wide plugin reach new sessions and `/reload-plugins`. The `it` skill is left alone: it is It's own file, which It's updates may rewrite, and the trial line and the wider `agent-office` description outrank it.

### D2. Trial Log and Criteria (Group 2)

The "Trial Log" section below, kept on the `docs/switch-over-trial` branch by the session running the trial: start and end dates, the cut-over read-backs, each incident (date, what happened, the answer or page involved by id, the fix change if any), a daily It snapshot, the hardware checks, case 8 and a visual parity note per pattern. Other sessions report incidents to the owner, who passes them on; the trial session records them. A bug found during the week gets its own OpenSpec fix change and doesn't stop the trial unless an answer was lost. When a fix that changes the service or `plugin/` merges, the trial session (with the owner's yes) runs D1 step 0, builds, takes the service backup (Global Constraints), reinstalls the service with step 2's read-backs, refreshes the plugin (`switch-over` D4), repeats step 4 and records the read-back. **Reinstall gate:** it runs only when no row in the page list shows Running Unattended, and no Waiting page belongs to a session that is still open. The page list can't tell an ended session from an idle one, so the owner checks each Waiting row's session in the Claude app or Terminal by the row's label, counting it as open when unsure; if the gate doesn't hold, the reinstall waits (the owner may end sessions to clear it). The gate runs from the Waiting-row check to the reinstall read-back; the chat ask says so. Pages of ended sessions are answered only after it, never during it, since an answer could start an unattended run. The last step before the stop is the whole gate again, with the owner confirming in chat that no row shows Running Unattended. The owner's yes for the reinstall is asked in chat, so the ask itself never holds the gate. Accepted: an answer given before the gate could still start a run in the seconds before the stop; the restart ends it and its answers are delivered again with the cut-off note. Held answers of sessions that have ended don't block: they stay in the database and survive the reinstall. A page is never deleted to clear the gate. If it goes wrong, the next fix goes forward the same way; meanwhile, sessions with an open page don't ask its question in chat, and once the service is back each owning session acts on its page as usual.

**Daily It snapshot:** once a day, the trial session runs `it list` (as a user) and records each page's id, title and conversation. A page whose conversation's transcript (`~/.claude/projects/*/<session>.jsonl`) starts after the trial start counts as made by a new session. If `it list` doesn't show the conversation, the owner says whether the page was new work.

**Retire It needs all four** (`switch-over` D1.10); otherwise the trial extends and the gaps are fixed forward:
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

An `options` page (`switch-over-retire`) at the end of the week, with the Trial Log summary and each criterion marked met or not: **Retire It** (offered only when all four are met) or **Extend a Week**. There is no Keep It outcome (fail forward, owner 12/5/2026).

- **Retire It.** First, `it list`: every page that isn't closed goes on the outcome's `decisions` page (`switch-over-outcome`), and the owner finishes or drops each; this change's It pages are deleted. Retire goes on only when no It page is waiting. Then the owner removes It (its app, service and add-on) the way It itself offers; agents don't run It's uninstaller. Then, with the owner's yes on that page: check `claude plugin list` shows no `it-bridge` (if it does, stop and ask the owner); `mv ~/.claude/skills/it ~/.claude/backups/switch-over/<yyyy-mm-dd-hhmm>/retired-it` and the same for `it-pages` (`retired-it-pages`); rewrite the trial line as a permanent one ("Publish pages with agent-office, the `agent-office` skill (`agent-office:agent-office`)."); read each back. The roadmap marks M5 Done.
- **Extend a Week.** The open gaps go into the Trial Log with their fix changes, and earlier incidents are marked fixed once their fix is installed (task 2.3), or closed by the owner with a reason in the Trial Log when no fix is needed. The extension is judged on its own week: a new start and end date, its own snapshots, and criteria 1 and 2 checked over that week only (the log check from its start date; for criterion 2, only It pages first seen in that week's snapshots, by a session started after the original cut-over; each week's last snapshot is taken right before its decision page). An earlier incident keeps criterion 1 unmet until its fix is installed (task 2.3) or the owner closes it. It repeats tasks 2.1–2.3 and 2.8; the M4 checks and parity notes (2.4–2.7) aren't run again unless one is still open. Then this decision again.

### D5. Why a Change of Its Own

Plan review round 2 found that keeping `switch-over` open for the week would leave its new skill requirements out of `openspec/specs/`, so a fix change could only collide with them, and the main specs would say "project scope" while the machine ran user-wide. So `switch-over` archives with PR 1 and this records-only change carries the rest, archived with `--skip-specs` in its own PR at the end.

### D6. Close-Out (Owner, 12/17/2026, in Chat)

The week wasn't run as written. After the cut-over, nothing more went into the Trial Log: no daily It snapshot, no incident entries, none of the D3 checks and no parity notes. The records branch named in D2 was never pushed, and the repo was later re-created as a public repo with new history. The decision was taken on 12/17/2026, 12 days after the cut-over, from the evidence still available. That evidence is in the Trial Log under Trial Week. The owner approved all three of these in chat:

1. **Retire It.** Criteria 1, 3 and 4 are met on that evidence. Criterion 2, no It page from a session started after the cut-over, rests on the owner's word, because since 12/11/2026 agents no longer look at It (AGENTS.md). The D4 Retire steps run with three differences, each recorded under Retire It in the Trial Log. At the owner's word, the agent ran It's own removal command instead of leaving it to the owner (a Non-Goal of this change). It's leftover folder was moved to the Trash. Both workflow skills drop the clause that sent agents to it-pages for pages already open in It, because neither It nor it-pages remains.
2. **Unrun checks are recorded as not run.** The daily snapshots and the parity notes are dropped. The parity notes relied on the It reference, which was withdrawn on 12/11/2026. The three M4 leftovers (D3) go into the architecture overview's Known Gaps as one entry, so they aren't lost.
3. **The Work Status board stays with the session that created it at the cut-over.** That session is archived when this change closes, not deleted. Moving the board to another session would mean publishing `work-status` again, which the skill forbids.

## Assumptions

- `switch-over` (PR 1) and `add-visual-identity` merge before group 1. If visual identity is abandoned, the owner says when the trial starts.
- The main checkout stays on `main` with no local changes; sessions work in worktrees.
- The owner's It service keeps running during the week for pages already open there, with its add-on on (`switch-over` D1.9).

## Risks / Trade-offs

- **It's add-on and the `it` skill keep pointing agents at It.** Mitigation: the trial line in the owner's global instructions, it-pages' narrowed description (D1.11), and the daily snapshot that catches any slip.
- **Sessions already open** keep their loaded skills and may publish to It until they end. Accepted: those pages live in It only, so no answer is doubled.
- **The cut-over session owns `work-status`.** Messages typed on the board go to it and wait as held answers once it ends. Accepted: the board is patched, not answered.
- **User-wide hooks run in every session.** They exit 0 on any error and do nothing for sessions without pages, but if the service hangs, each hook waits up to its give-up time on every tool call. Remedy: fix the service forward.
- **The main checkout as plugin source** changes the plugin if someone switches its branch. Accepted with the step-0 checks.

## Acceptance

- Cut-over read-backs: Trial Log, Cut-Over (12/5/2026).
- Trial week and criteria: Trial Log, Trial Week and Criteria (recorded 12/17/2026; D6).
- Decision: Retire It (D6). Its read-backs are in the Trial Log under Retire It.
- `openspec validate --all --strict` and `sh scripts/docs/check-links.sh` pass on the close-out branch.

## Trial Log

**Trial:** 12/5/2026 to 12/12/2026. It started at the cut-over read-back, 12/5/2026 at 3:10 PM local time (21:10 UTC).

The cut-over entries were written on 12/5/2026 in a commit that was never pushed, and are carried over here unchanged. Commit ids and PR numbers in them refer to the repo's history before it was re-created as a public repo.

### Cut-Over (12/5/2026)

The owner was remote, so each ask was made in chat. The owner approved steps 0–8 ("Approve all"). The before and after text for steps 5–7 was reviewed by one fresh reviewer, with 0 material findings. Two minor notes were recorded: it-pages' body still speaks of It, which is expected because step 7 changes only its description; and nothing covers an It page's answer arriving in agent-office.

**Reinstall gate:** agent-office had no pages, no open runs and no held answers. This was checked when the ask was made and again just before the stop.

| Step | Read-Back |
|---|---|
| 0. Main checkout | Clean, on `main`; fast-forwarded c23500d → 471552f; `HEAD` equals `origin/main` and contains PR 12's merge commit |
| 1. Build and back up | Web UI and release build passed. Instruction files were copied to `~/.claude/backups/switch-over/2026-12-05/` and `cmp` matched. The service was stopped. `agent-office.sqlite.pre-2026-12-05-1509-backup` passed `integrity_check` (`ok`) and is at schema 5 |
| 2. Service | `service install` from the new build. Status `running` (pid 30397), `user_version` 5. The installed binary equals the build, and the CLI link points at it. The notifier helper is installed and registered with LaunchServices. Whether a notification actually shows can't be seen remotely, so it is checked on the first real page. The service log shows a clean start on port 4790 |
| 3. Plugin | Project-scope copy and marketplace removed from the M4 check folder. Marketplace added and plugin installed at user scope from the main checkout. `claude plugin list` shows `agent-office@agent-office` at scope user, enabled, read from the main checkout's `plugin/`. `/reload-plugins` is left to the owner, in the cut-over session |
| 4. Skill check | Installed copy at commit 471552f: `SKILL.md` and all 8 example files are identical to `origin/main` |
| 5. Workflow skills | personal-dev-workflow and work-dev-workflow edited. `diff` against the backups equals the reviewed diff |
| 6. Trial line | `## Pages (agent-office Trial)` added to `~/.claude/CLAUDE.md`. `diff` equals the reviewed diff |
| 7. it-pages | Only the `description` was replaced. `diff` equals the reviewed diff, and the front matter parses |
| 8. Board | `work-status` created (version 1, `took_over_from` null) by the cut-over session. Row `switch-over-trial` added (revision 2) |

### It Snapshots

**12/5/2026 (cut-over), first snapshot:** 15 pages from 7 conversations, all made before the trial started, so none counts against criterion 2. The page list is not kept here because it named the owner's other work.

### Trial Week (12/5/2026 to 12/17/2026)

Recorded at the close-out on 12/17/2026. No daily entries were kept during the week (D6).

Counts are from the service's database and log, read on 12/17/2026.

- **Use:** agent-office carried the owner's page work throughout. 263 pages were deleted after the cut-over, 20 of them checks pages. On 12/17 the live pages were 7 decisions, 20 draft, 3 options, 3 plan, 6 report, 4 block pages and the board.
- **Service log:** 2,880 lines since the cut-over, with no `ERROR`. Of the `WARN` lines, 2,110 are request refusals: `not_found` on page reads and deletes of pages that no longer exist, `unauthorized` browser sessions, and `invalid_data` on publish, patch and reply. The one other line is a notifier helper failure (code 5) on the test page `notifier-icon-check-3`, made during the notifier icon work (PR 28 of the earlier repo).
- **Incidents:** none reported as an answer lost or delivered twice. The duplicate-send risk found in `keep-submitted-answers` was a display limit in the browser, fixed by `match-answers-by-client-id`. It was not a lost or doubled delivery.
- **It snapshots:** only the cut-over's.
- **D3 checks and parity notes:** not run (D6.2).

### Criteria (12/17/2026)

| Criterion | Result |
|---|---|
| 1. No answer lost or delivered twice | Met: no incident, no `ERROR`, and every `WARN` is explained above |
| 2. No It page from a new session | The owner's word (D6.1); agents no longer look at It |
| 3. All six patterns used in agent-office | Met: options, decisions, plan, draft, checks and work, plus reports and block pages |
| 4. No open bug that blocks a workflow | Met |

### Decision

**Retire It** (owner, 12/17/2026, in chat; D6).

### Retire It (12/17/2026)

The order follows D4, with what changed on the day noted. The owner approved the Retire steps in chat with the decision.

| Step | Read-Back |
|---|---|
| Open It pages | The owner deleted every It page |
| Claude Code add-on | The owner ran `claude plugin uninstall it-bridge@it --scope user` and `claude plugin marketplace remove it`. `claude plugin list` no longer shows `it-bridge`, and the marketplace list has no `it` |
| It's app and service | At the owner's word, the agent ran `it uninstall --yes`, It's own removal command (D4 had left this to the owner). It reported the service stopped and no longer starting by itself, its add-on removed, and its PATH line taken out of the shell profile. It left its folder because two files were in it: a copy of its binary and a note. That folder was moved to the Trash, not deleted. Afterwards no launchd job for It remained and the folder no longer existed |
| `it` skill | Already removed by It's uninstaller, so there was nothing to move |
| `it-pages` skill | Moved to `~/.claude/backups/switch-over/2026-12-17-0707/retired-it-pages` |
| Permanent line | The `CLAUDE.md` trial section was replaced with `## Pages`: "Publish pages with agent-office, the `agent-office` skill (`agent-office:agent-office`)." `diff` against the backup shows only those two lines |
| Workflow skills | The It clause was removed from personal-dev-workflow and work-dev-workflow. `diff` against the backups shows one changed line in each, and the new lines don't mention It |
| Work Status | The `switch-over-trial` row is set to Closed. This change left no `switch-over-*` pages |

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 2 (of the `switch-over` plan, which held this work as its groups 5–8) | Fresh plan reviewer | See `switch-over`'s Review Record, round 2 | Split into this change; step 0 updates the main checkout; required and optional steps; patches as undo; daily It snapshot; Retire lists every open It page first |
| Owner (12/5/2026) | Plan approval | Approved with D1.9–D1.11 as recommended, except "there is no going back, we will just fail forward" | Undo steps, rollback and the Keep It outcome removed; backups kept as a record and for read-backs; failures are fixed forward |
