## 1. Keep Every Earlier Edit (Review Tier T1)

- [ ] 1.1 Add `web/src/answer/earlier.ts` (D4, D5, D7), with `web/src/answer/earlier.test.ts`: `keeps_every_edit_newest_first`, `same_text_is_kept_once`, `emptied_box_is_not_kept`, `only_listed_edits_are_taken_out`, `another_pages_record_is_not_loaded`, `two_tabs_add_to_one_record`, `unreadable_record_loads_nothing`.
- [ ] 1.2 In `web/src/answer/carry.ts`, give `Carried.earlierEdits` the version each edit was made on. Tests: `changed_draft_edit_goes_to_earlier_edits` in `web/src/answer/carry.test.ts` and `prefill_carries_only_compatible_items` in `web/src/answer/submitted.test.ts`.
- [ ] 1.3 In `web/src/views/PageView.vue`, load, add and take out earlier edits (D4 to D6); add `earlier` to `OutItem` in `web/src/answer/outbox.ts`; clear the record in `web/src/pages/deletePage.ts`. Tests in `web/e2e/drafts.spec.ts`: `second_rewrite_keeps_the_first_earlier_edit`, `reload_keeps_earlier_edits`, `prefill_keeps_earlier_edits`, `submit_clears_the_earlier_edits_it_showed`, `sent_edit_rewritten_before_the_reply_is_listed`, `reload_mid_send_clears_earlier_edits`, `closed_page_drops_earlier_edits`.

## 2. The Earlier Edits Tab (Review Tier T1)

- [ ] 2.1 In `web/src/pages/Draft.vue` and `web/src/app.css`, add the tabs and the list (D1), and the swap (D3). Tests in `web/e2e/drafts.spec.ts`: `earlier_edits_open_in_a_tab`, `earlier_edits_tab_from_the_keyboard`, `restore_keeps_what_you_typed_since`, `restore_is_named_for_its_draft`; in `web/e2e/answer.spec.ts`, `staged_choices_carry_over_and_changes_are_highlighted`.
- [ ] 2.2 Describe the tab in `DESIGN.md` and `docs/guide.md`, and the record in `docs/architecture/README.md`. Test: `sh scripts/docs/check-links.sh` and `pnpm --dir web design:lint`.

## 3. Acceptance

- [ ] 3.1 Run and record in `design.md`:
  - `pnpm --dir web typecheck`
  - `pnpm --dir web test`
  - `pnpm --dir web build`, then `cargo build`
  - `cargo test`
  - `pnpm --dir web e2e`
  - `pnpm --dir web design:lint`
  - `sh scripts/docs/check-links.sh`
  - `openspec validate fix-lost-draft-edits --strict`
