# Proposal: Switch-Over Trial

## Why

`switch-over` lands the page link, the owner's page patterns in the plugin's `agent-office` skill and the user-scope install, and is archived with its PR, so its requirements are in `openspec/specs/` while the week runs and a fix change can modify them. What it can't do in a PR is the switch itself: change the owner's machine, use agent-office for real for a week beside It, and end with the owner's call on retiring It ([approved design](https://github.com/jedibatman/agent-office/blob/503d8ee/docs/specs/2026-12-03-agent-office-design.md), M5). This change holds that work and its record.

**Goal:** every new page goes to agent-office for a week, each page lives in exactly one tool, and the week ends with It retired, or the trial extended while gaps are fixed forward (owner, 12/5/2026: no going back).

## What Changes

- **Cut-over (machine changes, each with the owner's yes).** Update the main checkout to `origin/main`; back up the database and the owner's files as a record; reinstall the service; install the plugin user-wide; point the owner's workflow skills (personal-dev-workflow, work-dev-workflow) at the `agent-office` skill; add a trial line to the owner's global instructions; narrow it-pages' description (if the owner agrees); start an agent-office Work Status board.
- **A one-week trial.** New pages go to agent-office; pages already open in It finish there. Incidents, a daily It page snapshot, the M4 hardware checks (the `sessions/` folder with nothing open, clocks across a sleep), case 8 of the M4 hands-on check and a visual parity note are recorded in a Trial Log.
- **The owner's decision.** At the end, a decision page with the Trial Log and the criteria: retire It, or extend a week and fix the gaps forward. Nothing is rolled back.

## Capabilities

None: this change records machine steps, the trial and a decision, and changes no requirement (`skip_specs: true`). Fixes found during the trial are their own changes.

## Impact

- **Repo:** this change's `design.md` (Trial Log, read-backs, decision), `docs/roadmap.md` (M5 row and section), the `README.md` status line.
- **Outside the repo (owner's yes, read back):** the installed service, Claude Code's user-scope plugins, edits to two workflow skills, it-pages' description and the global `CLAUDE.md`, a new agent-office `work-status` page; at retirement, the `it` and `it-pages` skills.
- **Ordering:** after `switch-over` (PR 1) and `add-visual-identity` merge (owner's pick on when the trial starts).
- **One pull request** at the end, which archives this change with `--skip-specs`.
