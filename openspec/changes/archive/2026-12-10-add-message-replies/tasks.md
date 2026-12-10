# Tasks: Add Message Replies

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Each test is named in a spec scenario or below; a test's body does what its scenario says. Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for the decisions (D1–D18), the Global Constraints and the Interfaces per Task Group. Groups run in order; each ends with its own tests passing, and each updates the docs its own work describes.

The owner approved the plan on 12/10/2026 (plan page version 2) and picked the recommended answer on all four questions (`design.md` D11, D16, D17, D18): thread look A, agent replies as the same Markdown as summaries, an `agent-office thread` command, and the pill oldest first.

"The Rust gate" means, from the repo root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`. "The e2e steps" means: `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`.

Branch review tier: T3 (a migration and a new table with foreign keys into `answers`; a change to the prune that every hour goes through; a new socket route and CLI command; a new event on the wire). Six reviewers.

## 0. Baseline

Review tier: T0 (no behaviour).

- [x] 0.1 Fetch. Record in `design.md` under Ordering and Overlap: `origin/main`'s head, whether `add-agent-host-seam` has merged, and whether `add-self-update` has started. If `main` moved since `eced583`, merge it with one merge commit. Test: `openspec validate add-message-replies --strict` passes.
- [x] 0.2 Pick the migration number as `design.md` Ordering and Overlap says (expected `0008`, after the seam's `0007`), from `git ls-tree --name-only origin/main crates/ao-core/src/migrations/` and the open branches' plans, and record it there. Set every number in this change's `specs/service-lifecycle/spec.md` to the schema version the migration produces: the MODIFIED requirements' versions, and "Migration N" and "no `.pre-vN` file" in the ADDED "Replies Table Migration". Test: no file under `crates/ao-core/src/migrations/` on `origin/main` or on any open branch (`git branch -r`, including `chore/add-agent-host-seam`) uses the chosen number, and `grep -rn "migration\|0007\|0008\|SCHEMA_VERSION" openspec/changes/*/design.md` on `origin/main` and the open branches shows no other open change claiming it (today: the seam's `design.md` claims 7 and points `add-self-update` at 8; if `add-self-update` still claims 8, this change takes the next number and says so in both places).
- [x] 0.3 Run the Acceptance commands; record any failure that also fails on `origin/main` in a scratch worktree as pre-existing in `design.md` under Baseline.
- [x] 0.4 `docs/roadmap.md`: the Replies on Messages row's change links `openspec/changes/add-message-replies/` and its status reads "In progress on `feat/add-message-replies`"; the summary paragraph moves replies from planned to in progress. Test: `sh scripts/docs/check-links.sh` prints no broken link. Commit "Start add-message-replies".

## 1. Store and Migration

Review tier: T3 (persistence: a migration, a new table with foreign keys, the prune and delete paths, and a check inside the submit transaction).

- [x] 1.1 Write the failing tests.
  - `crates/ao-core/tests/db.rs`: `migration_adds_replies_table` (build a database at the version before this migration from the earlier scripts, as `migration_0005_adds_list_fields` does, with a page and a message; open it; every earlier row is kept; `replies` exists with D1's columns in order, `UNIQUE (page_id, client_id)`, both indexes, and foreign keys to `pages (id)` and `answers (id)` per `PRAGMA foreign_key_list`; `PRAGMA foreign_key_check` returns no rows). In `open_creates_schema_v1` (`crates/ao-core/tests/db.rs`), add `replies` to the expected tables, its columns to the column expectations, its three foreign keys (`page_id` to `pages`, `to_id` and `thread_id` to `answers`) to the foreign-key list, and `replies_by_page` and `replies_by_thread` to the named indexes; change the `indexes[3]` lookup of `runs_open_by_session` to a lookup by name (`indexes.iter().find(|(name, ..)| name == "runs_open_by_session")`), since the new indexes sort ahead of it. Change the expected `user_version` from the count on `main` to the new count in `open_creates_schema_v1`, `open_is_idempotent`, `migration_0002_adds_turn_columns`, `migration_0003_adds_deleted_pages`, `migration_0004_adds_unattended_setting`, `migration_0005_adds_list_fields`, `migration_0006_keeps_every_row_and_accepts_blocks`, `existing_backup_is_kept_and_startup_continues`, `new_database_gets_no_backup` and `racing_openers_apply_0006_once` (and any test the seam's migration added).
  - New `crates/ao-core/tests/replies.rs`: `reply_to_message_is_stored_with_its_thread`, `reply_text_must_be_1_to_4000_chars`, `reply_to_report_comment_is_allowed`, `reply_to_reply_back_joins_the_thread`, `reply_targets_refused`, `reply_by_other_session_is_not_owner`, `reply_resend_returns_same_id`, `replies_for_page_lists_in_order`, `read_thread_returns_entries_in_order`, `read_thread_refuses_other_ids`, each as its scenario says.
  - `crates/ao-core/tests/answers.rs`: `reply_back_message_names_its_thread`, `reply_back_refused_for_a_bad_thread`, `agent_message_cannot_name_a_thread`, `comment_with_thread_is_refused`, `prune_keeps_threads_until_page_delete` (also asserts `PRAGMA foreign_key_check` is empty after the prune).
  - `crates/ao-core/tests/pages.rs`: `delete_removes_replies`.
  - `crates/ao-core/tests/events.rs`: `reply_emits_reply_added_after_commit` (and the envelope's wire form is `{"type": "reply_added", "reply", "page", "thread", "session"}`).

  Run `cargo test -p ao-core` and expect FAIL.
- [x] 1.2 `crates/ao-core/src/migrations/00NN_replies.sql` (the number from 0.2) with D1's table and indexes, and a header comment in the style of the others; its `MIGRATIONS` entry last in `crates/ao-core/src/db.rs`, `rebuild: false`. Test: `cargo test -p ao-core --test db` passes, including `migration_adds_replies_table`.
- [x] 1.3 `crates/ao-core/src/model.rs` (`ReplyId`, `ReplyView`), new `crates/ao-core/src/replies.rs` (`ReplyInput`, `Replied`, `Store::reply` with D7's check order in one write transaction, `Store::replies_for_page` ordered by `seq`, `Store::read_thread` per D17 with `ThreadEntry` and `ThreadRead`), `crates/ao-core/src/lib.rs` (`pub mod replies`), and `crates/ao-core/src/events.rs` (`Event::ReplyAdded`, queued by `Store::reply` before commit). Test: every test in `crates/ao-core/tests/replies.rs` and `reply_emits_reply_added_after_commit` pass.
- [x] 1.4 `crates/ao-core/src/shapes.rs`: `MessageAnswer` for `Message` in `check_answer`, `TextAnswer` kept for `Comment` (D2). `crates/ao-core/src/answers.rs`: in `submit_answer`, after the payload check, the thread check of D2 (`InvalidData{path:"thread"}`); in `prune`, D3's two exclusions on both the taken and set-aside branches, with the doc comment updated. Test: `reply_back_message_names_its_thread`, `reply_back_refused_for_a_bad_thread`, `agent_message_cannot_name_a_thread`, `comment_with_thread_is_refused`, `prune_keeps_threads_until_page_delete` pass, and the existing `prune_removes_only_old_taken_and_set_aside`, `prune_keeps_answer_that_keeps_page_off_waiting_on_you`, `message_over_4000_chars_rejected`, `resubmit_different_payload_is_client_id_reused`, `answer_ids_must_exist_in_current_version`, `comment_quote_over_500_chars_rejected` and `comment_offsets_beyond_report_are_accepted` pass unchanged.
- [x] 1.5 `crates/ao-core/src/pages.rs`: `delete_page` deletes the page's `replies` before its answers, and its doc comment says so. `crates/agent-office/src/service/runner.rs`: `names_session` returns `None` for `ReplyAdded`, beside `PagePinned` (D8); `wakes` is unchanged. Test: `delete_removes_replies` passes, and `delete_removes_page_versions_state_and_answers`, `refused_delete_changes_nothing`, `person_delete_discards_exactly_the_held_answers_shown` and `delete_unknown_page_is_not_found` pass unchanged.
- [x] 1.6 `docs/architecture/storage.md`: `replies` in the Tables diagram (foreign keys to `pages` and, for `to_id` and `thread_id`, `answers`) and list; the new migration's row in Migrations and the Rebuild Backup; Retention rows for thread entries and replies, with D3's growth note. `docs/architecture/README.md`: a component-table row for `replies.rs`; Domain Model and Glossary entries Reply and Thread; a Known Gaps entry for the accepted unbounded thread growth on pages never deleted (D3). `docs/architecture/flows.md`: the Answer Lifecycle diagram's two "pruned 7 days after" arrows say thread entries are kept until page delete, with a bullet under it; the lifecycle's Delete bullet and the Delete section's "removes the page, its versions, state and answers" name replies; step 4's check order gains the thread check. Test: `sh scripts/docs/check-links.sh` prints no broken link.
- [x] 1.7 Run the Rust gate; commit "Store agent replies and keep their threads".

## 2. Socket Route and CLI

Review tier: T2 (a public surface: a new socket route, its errors, and a new CLI command with exit codes).

- [x] 2.1 Write the failing tests: in `crates/agent-office/tests/service.rs`, `reply_over_socket`, `reply_refusals_over_socket`, `reply_logs_ids_and_codes_only`; in `crates/agent-office/tests/cli.rs`, `reply_prints_id_and_thread` (including the exact trailing-break rule of D7), `reply_usage_errors_exit_2` (all six cases), `reply_refusals_exit_3`; in `crates/agent-office/tests/service.rs`, `thread_over_socket`; in `crates/agent-office/tests/cli.rs`, `thread_prints_entries_in_order`, `thread_of_unreplied_message_prints_it_alone`, `thread_usage_errors_exit_2`, `thread_refusals_exit_3`; each as its scenario says. Run `cargo test -p agent-office --test service --test cli reply` and `cargo test -p agent-office --test service --test cli thread` and expect FAIL. Deviation: `reply_over_socket` counts `replies` rows until group 4; the page-read assertion is added in 4.2.
- [x] 2.2 `crates/agent-office/src/service/agent_api.rs`: `POST /pages/{id}/replies` (D7: a `ReplyRequest` with `deny_unknown_fields`, `path_page_id`, `SessionId::parse`, `Store::reply` on the store thread, `{id, thread}`, the INFO line with route, page id and reply id). Test: `reply_over_socket`, `reply_refusals_over_socket`, `reply_logs_ids_and_codes_only` pass, and `error_codes_map_to_http_status` and `delete_page_over_socket` pass unchanged.
- [x] 2.2a `crates/agent-office/src/service/agent_api.rs`: `GET /pages/{id}/threads/{answer}?session=` (D17: a two-segment extractor `Result<Path<(String, String)>, PathRejection>` mapped to `invalid_data` naming `id` or `answer` as `path_page_id` does, then `page_id` on the first segment, `SessionId::parse`, `Store::read_thread` on the store thread, `{thread, entries}`, the INFO line with route, page id and entry count). Test: `thread_over_socket` passes, and `reply_over_socket` still passes.
- [x] 2.3 New `crates/agent-office/src/cli/reply.rs` (`ReplyArgs`, `run`, D7's text reading) and `AgentCommand::Reply` in `crates/agent-office/src/cli/mod.rs` (doc line and module list). Test: `reply_prints_id_and_thread`, `reply_usage_errors_exit_2`, `reply_refusals_exit_3` pass, and `missing_session_exits_2` and `bad_session_id_exits_2` pass unchanged; `help_text_is_unchanged` gains the `reply` and `thread` lines.
- [x] 2.3a New `crates/agent-office/src/cli/thread.rs` (`ThreadArgs`, `run`, one JSON line per entry) and `AgentCommand::Thread` in `crates/agent-office/src/cli/mod.rs`. Test: `thread_prints_entries_in_order`, `thread_of_unreplied_message_prints_it_alone`, `thread_usage_errors_exit_2`, `thread_refusals_exit_3` pass.
- [x] 2.4 Docs: `docs/architecture/concepts.md` (the Answer Ledger role holds the agent's replies in their threads too; a Replies bullet in "Agent to Office Service"; "Person-made answers" says a message may name its thread; glossary entries Reply and Thread); `docs/architecture/flows.md` (a Replies section after Publish, Answer, Delivery, covering `reply` and `thread`, and step 8 points to it); `docs/architecture/bindings/agent-host/claude-code.md` (the Session Identity row's `--session` command list gains `reply` and `thread`); `docs/architecture/README.md` and `docs/operations.md` (`reply` and `thread` in the command lists). Test: `sh scripts/docs/check-links.sh` prints no broken link.
- [x] 2.5 Run the Rust gate; commit "Add agent-office reply and thread".

## 3. Delivery and Take

Review tier: T1 (tests on unchanged delivery paths; no code change expected).

- [x] 3.1 Write the tests: in `crates/agent-office/tests/cli.rs`, `take_prints_reply_back_with_its_thread` and `wait_ignores_reply_events`; in `crates/agent-office/tests/hooks.rs`, `post_tool_use_delivers_reply_back_with_its_thread` (the thread made with `agent-office reply`, the reply-back sent through the browser route); each as its scenario says. They should pass at once (D9). If one fails, fix the cause in group 1 or 2, never by changing the delivery text. Test: these three pass, and `answer_then_take_prints_and_acks`, `post_tool_use_delivers_held_as_context`, `hook_caps_output_and_releases_rest`, `hook_caps_output_in_utf16_units` and `wait_ignores_session_and_pin_events` pass unchanged.
- [x] 3.2 Run the Rust gate; commit "Test that reply-backs reach the agent with their thread".

## 4. Browser API and Events

Review tier: T2 (a public surface: the page read's shape and a new event on the wire).

- [x] 4.1 Write the failing tests: in `crates/agent-office/tests/browser_api.rs`, `api_page_lists_replies` and `api_reply_back_message_is_person_made`; in `web/src/live.test.ts`, `page_reads_again_on_reply_added`; each as its scenario says. (`api_reply_back_message_is_person_made` passes already, since group 1 built the thread check on submit; it guards the browser path.) Run `cargo test -p agent-office --test browser_api` and `pnpm --dir web test` and expect FAIL.
- [x] 4.2 `crates/agent-office/src/service/browser_api.rs`: `PageWithAnswers` gains `replies`, read by `replies_for_page` in `get_page`'s one store call (D10). Test: `api_page_lists_replies` and `api_reply_back_message_is_person_made` pass, `reply_over_socket` also asserts `GET /api/pages/p` lists exactly one reply, and `api_page_includes_answers_without_tokens` and `api_page_previews_has_no_answers_tokens_or_folders` pass unchanged.
- [x] 4.3 `web/src/types.ts` (`ReplyView`, `PageWithAnswers.replies`, the `reply_added` event); `web/src/live.ts` (the page tracker's `mine` includes `reply_added` for its page; the list tracker's doesn't); every `PageWithAnswers` fixture in `web/src/**/*.test.ts` gains `replies: []`. Test: `page_reads_again_on_reply_added` passes, and `pnpm --dir web typecheck` and `pnpm --dir web test` pass.
- [x] 4.4 `docs/architecture/runtime.md`: `reply_added` in Live Updates' event list, and that only the page view acts on it. Test: `sh scripts/docs/check-links.sh` prints no broken link.
- [x] 4.5 Run the Rust gate and the e2e steps; commit "Send replies to the browser".

## 5. UI Threads and Chip

Review tier: T2 (a user-facing surface and the outbox payload; agent text drawn on the page).

- [x] 5.1 Write the failing tests.
  - `web/src/answer/threads.test.ts`: `threads_group_replies_under_their_message` (as its scenario) and `chip_quote_cuts_at_80_code_points` (80 code points kept, "…" added only when cut, a surrogate pair never split).
  - `web/src/design/tokens.test.ts`: `design_md_covers_threads`.
  - New `web/e2e/replies.spec.ts`, with a `reply(svc, page, to, text)` helper added to `web/e2e/harness.ts` that posts to the socket route: `reply_shows_under_its_message`, `reply_on_report_comment_shows_under_it`, `reply_markdown_raw_html_renders_as_text`, `reply_back_through_chip_reaches_agent_with_thread`, `cleared_chip_sends_an_unthreaded_message`, each as its scenario says.

  Run `pnpm --dir web test` and the e2e steps and expect FAIL.
- [x] 5.2 New `web/src/answer/threads.ts` (`groupThreads`, `chipQuote`, `threadDomId`, D6's order and D11's rules). Test: `threads_group_replies_under_their_message` and `chip_quote_cuts_at_80_code_points` pass.
- [x] 5.3 `web/src/answer/AnswerList.vue` (rows from `groupThreads`; the thread group with its role, name, id and `tabindex="-1"`; agent replies marked Agent, their text through `Markdown` from `web/src/text/Markdown.ts` (D16), no status, each agent reply row with `data-reply-id` set to the reply's id; Reply button emitting `reply`), `web/src/answer/MessageBox.vue` (`replyTo`, the chip and its Clear, `aria-describedby`, Send Reply, `data.thread`), `web/src/views/PageView.vue` (passes `page.replies`, wires `reply` to `messageBox.replyTo`), `web/src/app.css` (from `--ao-*` properties only). Test: the five e2e tests in 5.1 pass, `web_src_has_no_html_sinks` (`web/src/no-html-sinks.test.ts`) passes unchanged, and `message_box_sends_message_answer`, `answer_status_goes_held_then_taken`, `message_over_4000_chars_is_blocked_in_ui` (`web/e2e/status.spec.ts`), `comment_on_selected_report_text` (`web/e2e/report.spec.ts`) and `message_button_focuses_message_box` (`web/e2e/agent.spec.ts`) pass unchanged.
- [x] 5.4 `DESIGN.md`: a Threads entry under Components (the group's indent and rule, the agent reply mark, the chip, the pill's place apart from toasts), with any new token in both modes mirrored in `web/src/theme.css`. Test: `design_md_covers_threads`, `theme_css_matches_design_md`, `css_uses_only_theme_properties` and `design_tokens_meet_contrast` pass, and `pnpm --dir web design:lint` reports no errors.
- [x] 5.5 `docs/guide.md`, Answering a Page: threads under a message or comment, the Reply button, the Replying To chip and Clear. Test: `sh scripts/docs/check-links.sh` prints no broken link.
- [x] 5.6 Run the e2e steps; commit "Show replies as threads and reply back from the message box".

## 6. UI Pill

Review tier: T2 (the rule that nothing an agent does moves the screen, focus handling, and accessibility).

- [x] 6.1 Write the failing tests.
  - `web/src/answer/replyNotes.test.ts`: `new_replies_out_of_view_raise_the_pill` (as its scenario) and `show_goes_oldest_first_and_clears` (`nextThread` gives the thread with the oldest unseen reply, D18; `markSeen` drops it; a reply known at the first read never waits; a candidate in view becomes seen, not waiting); added in the branch review, `each_arrival_is_announced_once`.
  - `web/e2e/replies.spec.ts`: `reply_out_of_view_shows_pill_without_moving_screen`, `reply_in_view_shows_no_pill`, `show_scrolls_to_thread_and_focuses_it`, `pill_goes_when_thread_scrolled_into_view`; added in the branch review, `show_brings_the_waiting_reply_into_view_in_a_tall_thread` and `send_stays_clear_of_the_pill_when_narrow`.
  - `web/e2e/a11y.spec.ts`: `a11y_threads_light_and_dark` and `thread_controls_work_from_keyboard`.

  Run `pnpm --dir web test` and the e2e steps and expect FAIL.
- [x] 6.2 New `web/src/answer/replyNotes.ts` (`readReplies`, `settle`, `markSeen`, `nextThread`, D12). Test: `new_replies_out_of_view_raise_the_pill` and `show_goes_oldest_first_and_clears` pass.
- [x] 6.3 New `web/src/answer/ReplyPill.vue` (always present, outside `main`; its words hidden from screen readers, with one visually hidden polite status that announces each arrival; Show button); `web/src/views/PageView.vue` (one `IntersectionObserver` over `data-reply-id` rows with D12's in-view rule, the notes reset on a new page id or `created_ms`, Show brings the oldest waiting reply into view and focuses its thread); `web/src/app.css`. Test: the four pill e2e tests and both a11y tests in 6.1 pass, and `live_changes_never_move_focus_or_route` (`web/e2e/agent.spec.ts`), `no_event_opens_a_dialog` (`web/e2e/dialog.spec.ts`), `toast_appears_when_page_starts_waiting_without_moving_focus`, `no_toast_for_open_page_or_pages_waiting_at_load` (`web/e2e/toast.spec.ts`) and `a11y_no_serious_violations_light_and_dark` pass unchanged.
- [x] 6.4 `docs/guide.md`, Answering a Page: the pill and Show, and that the page never scrolls by itself. Test: `sh scripts/docs/check-links.sh` prints no broken link.
- [x] 6.5 Run the e2e steps; commit "Note replies that land out of view".

## 7. Skill

Review tier: T1 (agent instructions only).

- [x] 7.1 Write the failing test `skill_covers_message_replies` in `crates/agent-office/tests/plugin_files.rs`, as its scenario says. Run `cargo test -p agent-office --test plugin_files` and expect FAIL.
- [x] 7.2 `plugin/skills/agent-office/SKILL.md` per D13: Rounds, Links and Replies (answer in the thread with `agent-office reply`; `status` for working on it; Submits get `result`; `agent-office answer --kind message` is not a reply), How Answers Reach You (message `data` `{"text", "thread"?}`, what `thread` means, replying to a reply-back's `id`, `reply` prints `{"id", "thread"}`), the Lost context bullet (`agent-office thread`) and that replies may use the same Markdown as summaries. Test: `skill_covers_message_replies` passes, and `skill_covers_links_and_page_replies`, `skill_states_required_rules` and the other `plugin_files.rs` tests pass unchanged.
- [x] 7.3 Run the Rust gate; commit "Teach agents to answer in the thread".

## 8. Acceptance

Review tier: T0 (integration checks; no new behaviour).

- [x] 8.1 Run every Acceptance command below and record the run (date, commit, counts) in `design.md` under Baseline.
- [x] 8.2 Recheck the migration number against `origin/main` as `design.md` Ordering and Overlap says, renumbering if `main` has taken it (the file, `MIGRATIONS`, `crates/ao-core/tests/db.rs`, storage.md, and every number in this change's service-lifecycle delta, including "Migration N" and ".pre-vN" in "Replies Table Migration"), and record the check there. Test: the chosen file is the highest-numbered one under `crates/ao-core/src/migrations/` after merging `origin/main`, and the Acceptance commands pass again.
- [x] 8.3 Test: `openspec validate add-message-replies --strict` passes and `sh scripts/docs/check-links.sh` prints no broken link.

## Acceptance

From the repo root, all must pass (see `docs/development.md`):

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --workspace`
- `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`
- `pnpm --dir web design:lint` (no errors)
- `sh scripts/docs/check-links.sh` (no broken links)
- `openspec validate add-message-replies --strict`

## Workflow follow-up

- Done 12/10/2026: branch review at T3 (Review Record round 4), then the archive on the branch: roadmap row to Done, D1–D18 in `docs/decisions/README.md`, `sh scripts/docs/check-links.sh` clean.
- Done 12/10/2026: the PR, through the `personal-dev-workflow` skill ([jedibatman/agent-office#34](https://github.com/jedibatman/agent-office/pull/34), merge commit 7efb813).
- Done 12/10/2026, in part (see Hands-On Check in `design.md`: the pill (out of view and in view), Show, and light and dark mode were not confirmed one by one): after merge, with the owner's yes (it changes the machine and migrates the live store): back up the database, install the release, publish a test page, and in the owner's browser check a thread under a message and under a report comment, Reply with the chip, the reply-back reaching `agent-office take` with its `thread`, the pill for a reply out of view and none for one in view, Show, light and dark. Delete the test page afterwards and record what was seen under a Hands-On Check heading in this archived `design.md`.
