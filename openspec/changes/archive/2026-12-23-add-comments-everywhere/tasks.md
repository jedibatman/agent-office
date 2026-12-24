# Tasks: Add Comments Everywhere

Work test first: write a group's failing tests, see them fail, build, see them pass, tick the boxes in the commit that makes them true. Commits are unsigned. D1 to D24 are in `design.md`.

- **The web checks:** `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`.
- **The service checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`.
- **The design checks:** `pnpm --dir web design:lint` and `sh scripts/docs/check-links.sh`.

## 0. Baseline

Review tier: T0 (no code).

- [x] 0.1 Fetch, and check overlap again (`design.md`, Ordering and Overlap): `git branch -r`, `gh pr list`, the sibling worktrees. If `fix-narrow-nav` has merged, merge `origin/main` with one merge commit. If it hasn't, ask before going ahead of it. Record it in `design.md`. Test: `openspec validate add-comments-everywhere --strict` passes.
- [x] 0.2 Run every Acceptance command and record the counts in `design.md` under Baseline. Test: any failure is listed as pre-existing.

## 1. Anchors and Ask in the Service

Review tier: T2 (a public shape every client sends, and input checks).

- [x] 1.1 New `crates/ao-core/tests/fixtures/comment_items.json` (Interfaces, Group 1): a page of each of the eight types, with every item kind and part of D11, blocks nested and without ids, a `rows` input, an image with and without a caption, a blank `summary`, and every refused form of D11 and D12 with its path. Test: read by 1.2's `comment_items_match_the_shared_cases`.
- [x] 1.2 Write the failing tests in `crates/ao-core/tests/answers.rs`: `comment_items_match_the_shared_cases`, `comment_item_is_checked_in_the_version_named`, `comment_part_and_offsets_come_together`, `comment_on_a_step_not_in_state_is_accepted`, `comment_code_line_only_on_code`, `ask_is_stored_and_delivered`, `ask_accepts_only_true`, and `comment_kind_accepted_on_every_page_type` in place of `comment_kind_only_on_report_pages`. `comment_offsets_beyond_report_are_accepted`, `comment_quote_over_500_chars_rejected` and `comment_with_thread_is_refused` stay unchanged and pass. Expect FAIL.
- [x] 1.3 New `crates/ao-core/src/comment_items.rs` (`CommentItem`, `CodeAt`, `check_item`; D11, D12). `crates/ao-core/src/shapes.rs`: `CommentAnswer`, the wider `Anchor`, `check_answer` taking a comment on every type. Test: 1.2 passes.
- [x] 1.4 `crates/agent-office/tests/cli.rs`: extend `answer_comment_with_anchor` with an option on an options page; `crates/agent-office/src/cli/answer.rs` and `mod.rs`: help text for the anchor (with `help_text_is_unchanged`, if it pins it). `crates/agent-office/tests/browser_api.rs`: a paired browser posts an Ask on an options page and reads it back (`browser_posts_an_ask_on_an_item`). Test: they pass.
- [x] 1.5 Docs. `docs/architecture/flows.md`: the anchor, its item table and Ask, which the `answers` spec points at. `docs/architecture/concepts.md`: Answer's glossary entry, and a comment's two verbs. Test: `sh scripts/docs/check-links.sh` passes.
- [x] 1.6 Run the service checks; commit "Accept comments and Asks on every page type".

## 2. Threads and Retention

Review tier: T2 (what is deleted, and who may name a thread).

- [x] 2.1 Write the failing tests: in `crates/ao-core/tests/replies.rs` or `answers.rs`, beside today's, `reply_back_to_an_unanswered_comment`, `reply_to_comment_on_every_page_type`, `prune_keeps_unanswered_comments`; in `crates/agent-office/tests/cli.rs`, `thread_prints_ask_on_an_ask`. `reply_back_refused_for_a_bad_thread` keeps its case of a message with no reply. `prune_removes_only_old_taken_and_set_aside` and `prune_keeps_threads_until_page_delete` pass unchanged, or lose only an unthreaded comment they expect to go. Expect FAIL.
- [x] 2.2 `crates/ao-core/src/replies.rs`: `Entry::role` without the page type, `check_reply_back` asking for a reply only of a message, `ThreadEntry.ask` (D13). `crates/ao-core/src/answers.rs`: `prune` keeps comments. `crates/agent-office/src/cli/{mod,reply,thread}.rs`: "comment" for "report comment" in the help, and the same words in `help_text_is_unchanged` (`crates/agent-office/tests/cli.rs`). Test: 2.1 passes.
- [x] 2.3 Docs. `docs/architecture/flows.md` (replies, the lifecycle diagram's notes, thread entries), `storage.md` (`answers`, `replies`), `concepts.md` (Replies, Reply, Thread). Test: `sh scripts/docs/check-links.sh` passes.
- [x] 2.4 Run the service checks; commit "Keep comments with their page and let them be replied to at once".

## 3. What Starts a Run

Review tier: T3 (starts a process with nobody watching).

- [x] 3.1 Write the failing tests. `crates/ao-core/tests/runs.rs`: `plain_comment_rides_until_the_page_stops_waiting`, `ask_starts_a_run_while_the_page_waits`, `plain_comment_starts_a_run_on_a_report_or_closed_page`, `open_run_claims_starters_before_riders`. `crates/agent-office/tests/runner.rs`: `riders_take_no_failure_for_a_starter_too_long_to_show`, `run_note_says_an_ask_changes_nothing`. Every existing test in both files passes unchanged. Expect FAIL.
- [x] 3.2 `crates/ao-core/src/answers.rs`: `waiting_sql!`, used by `waiting_on_you`, `plain_sql!` and `starts_sql!` (D14). `crates/ao-core/src/runs.rs`: `CANDIDATES_SQL` by `starts_sql!`; `open_run` claims through `claim_for_run`, opens nothing without a starter, and returns `OpenedRun.lead`. Test: the `runs.rs` tests pass, and `waiting_on_you_*` pass unchanged.
- [x] 3.3 `crates/agent-office/src/service/runner.rs`: when the text holds none of the lead, narrow the run to the lead, release the rest, and end `failed` without spawning; the fits-alone fallback looks at the lead only; `NOTE` gains the Ask line (D14). Test: `run_note_says_an_ask_changes_nothing`, `riders_take_no_failure_for_a_starter_too_long_to_show`, `oversized_batch_narrows_to_an_answer_that_fits_alone` and `answer_too_long_to_show_never_spawns` pass.
- [x] 3.4 Docs. `docs/architecture/flows.md` (Unattended Reopen), `concepts.md` (the Reopen Policy), `docs/guide.md` (what can reopen a session). Test: `sh scripts/docs/check-links.sh` passes.
- [x] 3.5 Run the service checks; commit "Let an Ask start a run and plain comments ride along".

## 4. The Comment Surface

Review tier: T2 (a large move that must change nothing).

- [x] 4.1 Move `web/src/report/{anchor,layer,finish}.ts`, `comments.ts` (as `threads.ts`), their tests, and `Comment{Control,Box,Layer,Sheet,Status}.vue` and `ThreadCard.vue` to `web/src/comment/` with `git mv`; fix imports only. Test: `pnpm --dir web typecheck` and `test` pass with no assertion changed.
- [x] 4.2 New `web/src/comment/CommentSurface.vue` from `ReportView.vue`'s comment code (D15; Interfaces, Group 4), mounted by `web/src/views/PageView.vue` right after `ReportView`, on report pages only for now. `ReportView.vue` keeps the body. `web/src/comment/highlight.css` takes the `::highlight` rules, loaded by `report.css` and `app.css` (D20). Test: every test in `web/e2e/{comments,report,chart,code,replies,a11y,preview}.spec.ts` passes with no assertion changed, except paths in `comment_highlight_skips_code_view_parts` and any that read the moved CSS (`web/src/design/tokens.test.ts` lists the sheets and the pinned rule).
- [x] 4.3 Run the web checks; commit "Move report comments into one comment surface".

## 5. Items, Parts and Places

Review tier: T2 (marks across every page type, and which words a comment lands on).

- [x] 5.1 Write the failing tests.
  - `web/src/comment/items.test.ts`: `items_match_the_shared_cases`, `item_keys_are_unique_and_stable`. `comment_items.json` gains a blank-named item with two parts that have text (the first names it) and one with none (its kind does), from group 1's review (D11).
  - `web/src/comment/anchor.test.ts`: `part_offsets_count_only_the_part`, `place_is_strict_across_versions_and_on_live_text`, `section_matches_by_heading_then_position`, `code_line_comes_from_the_selected_rows`.
  - `web/e2e/item-comments.spec.ts` (new): `comment_on_selected_words_on_every_page_type`, `selection_across_parts_is_cut_to_the_first`, `unmarked_text_offers_no_comment`, `clicking_a_highlight_in_an_option_never_picks`, `selecting_words_in_a_label_never_picks`, `comments_work_on_locked_and_closed_pages`, `markers_follow_a_banner_that_arrives`, `comments_in_a_report_and_around_it_show_together`, `comment_carries_to_a_version_that_keeps_its_words`, `comment_with_an_ambiguous_quote_is_outdated`, `report_comment_carries_past_an_edit`, `step_comment_is_outdated_when_the_step_is_rewritten`, `preview_draws_no_comment_controls`. The draft in the first one is a Markdown draft, since a plain one is still a box until group 8.

  Expect FAIL.
- [x] 5.2 New `web/src/comment/items.ts` and `context.ts` (Interfaces, Group 5). `web/src/comment/anchor.ts`: the wider `Anchor`, `anchorOf` over marked parts, `placeOfThread` (D17), `code` from rows. Test: the unit tests pass.
- [x] 5.3 Mark items and parts: `web/src/pages/{PageHeader,QuestionCard,OptionCard,Decisions,Plan,Draft,Checks,ResultBox}.vue`; `web/src/blocks/{BlockList,InputFrame,GroupBlock,TextBlock,CalloutBlock,TableBlock,CodeBlock,DiffBlock,ImageBlock,RowsInput}.vue`; `web/src/code/{CodeView,DiffView}.vue` (a `data-ao-file` on each diff file). Other's card gets no marks. Nothing is marked without a provider (D16). Test: `preview_draws_no_comment_controls` passes, and `anchor_offsets_skip_code_view_parts` passes unchanged.
- [x] 5.4 `CommentSurface.vue`: the article as a root on every type, the layer over it (D15), repainting by `MutationObserver` (D20), the capture-phase click (D19), carried comments (D4). `web/src/views/PageView.vue` mounts it on every type and gives `AnswerList` its threads. `web/src/comment/threads.ts`'s `indexOrder` takes a place from any version's comment, in D20's order. `web/src/answer/CommentIndex.vue`: "Made on version N", with "Outdated" or "Not shown now". `index_says_outdated_only_once_the_page_is_drawn` replaces its old name. These change only that wording, and their data where a quote now carries: `comments_index_lists_every_comment`, `older_version_comment_is_listed_not_highlighted`, `comments_index_follows_the_report_then_older_versions` and `closing_a_card_whose_quote_went_returns_to_its_row` in `web/e2e/comments.spec.ts`, `comment_on_selected_report_text` in `web/e2e/report.spec.ts`, `index_order_follows_the_report_then_older_versions` in `web/src/comment/threads.test.ts` (the order it expects: a comment placed on the version shown is listed by its place, whichever version it was made on), and the note checks in `web/src/answer/CommentIndex.test.ts`. Test: 5.1 passes, and every other comment test passes unchanged.
- [x] 5.5 Docs. `DESIGN.md` Comments (where comments work, clicks on highlighted words), `docs/guide.md` (commenting on any page, what carries), `docs/architecture/README.md` (Web UI). Test: the design checks pass.
- [x] 5.6 Run the web checks; commit "Comment on selected words on every page type".

## 6. Icons, Ask and the Keyboard

Review tier: T2 (controls inside every form, focus rules).

- [x] 6.1 Write the failing tests.
  - `web/src/comment/roving.test.ts`: `roving_moves_between_items_and_verbs`.
  - `web/src/answer/firstControl.test.ts`: `item_icons_never_take_change_answer_focus`.
  - `web/e2e/item-comments.spec.ts`: `item_icons_show_for_the_innermost_item`, `comment_on_a_whole_item`, `item_icons_always_show_on_touch`, `item_icons_never_pick_the_option`, `ask_sends_a_comment_that_wants_an_answer`, `item_icons_take_one_tab_stop_per_question`, `whole_item_comment_works_from_keyboard`, `tab_from_a_form_selection_reaches_comment`. From review: `nothing_lies_under_the_item_icons`, `item_icon_tooltip_stays_under_the_pointer`, `renaming_an_item_keeps_focus_on_its_icon`, `focus_returns_when_the_icons_item_is_gone`, `item_icons_skip_what_takes_no_comment`, `comment_controls_do_not_print`; `preview_draws_no_comment_controls` looks for the icons too.
  - `web/e2e/comments.spec.ts`: `thread_card_offers_reply_before_the_agent_replies` replaces `thread_card_offers_no_reply_before_the_agent_replies`; `comment_control_sits_at_the_selection_end` checks both icons.
  - `web/src/comment/ThreadCard.test.ts`: `reply_shows_once_your_comment_is_stored` replaces `reply_shows_only_after_an_agent_reply`.
  - `web/src/icons/Icon.test.ts`: `every_mapped_icon_exists` lists Ask's icon.
  - `web/e2e/pages.spec.ts`: `agent_html_in_fields_renders_as_text` allows the item icons' own SVGs and counts them exactly on every page it opens.
  - `design_md_covers_comments` and tests that find Comment by its printed word use its accessible name.

  Expect FAIL.
- [x] 6.2 New `web/src/comment/CommentTools.vue` and `roving.ts` (D3, D21), placed in the components of 5.3 with room kept in each head (an item without one, such as the summary or a text block, has them in its corner, and only its first line or two wrap earlier: `laptop_layout_unchanged` passes unchanged), one shared tooltip for them all; `web/src/pages/OptionCard.vue`'s `pickCard` leaves them alone, and their margin is the toolbar's own padding; `web/src/answer/firstControl.ts` skips them; `web/src/icons/map.ts` gains Ask. Buttons named after options now exist, so locators such as `{ name: 'More' }` in `web/e2e/{blocks,mockups,a11y}.spec.ts` may match two: those gain `exact: true` and nothing else changes in them. Test: the icon and keyboard tests pass.
- [x] 6.3 `CommentControl.vue` (two icons), `CommentBox.vue` (the Ask heading, name and line), `ThreadCard.vue` (Ask tag, Reply once a comment you made is stored: `web/src/comment/ThreadCard.test.ts` gains `no_reply_on_an_agents_comment`), `CommentIndex.vue` (Ask tag), `threads.ts` (`ask`), `CommentSurface.vue` (`start`, focus back to the icon). Test: the rest of 6.1 passes.
- [x] 6.4 Measure a 300-block page's load against group 5's commit, and record both p95s in `design.md`. Test: `page_load_p95_under_200ms` passes. The 300-block page's median p95 is under 200 ms on both builds; on a loaded machine each build went over it in 2 of 14 runs, as recorded.
- [x] 6.5 Docs. `DESIGN.md` (item icons, the two-icon control, Ask, the Icons section), `docs/guide.md` (icons, Ask, the keyboard), `docs/architecture/README.md` (the Known Gap on caret browsing goes). Test: the design checks pass.
- [x] 6.6 Run the web checks; commit "Comment on or ask about a whole item".

## 7. Item Markers and the List

Review tier: T1 (drawing over existing state).

- [x] 7.1 Write the failing tests in `web/e2e/item-comments.spec.ts`: `outdated_comment_marks_its_item`, `comment_on_a_removed_item_is_listed_only`, `hidden_item_comment_is_not_outdated`, `item_marker_steps_through_its_threads`, `index_show_unfolds_the_group_of_a_comment`; and in `web/src/answer/CommentIndex.test.ts`, `index_orders_items_before_their_words`. Expect FAIL.
- [x] 7.2 New `web/src/comment/ItemMarker.vue` (D18), drawn by `CommentLayer.vue`; `ThreadCard.vue` Previous and Next; `CommentsShown.places` in place of `located`, through `PageView.vue`, `AnswerList.vue` and `CommentIndex.vue`; Show opens a folded group through `BlocksPage.vue`'s new `reveal(key)`. Test: 7.1 passes.
- [x] 7.3 Docs. `DESIGN.md` (the item marker, Outdated), `docs/guide.md` (Outdated comments). Test: the design checks pass.
- [x] 7.4 Run the web checks; commit "Mark items that have comments and list Outdated ones".
- [x] 7.5 Three faults found in earlier reviews, in the same commit:
  - `ThreadCard.vue` marks a comment an agent made with the Agent tag, not "You". Test: `no_reply_on_an_agents_comment` checks it.
  - A text that opens with code or a table inside a list or a quote starts below the icons. Test: `code_in_a_list_starts_below_the_icons`, which also checks that code later in a text isn't pushed down.
  - A long unbroken word in a summary wraps. Test: `long_word_in_a_summary_wraps`; `laptop_layout_unchanged` passes unchanged.
- [x] 7.6 From review:
  - The count, Previous and Next move to the quote's line, so an open card doesn't grow when a new version brings them. Test: `open_card_stays_put_when_its_item_gains_a_thread`, at 1280, 375 and 320 px.
  - At 320 px on touch nothing lies under the icons: a diff's header takes two lines in a narrow window, and a wrapped heading in Markdown has lines as tall as its letters. Test: `nothing_lies_under_the_item_icons` at 320 px and on touch, `narrow_diff_header_keeps_its_path`.
  - `item_marker_steps_through_its_threads` checks an unseen reply; `refused_whole_item_comment_draws_no_marker`.

## 8. Drafts Open as Text

Review tier: T1 (one page type; the staged edit must survive).

- [x] 8.1 Write the failing tests in `web/e2e/item-comments.spec.ts`: `draft_opens_as_text_with_edit_text`, `edited_draft_text_offers_no_comment`. In `web/e2e/{answer,layout}.spec.ts`, `web/e2e/pages.spec.ts` (`each_page_type_renders_from_fixture`, `agent_html_in_fields_renders_as_text`) and `web/e2e/finder.spec.ts` (`finder_escape_returns_focus`), tests that use a plain draft's box press Edit Text first, and again after a reload (`each_type_shows_its_submitted_answer`); `draft_opens_as_text_with_edit_text` covers a submitted edit after a reload, and a new version published while a restored box has focus. `reload_keeps_staged_choices_and_draft_edits`, `changed_draft_edit_goes_to_earlier_edits` and `edit_text_sits_on_the_title_row` keep their assertions. In `web/src/comment/marks.test.ts`, `other_and_your_own_words_are_not_marked` presses Show Rendered before its two assertions on an edited draft, which stay as they are (added while building: an unsent edit opens in its box), and `shared_cases_are_drawn_as_their_data` loses its exception for plain drafts, so every text must be drawn (added while building). Expect FAIL.
- [x] 8.2 `web/src/pages/Draft.vue`: every editable draft opens as text (D9), with Edit Text and Show Text, or Show Rendered on a Markdown one, drawing the current text on both paths, in the box only by D9's rule; the text part is marked only for the agent's text (D16). Test: 8.1 passes, and `change_answer_unlocks_the_form` passes unchanged. `web/e2e/drafts.spec.ts` checks each path your edit takes (Show Text, a reload, a new version, a submit, a refused one, Change Answer), focus, and a plain draft's exact text.
- [x] 8.3 Docs. `DESIGN.md` (draft cards), `docs/guide.md` (drafts). Test: the design checks pass.
- [x] 8.4 Run the web checks; commit "Open drafts as text".
- [x] 8.5 Three faults found in group 7's review, in the same commit:
  - "Made on version N" is whole on an Ask's card at 320 px: the time is cut short first. Test: `version_note_is_whole_in_a_narrow_card`, for your own Ask and an agent's; `open_card_stays_put_when_its_item_gains_a_thread` passes unchanged.
  - A cut quote on a thread card is a button that shows it whole, and cuts it again on the next press (`CardQuote.vue`); one that fits stays plain text, and nothing an agent does opens or cuts it. Test: `cut_quote_is_whole_on_a_press` at 1280, 375 (touch) and 320 px, and `quote_is_a_button_only_when_cut`.
  - In `app.css` the comment on fences stands above the inline code rule again.
- [x] 8.6 From review:
  - After a new version rewrites the words before the caret in an open box, the caret goes to the end, not into the middle of a new word. Test: `typing_goes_on_at_the_end_of_a_rewritten_draft`.
  - Edit Text, Show Text, Show Rendered and Reset to Agent Text are named with their draft. Test: `draft_buttons_are_named_for_their_draft`.
  - A quote that fits once the window widens stays a button while it has focus. Test: `focused_quote_stays_a_button_once_it_fits`.

## 9. The Ask Pill

Review tier: T2 (the reply pill's rules change).

- [x] 9.1 Write the failing tests. `web/src/answer/replyNotes.test.ts`: `ask_pill_states`. `web/e2e/replies.spec.ts`: `ask_pill_waits_then_shows_the_answer`, `ask_pill_hides_until_something_new`, `ask_pill_gives_focus_to_the_thread_when_it_goes`. Every existing pill test passes unchanged. Expect FAIL.
- [x] 9.2 `web/src/answer/replyNotes.ts`: `pillOf`, and an Ask's reply seen only by its card or Show (D22). `web/src/answer/ReplyPill.vue`: the waiting and answered words and Hide. `web/src/views/PageView.vue`: wires them. Test: 9.1 passes.
- [x] 9.3 Docs. `DESIGN.md` (the pill's states), `docs/guide.md` (waiting for an answer). Test: the design checks pass.
- [x] 9.4 Run the web checks; commit "Show an Ask waiting and answered in the pill".
- [x] 9.5 In the same commit:
  - Restore, beside an earlier draft edit, is named with its draft, as the other draft buttons are. Test: `restore_is_named_for_its_draft`.
  - The pill's other cases (D22, "As built"). Tests, in `web/e2e/replies.spec.ts`: `focus_stays_in_the_ask_pill_while_it_changes`, `ask_pill_follows_every_ask`, `ask_pill_waits_through_an_outage_and_stops_when_refused`, `ask_pill_covers_no_control_when_narrow`, `ask_pill_does_not_print`; in `replyNotes.test.ts`: `ask_reply_is_seen_only_by_its_card`, `ask_pill_waits_from_sent_to_answered`, `hide_puts_away_both_ask_forms_alone`, `pill_threads_are_those_it_counts`.
- [x] 9.6 Review fixes (D22), in their own commit:
  - An answer is read only in sight. Tests: `ask_answer_is_read_only_in_sight`, `ask_reply_is_seen_only_by_its_card`.
  - No Show behind a compose box. Tests: `no_show_behind_a_compose_box`, `ask_pill_covers_no_control_when_narrow`.
  - The pill never scrolls the page as you type. Tests: `typing_near_the_edge_stays_put_as_an_answer_comes`, `typing_near_the_edge_stays_put_as_a_reply_comes`, `what_you_move_to_by_key_stops_above_the_pill`.
  - A new Ask brings a hidden pill back, a plain comment's thread doesn't. Test: `ask_pill_hides_until_something_new`.
  - An Ask and its answer in one read, unread answers kept when you leave, and a refused reply on an Ask that waits. Tests: `ask_and_its_answer_in_one_read_keep_focus_on_hide`, `unread_answers_are_kept_for_when_you_come_back`, `unread_answers_to_asks_outlast_leaving_the_page`, `refused_reply_leaves_the_ask_waiting`, `refused_reply_leaves_the_comment_awaiting`.

## 10. The Skill, Accessibility and Docs

Review tier: T2 (the skill tells agents what a comment authorises).

- [x] 10.1 Write the failing tests. `crates/agent-office/tests/plugin_files.rs`: `skill_covers_comments_and_asks`; `skill_covers_message_replies` and `skill_states_required_rules` pass unchanged. `web/e2e/a11y.spec.ts`: `a11y_item_comments_light_and_dark`. `web/src/design/tokens.test.ts`: `design_md_covers_comments` checks the new names. Expect FAIL.
- [x] 10.2 `plugin/skills/agent-office/SKILL.md` (D23): the anchor, Ask, answering comments, older versions, comments with a Submit, bursts, in Rounds, Links and Replies, How Answers Reach You, Answer Rules, Approval Rules and When You Are Reopened. Test: `skill_covers_comments_and_asks` passes, and an agent that reads only the skill answers an Ask correctly in the group review.
- [x] 10.3 Fix what axe finds; finish `DESIGN.md`. Test: the other tests of 10.1 pass.
- [x] 10.4 `docs/roadmap.md`: this change's row says it is built and in review. `docs/architecture/README.md`: Known Gaps rechecked. Test: `sh scripts/docs/check-links.sh` passes.
- [x] 10.5 Run the service, web and design checks; commit "Teach agents about comments and Asks".
- [x] 10.6 In the same commit, what was left over from group 9:
  - A window that narrows under an open compose box keeps focus in the pill, or on the thread. Test: `narrowing_with_a_compose_box_keeps_focus_in_the_pill`.
  - A refused reply on a comment the agent still has: the marker and the row name both, and the row holds the words at 1280, 600, 375 and 320 px. Tests: `refused_reply_leaves_the_ask_waiting` (its assertion on the row's words changed, with the clock now beside them), `thread_words_name_a_refused_reply_and_the_wait`.
  - The "Reply Pill" and "Comment States" requirements say so. Test: strict validation passes.
  - A page that is gone drops its unread answers and its Hide. Tests: `a_page_that_is_gone_keeps_nothing_of_its_pill`, `forget_pill_drops_one_page_alone`.
- [x] 10.7 Review fixes (D23), in their own commit:
  - Only a Submit authorises anything consequential; one rule for a stale Submit; a page keeps an Ask's answer until the owner writes again; `status` isn't for an Ask. Tests, each pin shown to fail without its sentence: `skill_covers_comments_and_asks`, `skill_covers_comments_around_a_submit`.
  - The Comments index keeps 10 rem for the comment's text, and is narrow under 48 rem. Test: `index_text_keeps_its_room_beside_the_longest_state`.
  - The axe test covers a text block too: `a11y_item_comments_light_and_dark`.

## 11. Acceptance

Review tier: T0 (integration checks; no new behaviour).

- [x] 11.1 Run every Acceptance command and record the date, commit and counts in `design.md` under Baseline.
- [x] 11.2 Fetch; if `origin/main` moved, merge it with one merge commit and run the Acceptance commands again; record it under Ordering and Overlap. Test: `git merge-base --is-ancestor origin/main HEAD` succeeds.

## 12. Branch Review Fixes

Review tier: T2 (what a run is told a comment authorises; the rest is small).

Each new test, and each new pin or case in an old one, was seen to fail first.

- [x] 12.1 A quote takes only text that shows (D16): undrawn text is left off a selection's ends, on items and in a report's body. Test: `triple_click_quotes_only_text_that_shows` (`web/e2e/item-comments.spec.ts`, as every browser test here).
- [x] 12.2 Show opens code or a diff file closed over its comment, from the list and from the pill (D20). Test: `show_opens_closed_code_over_its_comment`.
- [x] 12.3 A long unbroken word in a plan section's heading wraps short of its icons. Test: `nothing_lies_under_the_item_icons`, with such a heading in its plan.
- [x] 12.4 The run's note says that only a Submit is a yes, and `docs/architecture/{concepts,flows}.md` say "anything consequential" (D2, D14). Test: `run_note_says_only_a_submit_is_a_yes` (`crates/agent-office/tests/runner.rs`).
- [x] 12.5 A run's text says when more answers are held, as the hooks do (D14). Tests: `run_says_when_more_answers_are_held`, `run_given_one_answer_alone_says_the_others_are_held`.
- [x] 12.6 The skill keeps a page with any reply the owner may not have read, not only an Ask's (D23). Test: `skill_covers_comments_around_a_submit`.
- [x] 12.7 `code` is left out for a line below 1 (D11). Test: `code_line_comes_from_the_selected_rows` (`web/src/comment/anchor.test.ts`).
- [x] 12.8 A name whose first 500 characters are blank gives way to the stand-in (D11). Test: `name_cut_to_white_space_gives_way_to_the_stand_in` (`web/src/comment/items.test.ts`).
- [x] 12.9 A comment on a whole block without an id is Outdated once the block at its place has another name (D17). Test: `whole_block_by_position_keeps_only_its_own_name`.
- [x] 12.10 A carried quote isn't put together from two cells (D17). Test: `carried_quote_never_joins_two_cells`.
- [x] 12.11 Focus goes back to, and stays on, the icon of the same item when a version or a state patch moves it (D21). Tests: `closing_a_box_finds_its_item_where_it_moved`, `focus_on_an_icon_stays_with_its_item`, `item_now_finds_what_a_version_moved`.
- [x] 12.12 An open card, box or sheet doesn't print. Test: `open_comment_surfaces_do_not_print`.
- [x] 12.13 Words only: what an older build does with a comment on an item (Global Constraints, Migration Plan), what a comment never sent says in the list (`web/src/answer/CommentIndex.vue`), and the 300-block page's record (6.4).
- [x] 12.14 Run the service, web and design checks; commit "Fix what the branch review found".
- [x] 12.15 What the confirmation of 12 found on the service side: the note's outside writes name merging a pull request and live changes, and "deleting" means files or data; a kept page goes once the owner writes again; the line about more held answers is dropped when one answer fits only without it. Tests: `run_note_says_only_a_submit_is_a_yes`, `skill_covers_comments_around_a_submit`, `run_drops_the_held_line_when_one_answer_fits_only_without_it`.
- [x] 12.16 What the confirmation of 12 found on the browser side: in a report, the control is level with the last line that shows, and stays when a triple-click opens the fold it is on (D16); `DESIGN.md` says when focus stays on an icon whose item is gone (D21). Test: `control_keeps_to_text_that_shows_in_a_report`.
- [x] 12.17 The kept control of 12.16 quotes what its words say now when the text changes in place, and follows a resize after a fold has opened in its selection (D16). Tests: `control_quotes_what_the_selected_text_says_now`, `control_keeps_to_text_that_shows_in_a_report`.
- [x] 12.18 The selection is recorded with the control that is offered for it, since the pointer can go up before `selectionchange`: a report's late colour puts a selection made by clicks back too (12.16 had lost that). Test: `late_colour_keeps_a_selection_made_by_clicks`.
- [x] 12.19 Escape closes the control once for a selection, also where a fold has opened in it, and a selection made again after another is offered again, however fast (D16, D21). Test: `escape_closes_the_control_once_for_a_selection`. The tests that click in a report's code wait until it is drawn with its colours.

## Acceptance

From the repo root, all must pass (see `docs/development.md`):

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --workspace`
- `pnpm --dir web typecheck`
- `pnpm --dir web test`
- `pnpm --dir web build` (then `cargo build`, so the service embeds the new UI)
- `pnpm --dir web e2e`
- `pnpm --dir web design:lint` (no errors)
- `sh scripts/docs/check-links.sh` (no broken links)
- `openspec validate add-comments-everywhere --strict`

## Workflow Follow-Up

- Plan review before group 0, recorded in `design.md`'s Review Record; the owner answers Open Question 1 at plan approval.
- Branch review at T3, because group 3 starts runs with nobody watching: six reviewers and a verifier, recorded in the Review Record.
- Then the archive on the branch, as the plan's approval covers: `openspec archive add-comments-everywhere --yes`, the roadmap row to Done, D1 to D24 in `docs/decisions/README.md`, `openspec validate --all --strict` and `sh scripts/docs/check-links.sh` clean.
- Then the pull request, on the owner's yes.
- After the merge, with the owner's yes (it changes the machine): install the release, publish closed test pages under fresh ids so nothing notifies, and in the owner's browser check, in light and dark: a comment and an Ask on an option by icon and by selection; that the card still picks everywhere else; an Ask's pill through to its answer; a carried and an Outdated comment after a new version; a draft opened as text; the keyboard path; a narrow window. Delete the pages, and record it.
