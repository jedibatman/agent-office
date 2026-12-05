# Tasks: Switch Over

Groups 0–3 are code and docs, worked test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Rust tests use a temporary home and port 0. The machine steps, the trial and the decision are the change `switch-over-trial`, written with this plan and merged active with PR 1. See `design.md` for constants, decisions and interfaces. Groups run in order.

"The acceptance commands" means, from the repo root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `openspec validate switch-over --strict` and `openspec validate switch-over-trial --strict` (`openspec validate --all --strict` once this change is archived).

## 0. Start After the Fix and Visual Identity

Review tier: T1 (merge and spec re-sync, no new behaviour).

- [x] 0.1 Confirm `fix-print-mode-wait` is archived on `origin/main` (`git ls-tree origin/main openspec/changes/archive/` lists `2026-12-05-fix-print-mode-wait`); if not, stop. Merge `origin/main` into `feat/switch-over` with one merge commit, keeping both sides' rows in `docs/roadmap.md` (if `add-visual-identity` has merged, this brings it in; if not, groups 1–4 go ahead and `switch-over-trial` waits for it, D1.5)
- [x] 0.2 Compare the MODIFIED `openspec/changes/switch-over/specs/cli/spec.md` "Publish Command" word for word with the merged `openspec/specs/cli/spec.md`: it must equal the merged text plus only the `url` field, the pointer to "Publish Prints the Page Link" and the `url` in the `publish_prints_version` scenario. Check that "Project-Scope Install During M3" still exists in `openspec/specs/claude-code-plugin/spec.md` for the REMOVED delta. Fix any drift; run `openspec validate switch-over --strict` and expect PASS
- [x] 0.3 Baseline: run the acceptance commands; record any failure that also fails on `origin/main` as pre-existing under Acceptance in `design.md`
- [x] 0.4 Commit "Bring in main and re-sync the switch-over deltas"

## 1. Page Link From publish

Review tier: T2 (the output of a shipped CLI command).

- [x] 1.1 Write the failing tests in `crates/agent-office/tests/cli.rs`: `publish_prints_page_url` (asserts `url` equals `http://127.0.0.1:<port>/pages/p1` with the port from the test service's `service.json`, and has no `#pair=`) and `publish_url_is_null_without_service_json` (removes `service.json` from the running service's home, publishes, expects exit 0, `url: null`, and the page readable over the socket). Update the exact-output asserts in `publish_prints_version` and any other test that compares the whole `publish` line to include `url`. Run `cargo test -p agent-office --test cli publish` and expect FAIL
- [x] 1.2 In `crates/agent-office/src/cli/publish.rs`, after the reply, read the port with the same `service.json` reader `crates/agent-office/src/cli/open.rs` uses (move `service_port` to `crates/agent-office/src/cli/mod.rs` as `pub(crate)` and call it from both; `publish::run` gains the home, passed as `&home` from `dispatch`), and emit `url` per `design.md` D3; an `Err` gives `null`. Verify `cargo test -p agent-office` passes
- [x] 1.3 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 1.4 Commit "Print the page link from publish"

## 2. Page Patterns in the agent-office Skill

Review tier: T2 (the skill decides when agents make outside writes).

