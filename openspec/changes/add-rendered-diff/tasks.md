## 1. The Model and the Drawing (Review Tier T2)

- [x] 1.1 In `web/src/text/tokens.ts`, moved out of `Markdown.ts`, draw through a `Draw` context (D15), with `markdown.test.ts` unchanged and passing, and `no-html-sinks.test.ts` naming the new file.
- [x] 1.2 In `web/src/code/renderedModel.ts`, `isMarkdownFile`, `align` and `renderHunk` (D3, D8 to D11), with `renderedModel.test.ts`: `rendered_words_are_marked`, `rendered_formatting_changes_are_marked`, `rendered_lists_and_tables_pair_their_parts`, `rendered_code_merges_by_line`, `rendered_front_matter_is_code`, `rendered_alignment_gives_up_past_its_limits`.
- [x] 1.3 In `web/src/code/RenderedDiff.ts`, draw the model, unified and split (D12 to D14), with `RenderedDiff.test.ts`: `rendered_leaves_hold_the_patch_text_at_their_offsets`, `rendered_repeated_text_has_its_own_offset`, `rendered_strikethrough_is_not_a_removal`, `rendered_draws_no_agent_markup`, `rendered_new_file_draws_clean` (a deleted one too), `rendered_says_when_nothing_shows`.
- [x] 1.4 In `web/src/code/DiffView.vue`, the Rendered button and `div.diff-raw` (D3, D4), with `DiffView.test.ts`: `rendered_button_only_on_markdown_files`, `rendered_keeps_the_patch_text` (with the gap markers, Copy, and the button disabled in a preview).
- [x] 1.5 In `DESIGN.md`, `web/src/theme.css` and `web/src/code/code.css`, the tokens and styles (D13), with `tokens.test.ts`: `change_tints_meet_contrast`, `design_md_covers_rendered_diffs`.

## 2. Comments in Rendered (Review Tier T2)

- [x] 2.1 In `web/src/comment/rendered.ts` and `anchor.ts`, `sourceRange` and `shownRanges` (D6, D7), with `rendered.test.ts`: `rendered_selection_quotes_the_new_version`, `rendered_removed_words_quote_the_old_line`, `rendered_ranges_skip_the_other_version`, `rendered_ranges_find_unchanged_words_of_the_old_line`, `rendered_range_without_words_stays_on_the_rows`.
- [x] 2.2 In `web/src/comment/CommentSurface.vue` and `CommentLayer.vue`, by `ranges`: paint, notice what changed, measure, scroll to a thread, unfold, place the control and the compose box, and put the selection back (`recoloured`, `backToText`) through them; open the diff from `showThread` alone; open the fold of a comment that was highlighted in Rendered (D7).
- [x] 2.3 In `web/e2e/rendered.spec.ts`: `rendered_toggle_shows_the_marked_document`, `rendered_split_shows_both_documents`, `comment_in_rendered_lands_on_the_patch` and `comment_in_rendered_lands_on_the_patch_split` (words, a removed word, a table cell and a code line), `cancel_in_rendered_keeps_the_selection`, `new_version_keeps_rendered_on`, `leaving_rendered_opens_the_fold_of_a_comment`, `comment_shows_in_both_views`, `rendered_works_in_a_report`, `opening_a_comment_without_words_returns_to_the_diff`; in `web/e2e/a11y.spec.ts`: `a11y_rendered_diff_light_and_dark`.

## 3. Skill and Docs (Review Tier T1)

- [x] 3.1 In `plugin/skills/agent-office/SKILL.md`, whole-file context for Markdown diffs, with `skill_covers_rendered_diffs` in `crates/agent-office/tests/plugin_files.rs`.
- [x] 3.2 In `docs/guide.md`, `docs/architecture/security.md` and `docs/roadmap.md`, say what Rendered does.

## 4. Acceptance

- [ ] 4.1 Run and record in `design.md`: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build` then `cargo build`, `cargo test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate add-rendered-diff --strict`.
- [ ] 4.2 Check a comment made in Rendered, unified and Split, in WebKit as well as Chromium.
- [ ] 4.3 An independent review of the branch ends with no material findings.
