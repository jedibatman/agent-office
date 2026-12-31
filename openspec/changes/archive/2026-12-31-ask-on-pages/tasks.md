# Tasks: Keep Questions on Pages

Branch review tier: **T3** (a schema migration). Six reviewers and one verifier, ending "Human approval required".

## 0. Before Code

- [x] 0.1 In a new desktop app session, attended, in bypass permissions mode and opened on a scratch folder: give that folder a `.claude/settings.json` with a `PreToolUse` hook on the two tools that writes its stdin to a file and refuses. Ask for one question card, one `wrap_up` with an `ask` and one with a recap. Record in `design.md` what the assumptions turn out to be, and stop on a "no". The installed plugin has no such hook yet, so nothing else answers.
- [x] 0.2 Fetch, merge `origin/main` if it has moved, and take the migration number, redoing the `service-lifecycle` delta as Migration in `design.md` says if it changed. Test: `openspec validate ask-on-pages --strict`.

## 1. Store (T3: Migration)

- [x] 1.1 `crates/ao-core/src/migrations/0014_settings.sql` and `db.rs`. Tests in `crates/ao-core/tests/db.rs`: `migration_adds_settings_table`, and every version check there and in the `service-lifecycle` delta.
- [x] 1.2 `crates/ao-core/src/settings.rs` and `events.rs`: the setting and its event. Tests in `crates/ao-core/tests/events.rs`: `ask_on_pages_setting_starts_off_and_changes_once`, `ask_on_pages_change_emits_after_commit`.
- [x] 1.3 `crates/agent-office/src/service/runner.rs`: `wakes` and `names_session` leave the event out. Test: the unit test beside `wakes`.

## 2. Routes (T2)

- [x] 2.1 `crates/agent-office/src/service/agent_api.rs`: `GET /settings`. Test in `crates/agent-office/tests/service.rs`: `settings_route_is_read_only_over_socket`.
- [x] 2.2 `crates/agent-office/src/service/browser_api.rs`: the route and the field. Tests in `crates/agent-office/tests/browser_api.rs`: `ask_on_pages_route_turns_on_and_off`, `ask_on_pages_route_needs_cookie_and_header`.

## 3. Hook and Skill (T2)

- [x] 3.1 `crates/agent-office/src/host/claude_code/hook.rs`: `pre-tool-use`. Tests in `crates/agent-office/tests/hooks.rs`: `pre_tool_use_refuses_a_question_card`, `pre_tool_use_refuses_a_question_in_the_turn_box`, `pre_tool_use_is_quiet_while_off`, `refused_question_names_the_page_route`, `pre_tool_use_only_ever_denies`, `post_tool_use_sends_step_and_pre_tool_use_sends_none`, `pre_tool_use_fails_open_when_service_down`, `pre_tool_use_fails_open_without_the_route`, `pre_tool_use_gives_up_on_a_slow_service`, `pre_tool_use_ignores_input_it_cannot_read`, `pre_tool_use_refuses_a_subagents_question`, `pre_tool_use_records_and_takes_nothing`, `pre_tool_use_is_quiet_in_print_mode`, `hook_unknown_event_exits_0`.
- [x] 3.2 `crates/agent-office/src/host/claude_code/hook.rs`: the SessionStart line. Tests in `hooks.rs`: `session_start_says_questions_go_on_pages`, `session_start_question_line_follows_the_others`, `session_start_keeps_its_advice_without_the_setting`, `session_start_prints_nothing_for_new_session`; in `hook.rs`: `a_read_ends_at_its_limit_or_the_deadline`.
- [x] 3.3 `plugin/hooks/hooks.json` and `plugin/skills/agent-office/SKILL.md`. Tests in `crates/agent-office/tests/plugin_files.rs`: `plugin_hooks_run_the_hook_command`, `skill_covers_keep_questions_on_pages`.

## 4. Settings and Menu (T1)

- [x] 4.1 `web/src/views/Settings.vue`, `web/src/live.ts` and the settings type. `ask_on_pages` is optional in the type, and `useSettings` reads again on the new event. Tests in `web/e2e/unattended.spec.ts`: `settings_view_shows_question_setting_read_only`, `settings_view_leaves_out_an_unknown_setting`.
- [x] 4.2 `macos/notifier/Sources/AgentOfficeKit/{State,OwnerClient,MenuModel}.swift`. Tests in `MenuModelTests.swift` and `VerbTests.swift`: `testMenuModelSectionsInOrder`, `testKeepQuestionsPostsTheOtherState`, `testMenuLeavesOutQuestionsWithoutTheSetting`.

## 5. Docs

- [x] 5.1 `docs/guide.md` (with the reload that open sessions need), the 0.4.0 notes in `docs/releases/`, `docs/operations.md` (the start guard names the schema version), `docs/architecture/{README,concepts,storage,flows,security}.md` where they list settings, events, routes or hooks; the agent-host contract (an Optional item, Question Check) and `claude-code.md`; `DESIGN.md` for the card; `docs/roadmap.md`. Test: `sh scripts/docs/check-links.sh`.

## 6. Acceptance

- [x] 6.1 `cargo test`, `cargo clippy --all-targets`, `cargo fmt --check`, the Swift tests, `pnpm --dir web typecheck`, `test`, `e2e` and `design:lint`, and `openspec validate ask-on-pages --strict` pass. In `e2e`, 711 of 714 pass once `main` is merged in; `find_in_page_reveals_a_folded_line`, `report_with_script_onerror_and_javascript_link_runs_nothing` and `markdown_report_renders_table_in_shadow_root` also fail on `main` with the older Chromium on the machine used.
- [x] 6.2 With the setup of 0.1, but the scratch folder's hook runs this branch's binary by its path with `AGENT_OFFICE_HOME` set to a throwaway home whose service it also runs: on refuses a card and an `ask` and lets a recap through, off lets all through, and so does a stopped service. The owner's own service and installed plugin stay as they are.
