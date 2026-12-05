# Proposal: Switch Over

## Why

M0–M4 and the UX polish are merged: agent-office can publish every page type the owner's it-pages skill uses, deliver answers to open, idle and closed sessions, and tidy its pages. Agents still publish to It, because the owner's it-pages skill and the workflow skills built on it tell them to, and the agent-office plugin is installed only in one test folder. M5 moves the owner's real work onto agent-office for a week, beside It, and ends with the owner's call on retiring It ([approved design](../../../docs/specs/2026-12-03-agent-office-design.md), "Living Alongside It During the Switch" and M5).

**Goal (M5, with `switch-over-trial`):** every new page goes to agent-office for a week, each page lives in exactly one tool, and the week leaves the owner a recorded basis to retire It, extend the trial or keep It.

## What Changes

- **Page link from `publish`.** `agent-office publish` also prints `url`, the page's browser link built from the running service's port, so agents can give the owner the link every time, as the it-pages rules ask.
- **One pages skill: the plugin's `agent-office` skill.** The owner's it-pages skill is rewritten into the plugin's existing `agent-office` skill (owner, 12/5/2026: "just be called agent-office"): when to use a page, the six patterns with example data, the approval and provenance rules, the shared Work Status row, page lifecycle and page rules, beside the mechanics it already has. It ships with the plugin, so the user-wide install delivers it. it-pages stays for pages already open in It (with its description narrowed for the trial, if the owner agrees) and is removed if It retires.
- **User-wide plugin.** The plugin moves from project scope in a test folder to user scope, from the main checkout, so every session gets the hooks and the agent-office skill.
- **The switch itself is its own change.** The cut-over of the owner's machine, the one-week trial (with the M4 leftovers) and the owner's decision on retiring It are planned now as `switch-over-trial` (records only), which lands active with this change's PR and closes with its own.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cli`: `publish` prints the page's `url`.
- `claude-code-plugin`: the plugin is installed user-wide from M5 (replaces "Project-Scope Install During M3"); its skill gains the owner's page patterns, examples, approval rules, Work Status board and page rules.

## Impact

- **Code:** `crates/agent-office/src/cli/publish.rs`; tests in `crates/agent-office/tests/{cli,plugin_files}.rs`.
- **Plugin:** `plugin/skills/agent-office/SKILL.md` (new sections, wider description), new `plugin/skills/agent-office/examples/*.json`.
- **Docs:** `README.md` (user-scope plugin), `docs/roadmap.md` (M5 row and section).
- **Outside the repo:** none in this change; `switch-over-trial` holds every machine step.
- **Ordering:** after `fix-print-mode-wait` (same plugin spec and skill) and `add-visual-identity` (same `README.md` and `docs/roadmap.md`; owner's pick on when the trial starts) merge.
- **Two pull requests:** this change's (code, skill, docs, archived on its branch, with `switch-over-trial` added active), then `switch-over-trial`'s at the end of the trial.
