# Tasks: Show Any Page

Work each group test-first: write the failing tests, see them fail, implement, see them pass, then commit (never signed). Each test is named in a spec scenario or below. See `design.md` for the shapes and the skill's text. If one of the other two Codex changes isn't merged, first do what If This Ships First says there.

Branch review tier: **T3** (instructions agents follow). The code alone is T2. Six reviewers and one verifier, ending "Human approval required".

## 0. Baseline

Review tier: T0 (no code).

- [ ] 0.1 Fetch and branch from `main`. Check the names in Interfaces against the code and correct them there. Run the Acceptance commands on the untouched branch and record counts and any existing failure under Baseline in `design.md`. In `docs/roadmap.md`, mark the row in progress. Test: `openspec validate show-any-page --strict` and `sh scripts/docs/check-links.sh` pass

## 1. Route

Review tier: T2 (a new route that gives out answers).

- [ ] 1.1 `crates/ao-core/src/sessions.rs`: `SessionPlace`, `session_place`. Test in `crates/ao-core/tests/sessions.rs`: `session_place_gives_folder_and_host`, with an unknown session as `NotFound`
- [ ] 1.2 `crates/agent-office/src/service/agent_api.rs`: `GET /pages/{id}/show`, one store call that joins `page`, `answers_for_page`, `replies_for_page` and `session_place`. Tests in `crates/agent-office/tests/service.rs`: `show_over_socket`, `show_logs_no_content`, `show_route_is_socket_only`

## 2. Command

Review tier: T2 (output that agents parse).

- [ ] 2.1 New `crates/agent-office/src/cli/show.rs`, and `Show` in `cli/mod.rs` with the help "Print any page with its state, answers and threads; changes nothing". Tests in `crates/agent-office/tests/cli.rs`: `show_prints_another_sessions_page`, `show_prints_answers_in_every_status`, `show_of_an_unanswered_page_has_no_last_submit`, `show_leaves_held_answers_held`, `show_exit_codes`

## 3. Skill

Review tier: T3 (instructions agents follow).

- [ ] 3.1 `plugin/skills/agent-office/SKILL.md`: the section in `design.md`, word for word, after `Rounds, Links and Replies` and outside the host markers. Test in `crates/agent-office/tests/plugin_files.rs`: `skill_covers_picking_up_a_page`; the other `skill_*` tests pass unchanged

## 4. Codex

Review tier: T3 (instructions agents follow). Needs `add-codex-answers-and-waking`.

- [ ] 4.1 `crates/agent-office/src/cli/show.rs`: the limit, using `HostTools::take_limit` of each host whose session variables are set, and `take`'s check for a regular file. Test in `crates/agent-office/tests/cli.rs`: `show_in_codex_sends_a_long_page_to_a_file`
- [ ] 4.2 `codex/skill-parts.md`, part `idle`: the sentence in `design.md`. Test in `crates/agent-office/tests/codex_plugin.rs`: `codex_skill_sends_show_to_a_file`; the other `codex_skill_*` tests pass unchanged

## 5. Docs

Review tier: T1.

- [ ] 5.1 `docs/architecture/concepts.md`, Agent to Office Service: a "Show a page" line, that any session may read any page and that reading delivers nothing. `docs/architecture/flows.md`: a "Show a page" bullet beside "Read a thread". `docs/architecture/security.md`: the socket gives any page's answers and folder to any caller that passes its checks, and why. `docs/architecture/README.md` and `docs/operations.md`: `show` in the command lists, and `page_too_long`. Test: `sh scripts/docs/check-links.sh` passes
- [ ] 5.2 `docs/releases/<version>.md` for the release that will carry this change ([Releasing](../../../docs/operations.md#releasing)); if another change has started that file, add to it. Say that a session in either app can carry on a page another one left: ask it to "carry on page" with the page's id. Test: `sh scripts/docs/check-links.sh` passes, and the file isn't blank

## 6. Acceptance

- [ ] 6.1 Run and record in `design.md`:
  - `cargo fmt --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test`
  - `git diff --exit-code origin/main -- web macos` (nothing changed there)
  - `sh scripts/docs/check-links.sh`
  - `openspec validate show-any-page --strict`
- [ ] 6.2 On a scratch `AGENT_OFFICE_HOME`, publish a page as one session, answer it in the browser, take the answer, set a `result`, and send a second Submit that stays held. Then as a second session run `show`, publish the same id and answer again. Record both outputs. Test: `show` doesn't mark the held Submit taken; the second session never gets the taken one, and gets the held one with its older `version`, so it can be told apart from the new answer
