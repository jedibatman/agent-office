# Tasks: Switch Over

Groups 0–3 are code and docs, worked test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Rust tests use a temporary home and port 0. Groups 5–7 change the owner's machine: each step runs only after the owner's yes on its page and is read back. See `design.md` for constants, decisions and interfaces. Groups run in order.

"The acceptance commands" means, from the repo root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `openspec validate switch-over --strict`.

## 0. Start After the Fix and Visual Identity

Review tier: T1 (merge and spec re-sync, no new behaviour).

- [ ] 0.1 Confirm on `origin/main` that `fix-print-mode-wait` is archived (`openspec list --all --json`) and, per D1.5, that `add-visual-identity` is merged; if not, stop: this change waits. Merge `origin/main` into `feat/switch-over` with one merge commit, keeping both sides' rows in `docs/roadmap.md`
- [ ] 0.2 Compare the MODIFIED `openspec/changes/switch-over/specs/cli/spec.md` "Publish Command" word for word with the merged `openspec/specs/cli/spec.md`: it must equal the merged text plus only the `url` field, the pointer to "Publish Prints the Page Link" and the `url` in the `publish_prints_version` scenario. Check that "Project-Scope Install During M3" still exists in `openspec/specs/claude-code-plugin/spec.md` for the REMOVED delta. Fix any drift; run `openspec validate switch-over --strict` and expect PASS
- [ ] 0.3 Baseline: run the acceptance commands; record any failure that also fails on `origin/main` as pre-existing under Acceptance in `design.md`
- [ ] 0.4 Commit "Bring in main and re-sync the switch-over deltas"

## 1. Page Link From publish

Review tier: T2 (the output of a shipped CLI command).

- [ ] 1.1 Write the failing tests in `crates/agent-office/tests/cli.rs`: `publish_prints_page_url` (asserts `url` equals `http://127.0.0.1:<port>/pages/p1` with the port from the test service's `service.json`, and has no `#pair=`) and `publish_url_is_null_without_service_json` (removes `service.json` from the running service's home, publishes, expects exit 0, `url: null`, and the page readable over the socket). Update the exact-output asserts in `publish_prints_version` and any other test that compares the whole `publish` line to include `url`. Run `cargo test -p agent-office --test cli publish` and expect FAIL
- [ ] 1.2 In `crates/agent-office/src/cli/publish.rs`, after the reply, read the port with the same `service.json` reader `crates/agent-office/src/cli/open.rs` uses (move `service_port` to `crates/agent-office/src/cli/mod.rs` as `pub(crate)` and call it from both), and emit `url` per `design.md` D3; an `Err` gives `null`. Verify `cargo test -p agent-office` passes
- [ ] 1.3 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [ ] 1.4 Commit "Print the page link from publish"

## 2. The office-pages Skill

Review tier: T1 (a new skill file and examples; tests only).