- [x] 2.1 Write the failing tests. In `crates/agent-office/tests/plugin_files.rs`: `skill_has_page_examples`, `skill_says_when_to_use_a_page`, `skill_covers_links_and_page_replies`, `skill_states_approval_rules`, `skill_covers_work_status_board`, `skill_covers_page_lifecycle_and_rules`, each with the phrases in `openspec/changes/switch-over/specs/claude-code-plugin/spec.md`; keep every existing skill test passing. In `crates/agent-office/tests/cli.rs`: `plugin_skill_examples_publish` (for each type, `agent-office publish --id ex-<type> --type <type> --title "Example" --data <file>`, with `--state <type>.state.json` for checks and work; expects exit 0 and version 1; reads the checks and work pages' state back over the socket and compares it with the example). Run `cargo test -p agent-office --test plugin_files --test cli skill` and expect FAIL
- [x] 2.2 In `plugin/skills/agent-office/SKILL.md`, widen the `description` to cover what it-pages triggered on (comparing options, approving changes, plan reviews, drafts before posting, watching checks, the Work Status board) and to say it is the page tool to use instead of It; update the Publish a Page line to `{"id", "version", "took_over_from", "url"}`; give the exact `work-status` create command (design Global Constraints); and add, in our own words from the owner's it-pages skill (`~/.claude/skills/it-pages/SKILL.md`, the owner's own work) and `design.md` D2: When to Use a Page; Page Patterns (the six types, what each is for, pointing at `examples/`); Rounds, Links and Replies; Approval Rules (beside the existing Answer Rules, not repeating them); Work Status Board; the lifecycle and page rules not already in Remove Pages When Done and Page Rules. No It commands, no kit page
- [x] 2.3 Write `plugin/skills/agent-office/examples/{options,decisions,plan,draft,checks,work}.data.json` and `{checks,work}.state.json`, adapted from the it-pages examples to agent-office's shapes (no `pattern` or `version` fields; checks steps and work rows in state); `work.data.json` is `{"doneDays": 14, "staleHours": 48}` and `work.state.json` is `{"items": {}}`. Verify `cargo test -p agent-office --test plugin_files --test cli` passes
- [x] 2.4 Commit "Add the owner's page patterns to the agent-office skill"

## 3. User-Wide Plugin in the README

Review tier: T1 (docs and their tests).

- [x] 3.1 In `crates/agent-office/tests/plugin_files.rs`, replace `readme_gives_project_scope_install` with `readme_gives_user_scope_install` (phrases in `openspec/changes/switch-over/specs/claude-code-plugin/spec.md`). Run `cargo test -p agent-office --test plugin_files` and expect FAIL
- [x] 3.2 In `README.md`, rewrite "Install the Claude Code Plugin (Test Folder)" as "Install the Claude Code Plugin" per `design.md` D4 (remove a project-scope copy first; user-scope commands from the main checkout; `/reload-plugins` for open sessions; the refresh after a merge that changes `plugin/`), and drop the "Before going back to an older build" uninstall paragraph and the rollback pointers after it in that section (other sections' going-back steps for earlier milestones stay). Leave the README's other sections alone. Verify `cargo test -p agent-office --test plugin_files` passes
- [x] 3.3 Run the acceptance commands; expect PASS
- [x] 3.4 Commit "Install the plugin user-wide"

## 4. First Pull Request

Review tier: T2 for the whole branch (the highest group tier).

- [x] 4.1 Branch review at T2 per the workflow; fix material findings until "No further material findings"; log each round in the Review Record
- [ ] 4.2 Update `docs/roadmap.md` (M5 row only): status "In progress: code and skill merged; trial next ([`switch-over-trial`](../openspec/changes/switch-over-trial/))". Commit "Mark M5 in progress"
- [ ] 4.3 Archive on the branch: `openspec archive switch-over --yes`, then point the M5 row's and M5 section's `switch-over` links in `docs/roadmap.md` at the archive folder; `openspec validate --all --strict` (`switch-over-trial` stays active); commit; confirmation pass over the archive commit
- [ ] 4.4 Show the PR text on a `draft` page (`switch-over-pr`, on It, or in chat when the owner is away); its summary names the archive and that `switch-over-trial` lands active. On approval: re-run the overlap check, push, open, merge with a merge commit, delete the remote branch, read back; delete `switch-over-pr`

## Acceptance

- [ ] The acceptance commands pass after group 3 (recorded in `design.md` Acceptance; groups 1 and 2 ran their own tests, fmt and clippy), and `openspec validate --all --strict` after 4.3
- [ ] PR 1 merged and read back, with `switch-over` archived and `switch-over-trial` active on `main`
