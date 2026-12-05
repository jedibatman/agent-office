# Tasks: Switch Over

Groups 0–3 are code and docs, worked test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Rust tests use a temporary home and port 0. Groups 5–7 change the owner's machine: each step runs only after the owner's yes on its page and is read back. See `design.md` for constants, decisions and interfaces. Groups run in order.

"The acceptance commands" means, from the repo root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `openspec validate switch-over --strict` (`openspec validate --all --strict` once the change is archived).

## 0. Start After the Fix and Visual Identity

Review tier: T1 (merge and spec re-sync, no new behaviour).

- [ ] 0.1 Confirm on `origin/main` that `fix-print-mode-wait` is archived (`openspec list --all --json`); if not, stop. Merge `origin/main` into `feat/switch-over` with one merge commit, keeping both sides' rows in `docs/roadmap.md` (if `add-visual-identity` has merged, this brings it in; if not, groups 1–4 go ahead and group 5 waits for it, D1.5)
- [ ] 0.2 Compare the MODIFIED `openspec/changes/switch-over/specs/cli/spec.md` "Publish Command" word for word with the merged `openspec/specs/cli/spec.md`: it must equal the merged text plus only the `url` field, the pointer to "Publish Prints the Page Link" and the `url` in the `publish_prints_version` scenario. Check that "Project-Scope Install During M3" still exists in `openspec/specs/claude-code-plugin/spec.md` for the REMOVED delta. Fix any drift; run `openspec validate switch-over --strict` and expect PASS
- [ ] 0.3 Baseline: run the acceptance commands; record any failure that also fails on `origin/main` as pre-existing under Acceptance in `design.md`
- [ ] 0.4 Commit "Bring in main and re-sync the switch-over deltas"

## 1. Page Link From publish

Review tier: T2 (the output of a shipped CLI command).

- [ ] 1.1 Write the failing tests in `crates/agent-office/tests/cli.rs`: `publish_prints_page_url` (asserts `url` equals `http://127.0.0.1:<port>/pages/p1` with the port from the test service's `service.json`, and has no `#pair=`) and `publish_url_is_null_without_service_json` (removes `service.json` from the running service's home, publishes, expects exit 0, `url: null`, and the page readable over the socket). Update the exact-output asserts in `publish_prints_version` and any other test that compares the whole `publish` line to include `url`. Run `cargo test -p agent-office --test cli publish` and expect FAIL
- [ ] 1.2 In `crates/agent-office/src/cli/publish.rs`, after the reply, read the port with the same `service.json` reader `crates/agent-office/src/cli/open.rs` uses (move `service_port` to `crates/agent-office/src/cli/mod.rs` as `pub(crate)` and call it from both; `publish::run` gains the home, passed as `&home` from `dispatch`), and emit `url` per `design.md` D3; an `Err` gives `null`. Verify `cargo test -p agent-office` passes
- [ ] 1.3 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [ ] 1.4 Commit "Print the page link from publish"

## 2. Page Patterns in the agent-office Skill

Review tier: T2 (the skill decides when agents make outside writes).

- [ ] 2.1 Write the failing tests. In `crates/agent-office/tests/plugin_files.rs`: `skill_has_page_examples`, `skill_says_when_to_use_a_page`, `skill_covers_links_and_page_replies`, `skill_states_approval_rules`, `skill_covers_work_status_board`, `skill_covers_page_lifecycle_and_rules`, each with the phrases in `openspec/changes/switch-over/specs/claude-code-plugin/spec.md`; keep every existing skill test passing. In `crates/agent-office/tests/cli.rs`: `plugin_skill_examples_publish` (for each type, `agent-office publish --id ex-<type> --type <type> --title "Example" --data <file>`, with `--state <type>.state.json` for checks and work; expects exit 0 and version 1; reads the checks and work pages' state back over the socket and compares it with the example). Run `cargo test -p agent-office --test plugin_files --test cli skill` and expect FAIL
- [ ] 2.2 In `plugin/skills/agent-office/SKILL.md`, widen the `description` to cover what it-pages triggered on (comparing options, approving changes, plan reviews, drafts before posting, watching checks, the Work Status board), and add, in our own words from the owner's it-pages skill (`~/.claude/skills/it-pages/SKILL.md`, the owner's own work) and `design.md` D2: When to Use a Page; Page Patterns (the six types, what each is for, pointing at `examples/`); Rounds, Links and Replies; Approval Rules (beside the existing Answer Rules, not repeating them); Work Status Board; the lifecycle and page rules not already in Remove Pages When Done and Page Rules. No It commands, no kit page
- [ ] 2.3 Write `plugin/skills/agent-office/examples/{options,decisions,plan,draft,checks,work}.data.json` and `{checks,work}.state.json`, adapted from the it-pages examples to agent-office's shapes (no `pattern` or `version` fields; checks steps and work rows in state); `work.state.json` has `{"items": {}}`. Verify `cargo test -p agent-office --test plugin_files --test cli` passes
- [ ] 2.4 Commit "Add the owner's page patterns to the agent-office skill"