- [ ] 2.1 Write the failing tests in new `crates/agent-office/tests/pages_skill.rs`: `office_pages_skill_has_front_matter_and_examples`, `office_pages_examples_publish` (starts a service on a temporary home with `tests/common`, runs `agent-office publish --id ex-<type> --type <type> --title "Example" --data <file>` for each type, with `--state <type>.state.json` for checks and work; expects exit 0 and version 1; reads the checks and work pages' state back over the socket and compares it with the example), `office_pages_skill_says_when_to_use_a_page`, `office_pages_skill_covers_publishing`, `office_pages_skill_states_answer_rules`, `office_pages_skill_states_approval_rules`, `office_pages_skill_covers_work_status`, `office_pages_skill_covers_lifecycle_and_rules`, each with the phrases in `openspec/changes/switch-over/specs/pages-skill/spec.md`. The README check in the first test waits for group 3; mark only that assert to be added in 3.1. Run `cargo test -p agent-office --test pages_skill` and expect FAIL
- [ ] 2.2 Write `skills/office-pages/SKILL.md` from the owner's it-pages skill (`~/.claude/skills/it-pages/SKILL.md`, the owner's own work) and `design.md` D2, in our own words: front matter; When to Use a Page; Patterns (a table of the six types, what each is for and what its answer data holds, pointing at the plugin's agent-office skill for full shapes); Publishing (command, ids, rounds, `url`, never `agent-office open` unless asked, answering on the page); Reading What Comes Back (answer and approval rules); Work Status Board; Page Lifecycle; Page Rules. No It commands, no kit page
- [ ] 2.3 Write `skills/office-pages/examples/{options,decisions,plan,draft,checks,work}.data.json` and `{checks,work}.state.json`, adapted from the it-pages examples to agent-office's shapes (no `pattern` or `version` fields; checks steps and work rows in state); `work.state.json` has `{"items": {}}`. Verify `cargo test -p agent-office --test pages_skill` passes
- [ ] 2.4 Commit "Add the office-pages skill"

## 3. User-Wide Plugin and Skill Install in the README

Review tier: T1 (docs and their tests).

- [ ] 3.1 In `crates/agent-office/tests/plugin_files.rs`, replace `readme_gives_project_scope_install` with `readme_gives_user_scope_install` (phrases in `openspec/changes/switch-over/specs/claude-code-plugin/spec.md`); add the `skills/office-pages/` README assert to `office_pages_skill_has_front_matter_and_examples`. Run `cargo test -p agent-office --test plugin_files --test pages_skill` and expect FAIL
- [ ] 3.2 In `README.md`, rewrite "Install the Claude Code Plugin (Test Folder)" as "Install the Claude Code Plugin" per `design.md` D4 (remove a project-scope copy first; user-scope commands from the main checkout; `/reload-plugins` for open sessions; going back with the uninstall command), and add "Install the Pages Skill" with the `rsync` command from Global Constraints. Leave the README's other sections alone. Verify the two test files pass
- [ ] 3.3 Run the acceptance commands; expect PASS
- [ ] 3.4 Commit "Install the plugin user-wide and document the pages skill"

## 4. First Pull Request

- [ ] 4.1 Branch review at T2 (the highest group tier) per the workflow; fix material findings until "No further material findings"; log each round in the Review Record
- [ ] 4.2 Update `docs/roadmap.md` (M5 row only): status "In progress: code and skill merged; trial next". Commit "Mark M5 in progress"
- [ ] 4.3 Show the PR text on a `draft` page (`switch-over-pr`); its summary says the change stays active until the trial ends. On approval: re-run the overlap check, push, open, merge with a merge commit, delete the remote branch, read back

## 5. Cut-Over

Each step runs only after the owner approves it on the `decisions` page `switch-over-cutover` (`design.md` D5, with each step's undo), and is read back on the `checks` page `switch-over-checks`. Work on branch `docs/switch-over-trial` from `main` after PR 1.

- [ ] 5.1 Back up the database and the three owner files (Global Constraints); read back the backup files' sizes and `PRAGMA integrity_check`
- [ ] 5.2 Rebuild from `main` (README build steps) and `service install`; read back `agent-office service status` and the schema version
- [ ] 5.3 Remove the project-scope plugin from the M3 test folder; install user-wide from the main checkout; read back `claude plugin list`
- [ ] 5.4 Install `skills/office-pages/` into `~/.claude/skills/office-pages/`; read back with `diff -r`
- [ ] 5.5 Edit the page bullets in `~/.claude/skills/personal-dev-workflow/SKILL.md` and `~/.claude/skills/work-dev-workflow/SKILL.md` exactly as the cut-over page showed; read back with `diff` against the backups
- [ ] 5.6 Add the trial line to `~/.claude/CLAUDE.md`; read back
- [ ] 5.7 Create the agent-office `work-status` page (Global Constraints); read back
- [ ] 5.8 Record the start date, end date and every read-back under "Trial Log" in `design.md`; commit "Record the switch-over cut-over"

## 6. Trial Week

- [ ] 6.1 Keep the Trial Log (`design.md` D6): each incident as it is reported, with its fix change if any; commit as entries land
- [ ] 6.2 The `sessions/` folder check (D7); record it
- [ ] 6.3 The clock-across-a-sleep check (D7); record it
- [ ] 6.4 Case 8 (D7), if D1.8 holds; record it, or record that the owner dropped it
- [ ] 6.5 At the end: check criterion D6.2 with `it list` (pages created after the start date) and mark each criterion met or not in the Trial Log

## 7. Decision

- [ ] 7.1 Publish the `options` page `switch-over-retire` (`design.md` D9) with the Trial Log summary and the criteria; record the owner's answer and date in `design.md`
- [ ] 7.2 Carry out the chosen outcome's steps (D9) on a `decisions` page, each read back; for Extend a Week, set the new end date and go back to group 6
- [ ] 7.3 Commit "Record the switch-over decision"

## 8. Close

- [ ] 8.1 `docs/roadmap.md` (M5 row and section only): Done, linking the archived change and the decision; `README.md` status line names M5. Commit "Mark M5 done"
- [ ] 8.2 Archive: `openspec archive switch-over --yes`, then `openspec validate --all --strict`; confirmation pass over the archive commit
- [ ] 8.3 PR 2 per the workflow (draft page, then push, open, merge, read back)
- [ ] 8.4 Delete every page this change made (`switch-over-*` in both tools); set the Work Status row to Closed

## Acceptance

- [ ] The acceptance commands pass at the end of groups 1–3 and after 8.2
- [ ] Cut-over read-backs, Trial Log, criteria and decision recorded in `design.md`
- [ ] PR 1 and PR 2 merged and read back
