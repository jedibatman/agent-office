# Tasks: Keep Questions on Pages

Branch review tier: **T3** (a schema migration). Six reviewers and one verifier, ending "Human approval required".

## 0. Before Code

- [ ] 0.1 In a scratch folder, with a hook in that folder's own `.claude/settings.json` and nothing installed, run a few short Claude Code turns and record in `design.md` what the three assumptions turn out to be. Stop on a "no" to 1 or 2.
- [ ] 0.2 Fetch, merge `origin/main` if it has moved, and take the migration number. Test: `openspec validate ask-on-pages --strict`.

## 1. Store (T3: Migration)

- [ ] 1.1 `crates/ao-core/src/migrations/00NN_settings.sql` and `db.rs`. Tests in `crates/ao-core/tests/db.rs`: `migration_adds_settings_table`, and the version checks there.
- [ ] 1.2 `crates/ao-core/src/settings.rs` and `events.rs`: the setting and its event. Tests in `crates/ao-core/tests/events.rs`: `ask_on_pages_setting_starts_off_and_changes_once`, `ask_on_pages_change_emits_after_commit`.
- [ ] 1.3 `crates/agent-office/src/service/runner.rs`: the event wakes nothing. Test: the unit test beside `wakes`.

## 2. Routes (T2)

- [ ] 2.1 `crates/agent-office/src/service/agent_api.rs`: `GET /settings`. Test in `crates/agent-office/tests/service.rs`: `settings_route_is_read_only_over_socket`.
- [ ] 2.2 `crates/agent-office/src/service/browser_api.rs`: the route and the field. Tests in `crates/agent-office/tests/browser_api.rs`: `ask_on_pages_route_turns_on_and_off`, `ask_on_pages_route_needs_cookie_and_header`.

## 3. Hook and Skill (T2)

- [ ] 3.1 `crates/agent-office/src/host/claude_code/hook.rs`: `pre-tool-use`. Tests in `crates/agent-office/tests/hooks.rs`: `pre_tool_use_refuses_a_question_card`, `pre_tool_use_refuses_a_question_in_the_turn_box`, `pre_tool_use_is_quiet_while_off`, `refused_question_names_the_page_route`, `pre_tool_use_only_ever_denies`, `post_tool_use_sends_step_and_pre_tool_use_sends_none`, `pre_tool_use_fails_open_when_service_down`, `pre_tool_use_fails_open_without_the_route`, `pre_tool_use_records_and_takes_nothing`, `pre_tool_use_is_quiet_in_print_mode`, `hook_unknown_event_exits_0`.
- [ ] 3.2 `crates/agent-office/src/host/claude_code/hook.rs`: the SessionStart line. Tests in `hooks.rs`: `session_start_says_questions_go_on_pages`, `session_start_question_line_follows_the_others`, `session_start_prints_nothing_for_new_session`.
- [ ] 3.3 `plugin/hooks/hooks.json` and `plugin/skills/agent-office/SKILL.md`. Tests in `crates/agent-office/tests/plugin_files.rs`: `plugin_hooks_run_the_hook_command`, `skill_covers_keep_questions_on_pages`.

## 4. Settings and Menu (T1)

- [ ] 4.1 `web/src/views/Settings.vue`, `web/src/live.ts` and the settings type. Test in the browser suite's settings spec: `settings_view_shows_question_setting_read_only`.
- [ ] 4.2 `macos/notifier/Sources/AgentOfficeKit/{State,OwnerClient,MenuModel}.swift`. Tests in `MenuModelTests.swift` and `VerbTests.swift`: `testMenuModelSectionsInOrder`, `testKeepQuestionsPostsTheOtherState`, `testMenuLeavesOutQuestionsWithoutTheSetting`.

## 5. Docs

- [ ] 5.1 `docs/guide.md`, `docs/architecture/{README,concepts,storage,flows,security}.md` where they list settings, events, routes or hooks; the agent-host contract (an Optional item, Question Check) and `claude-code.md`; `DESIGN.md` for the card; `docs/roadmap.md`. Test: `sh scripts/docs/check-links.sh`.

## 6. Acceptance

- [ ] 6.1 `cargo test`, `cargo clippy --all-targets`, `cargo fmt --check`, the Swift tests, `pnpm --dir web typecheck`, `test`, `e2e` and `design:lint`, and `openspec validate ask-on-pages --strict` pass.
- [ ] 6.2 On a throwaway home, with the built app and the real `wrap_up` and `AskUserQuestion` tools: on refuses both and lets a recap through, off lets both through, and a stopped service lets both through.