## 3. User-Wide Plugin in the README

Review tier: T1 (docs and their tests).

- [ ] 3.1 In `crates/agent-office/tests/plugin_files.rs`, replace `readme_gives_project_scope_install` with `readme_gives_user_scope_install` (phrases in `openspec/changes/switch-over/specs/claude-code-plugin/spec.md`). Run `cargo test -p agent-office --test plugin_files` and expect FAIL
- [ ] 3.2 In `README.md`, rewrite "Install the Claude Code Plugin (Test Folder)" as "Install the Claude Code Plugin" per `design.md` D4 (remove a project-scope copy first; user-scope commands from the main checkout; `/reload-plugins` for open sessions; going back with the uninstall command). Leave the README's other sections alone. Verify `cargo test -p agent-office --test plugin_files` passes
- [ ] 3.3 Run the acceptance commands; expect PASS
- [ ] 3.4 Commit "Install the plugin user-wide"

## 4. First Pull Request

Review tier: T2 for the whole branch (the highest group tier).

- [ ] 4.1 Branch review at T2 per the workflow; fix material findings until "No further material findings"; log each round in the Review Record
- [ ] 4.2 Update `docs/roadmap.md` (M5 row only): status "In progress: code and skill merged; trial next". Commit "Mark M5 in progress"
- [ ] 4.3 Show the PR text on a `draft` page (`switch-over-pr`); its summary says the change stays active until the trial ends. On approval: re-run the overlap check, push, open, merge with a merge commit, delete the remote branch, read back

## 5. Cut-Over

Review tier: no code. One reviewer checks the before and after text of D5 steps 5–7 before the cut-over page is shown. Each step runs only after the owner approves it on the `decisions` page `switch-over-cutover` (`design.md` D5, with its command and undo), and is read back on the `checks` page `switch-over-checks`. Starts only once `add-visual-identity` has merged (D1.5) and PR 1 has merged. Work on branch `docs/switch-over-trial` from `main`.

- [ ] 5.1 Write the exact before and after text for D5 steps 5–7; one fresh reviewer checks it against `design.md` D1, D2 and the Global Constraints; fix material findings
- [ ] 5.2 Publish `switch-over-cutover` with D5's steps (command and undo each, and the reviewed text); record the owner's answer
- [ ] 5.3 Run the approved D5 steps 1–8 in order, each read back on `switch-over-checks`
- [ ] 5.4 D5 step 9: record the start date, end date, every read-back and the It page start record under "Trial Log" in `design.md`; commit "Record the switch-over cut-over"

## 6. Trial Week

Review tier: none until PR 2 (records only); fixes are their own changes.

- [ ] 6.1 Keep the Trial Log (`design.md` D6): each incident as it is reported, with its fix change if any; commit as entries land
- [ ] 6.2 After any fix merges that changes the service or `plugin/`: rebuild, `service install`, refresh the plugin (D4), read back, log it (the owner's yes first)
- [ ] 6.3 The `sessions/` folder check (D7), run by the owner; record it
- [ ] 6.4 The clock-across-a-sleep check (D7); record it
- [ ] 6.5 Case 8 (D7), if D1.8 holds, putting the unattended-reopen setting back afterwards; record it, or record that the owner dropped it
- [ ] 6.6 A visual parity note per pattern in the Trial Log (`docs/reference/it-ux.md` §12, page patterns row); gaps become their own changes
- [ ] 6.7 At the end: check criterion D6.2 against the start record and mark each criterion met or not in the Trial Log

## 7. Decision

- [ ] 7.1 Publish the `options` page `switch-over-retire` (`design.md` D9) with the Trial Log summary, the criteria and the licence date; record the owner's answer and date in `design.md`
- [ ] 7.2 Carry out the chosen outcome's steps (D9) on a `decisions` page, each read back; for Retire It, delete this change's pages in It before the owner removes It; for Extend a Week, set the new end date and go back to group 6
- [ ] 7.3 Commit "Record the switch-over decision"

## 8. Close

Review tier: T1 (records, status lines and the archive).

- [ ] 8.0 Repeat 0.2 against `openspec/specs/` as they stand now (fix changes may have archived during the trial); fix any drift and run `openspec validate switch-over --strict`
- [ ] 8.1 `docs/roadmap.md` (M5 row and section only): Done for Retire It, or "Stopped: owner kept It" for Keep It, linking the archived change and the decision; `README.md` status line names M5. Commit "Mark M5 done"
- [ ] 8.2 Archive: `openspec archive switch-over --yes`, then `openspec validate --all --strict`; confirmation pass over the archive commit
- [ ] 8.3 PR 2 per the workflow (draft page, then push, open, merge, read back)
- [ ] 8.4 Delete every page this change made that still exists (`switch-over-*`; in It only if It is still installed); set the Work Status row to Closed

## Acceptance

- [ ] The acceptance commands pass at the end of groups 1–3 and after 8.2 (with `--all` there)
- [ ] Cut-over read-backs, Trial Log, criteria and decision recorded in `design.md`
- [ ] PR 1 and PR 2 merged and read back
