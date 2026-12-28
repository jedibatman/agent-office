## 1. The Thread After Send (Review Tier T2)

- [ ] 1.1 `web/src/comment/CommentSurface.vue`: Send pins the new comment's thread (D1, D6, D7). Tests in `web/e2e/comments.spec.ts`: `sending_a_comment_shows_its_thread`, `sent_thread_opens_where_the_box_was_when_its_words_go`, `refused_comment_keeps_its_thread_open`, `narrow_send_shows_the_thread_in_the_sheet`, `second_comment_replaces_the_sent_thread`; in `web/e2e/item-comments.spec.ts`: `first_whole_item_comment_shows_its_thread`. `narrow_tap_opens_the_thread_sheet`, `keyboard_comment_leaves_the_caret_at_the_quote_end` and `whole_item_comment_works_from_keyboard` follow.
- [ ] 1.2 `web/src/answer/replyNotes.ts`, `web/src/views/PageView.vue`, `CommentSurface.vue`: a reply in an open card is read only in sight, for every comment, and Show scrolls to it (D8). Tests: `sight_of_a_reply_in_an_open_card` in `web/src/answer/replyNotes.test.ts`; `reply_in_a_card_scrolled_away_raises_the_pill`, `show_scrolls_to_the_reply_in_a_long_thread` in `web/e2e/comments.spec.ts`; `comment_reply_out_of_view_raises_the_pill` still passes.

## 2. The State in the Service (Review Tier T2)

- [ ] 2.1 `crates/ao-core/src/shapes.rs`, `pages.rs`, `model.rs`: the field, cleared on publish, in summaries and previews (D9). Tests in `crates/ao-core/tests/`: `rewriting_is_state_on_question_pages_and_reports_only`, `republish_clears_rewriting`, `page_summary_and_preview_say_rewriting`.
- [ ] 2.2 `crates/ao-core/src/answers.rs`, `error.rs`, `crates/agent-office/src/service/agent_api.rs`: off Waiting on You, and the refusal (D10, D13). Tests: `page_being_rewritten_is_not_waiting`, `submit_while_rewriting_is_refused_in_order`, `comments_and_messages_pass_while_rewriting`, `plain_comment_starts_a_run_while_the_page_is_rewritten`; in `crates/agent-office/tests/`: `api_submit_while_rewriting_is_409_page_rewriting`, `notifies_when_the_rewritten_page_is_published`.

## 3. The State in the Browser (Review Tier T2)

- [ ] 3.1 `web/src/types.ts`, `web/src/pages/defaults.ts`, `shapes.ts`, `PageHeader.vue`, `web/src/views/PageView.vue`, `app.css`: the banner, the lock and the kept work (D3, D11, D12). Tests in `web/e2e/answer.spec.ts`: `page_being_rewritten_locks_and_says_why`, `unsent_work_survives_a_rewrite`, `dropped_rewrite_gives_the_form_back`, `rewrite_after_a_submit_holds_change_answer`, `submit_caught_by_a_rewrite_keeps_your_picks`, `closed_wins_over_rewriting`; in `web/e2e/report.spec.ts`: `report_being_rewritten_says_so`.
- [ ] 3.2 `web/src/list/PageRow.vue`, `PageTile.vue`, `web/src/find/Finder.vue`, `web/src/preview/CardDetails.vue`: the tag (D4). Tests: `rewriting_page_is_tagged_and_not_waiting` in `web/e2e/list.spec.ts`; axe in `web/e2e/a11y.spec.ts`: `a11y_rewriting_light_and_dark`.

## 4. What the Agent Is Told (Review Tier T2)

- [ ] 4.1 `plugin/skills/agent-office/SKILL.md`: when to rewrite and how (D14), in Update Live State, Rounds, Links and Replies, and Answer Rules. Tests in `crates/agent-office/tests/plugin_files.rs`: `skill_says_when_to_rewrite_a_page`, `skill_covers_comments_and_asks`.

## 5. Docs (Review Tier T1)

- [ ] 5.1 `DESIGN.md`, `docs/guide.md`, `docs/architecture/concepts.md`, `docs/architecture/flows.md`, `docs/architecture/README.md` (Waiting on You). Test: `design_md_covers_rewriting` in `web/src/design/tokens.test.ts`.

## 6. Acceptance

- [ ] 6.1 Run and record in `design.md`: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build` then `cargo build`, `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate rewriting-state-and-sent-threads --strict`.
- [ ] 6.2 Look at a sent thread and at a page being rewritten in light and dark at 1,920, 1,000 and 375 px, and run the new comment tests in WebKit by hand.
