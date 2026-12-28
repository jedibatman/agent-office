## 1. One Comment Button (Review Tier T1)

- [x] 1.1 `CommentTools.vue`, `CommentControl.vue`, `CommentSurface.vue`, `ToolsTip.vue`, `CommentBox.vue` (`note` goes), `roving.ts`, `icons/map.ts` and `app.css`: one button, no verb (D1, D4, D9); delete `verbs.ts`. Tests in `web/e2e/item-comments.spec.ts`: `one_comment_button_from_both_places`, and the existing icon and control tests brought to one button; `web/src/comment/roving.test.ts`.
- [x] 1.2 Tests of Asks (`item-comments`, `replies`, `a11y`) make theirs through the API, as a tab from before the update would: `earlier_asks_keep_their_tag_and_pill`.

## 2. The Thread Card (Review Tier T2)

- [x] 2.1 `app.css`: the sticky top line, in the card and the sheet, and the whole quote's height and the scroll padding; `sight.ts`: count from under the line (D5). Tests in `web/e2e/comments.spec.ts`: `long_thread_keeps_its_top_line_in_view`, `focus_in_a_long_thread_stays_clear_of_its_top_line`, `hover_card_keeps_each_threads_line`, `whole_quote_leaves_room_in_a_short_window`; in `web/e2e/item-comments.spec.ts`: `long_answer_under_a_whole_quote_counts_as_read`, `sliver_of_an_answer_in_a_hover_card_stays_unread`.
- [x] 2.2 `app.css`: the two width steps (D2, D8). Test: `thread_card_widens_with_the_window`.
- [x] 2.3 `CommentSurface.vue`: the outside click (D6, D7). Tests: `click_outside_closes_a_pinned_thread`, `click_outside_keeps_what_is_not_a_click`, `click_outside_keeps_a_box_with_text`, `click_outside_closes_the_sheet`, `click_outside_leaves_what_it_opens`, `blank_box_gives_way_to_a_highlight`, `blank_box_tap_on_a_highlight_never_picks`. `escape_leaves_other_dialogs_alone` and the in-sight test in `web/e2e/replies.spec.ts` open the delete dialog from the keyboard.

## 3. What the Agent Is Told (Review Tier T1)

- [x] 3.1 `plugin/skills/agent-office/SKILL.md`: how to read a comment without `ask` (D1), in Answer Rules, in Comments and Asks (which calls every one of them feedback) and in Status and Result (a question needs only its reply). Test in `crates/agent-office/tests/plugin_files.rs`: `skill_tells_a_question_from_feedback`, `skill_covers_comments_and_asks`, `skill_covers_comments_around_a_submit`.
- [x] 3.2 `NOTE` in `crates/agent-office/src/service/runner.rs` says the same. Test in `crates/agent-office/tests/runner.rs`: `run_note_covers_a_question_without_ask`.

## 4. Docs (Review Tier T1)

- [x] 4.1 `DESIGN.md`, `docs/guide.md`, `docs/architecture/concepts.md`, `docs/architecture/flows.md`; `docs/roadmap.md` gains a row for taking out what is left of Ask (D4). `design_md_covers_comments` in `web/src/design/tokens.test.ts` follows.

## 5. Acceptance

- [x] 5.1 Run and record in `design.md`: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build` then `cargo build`, `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate simplify-comment-threads --strict`.
- [x] 5.2 Look at a long thread in light and dark at 1,920, 1,440, 1,000 and 375 px, scrolled, with Previous and Next, and with its quote shown whole.
