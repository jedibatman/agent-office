# Tasks: Let a Page Change Its Type

Every step is test first. Groups run in order, and each ends with its own tests passing.

## 0. Before Any Code

- [x] 0.1 Take in `main` once `separate-yes-no-from-choices` has merged and been archived, and check that migration 12 is still free
- [x] 0.2 Rebuild every MODIFIED requirement here whose text in `openspec/specs/` changed since 41edab52, "Error Shape" and "Error to HTTP Status" for certain, so the archive erases nothing; `openspec validate change-page-type --strict`, and `git diff 41edab52 -- openspec/specs` read against the deltas

## 1. Store (T3: a schema migration)

- [x] 1.1 `crates/ao-core/src/migrations/0013_version_types.sql` and `db.rs`: the two columns, filled from `pages.type` (D3); test `migration_0013_gives_versions_and_answers_their_pages_type` in `crates/ao-core/tests/db.rs`, from a schema 11 fixture, and the schema tests there
- [x] 1.2 `error.rs`: `TypeChangeRefused` and its two sentences (D5); `error_codes_are_stable` in `tests/db.rs`
- [x] 1.3 `pages.rs`: `publish` changes the type, refuses the rest, empties the state, and gives `changed_type_from` (D1, D2, D4, D6); in `tests/pages.rs`: `page_changes_between_every_pair_of_round_types`, `same_type_reports_no_type_change`, `type_change_checks_data_as_the_new_type`, `checks_and_work_pages_keep_their_type`, `other_session_cannot_change_a_type`, `type_change_empties_the_state`; `republish_with_different_type_is_refused` goes
- [x] 1.4 `pages.rs`: `version_data` gives the type with the data; `earlier_version_reads_with_its_own_type` in `tests/pages.rs`
- [x] 1.5 `answers.rs`, `model.rs`: a submit is checked as its version's type and stores it, and `AnswerView` carries it; in `tests/answers.rs`: `answers_keep_the_type_they_were_made_on`, `comment_on_the_version_before_a_type_change_is_accepted`, `submit_on_the_version_before_a_type_change_is_stale`
- [x] 1.6 `docs/architecture/storage.md`: the two columns, schema 13, and that `pages.type` is the current version's; `sh scripts/docs/check-links.sh`

## 2. Service and CLI (T2: an HTTP route, an error code and CLI output)

- [x] 2.1 `crates/agent-office/src/service/agent_api.rs`: the 409; `error_codes_map_to_http_status`, and `publish_then_get_over_socket` with the new field, in `crates/agent-office/tests/service.rs`
- [x] 2.2 `service/browser_api.rs`: `page_type` on an earlier version and on each answer of a page read; `api_earlier_version_returns_its_type`, `api_page_answers_carry_the_type_they_were_made_on` in `tests/browser_api.rs`
- [x] 2.3 `cli/publish.rs`: `changed_type_from`; `publish_prints_version`, `publish_prints_the_type_a_page_changed_from`, `type_change_refusals_say_what_to_do` in `tests/cli.rs`

## 3. Browser: Staged Work and Kept Text (T2: the owner's unsent work)

- [x] 3.1 `web/src/answer/types.ts`, `staged.ts`, `carry.ts`, `submitted.ts`: `Staged.type`, required in memory; `fresh`, `nothingStaged` and `loadStaged` take it, and `carryOver` keeps it (D7); unit tests in `staged.test.ts` and `carry.test.ts`: the type survives a carry, a save and a load, a record without one gets the page's, `writeStaged` and `clearStagedOf` keep the text of an older record of another type and leave a newer one alone, a late tab's typing gives one kept text, after `forgetLateText` neither a late write nor a late clear takes out the text kept before it, a record from a deleted page is written over with its text not kept, and today's fingerprints are pinned
- [x] 3.2 `web/src/answer/keptText.ts`: typed text by label, with and without the version's data, drafts' earlier edits moved, each named from its own version, and one text under a plain label and a name kept once (D9, D10); unit tests in `keptText.test.ts` for each question type and each block input
- [x] 3.3 `web/src/answer/versions.ts`, `api.ts`, `types.ts`: one place that reads and keeps earlier versions with their type; unit tests in `versions.test.ts`, one of them a failed read tried again
- [x] 3.4 `web/src/views/PageView.vue`: `leaveType` on every page read, the check in `shown`, every save and clear through `writeStaged` and `clearStagedOf`, and no pre-fill across types (D8); `web/e2e/type-change.spec.ts`: `nothing_staged_crosses_a_type_change`, `nothing_staged_returns_after_a_report`, `stored_work_of_another_type_is_not_restored`, `staged_work_keeps_its_type_through_a_version_and_a_reload`, `late_tab_leaves_the_other_tabs_new_picks`, `typing_in_a_late_tab_leaves_the_other_tabs_form`, `clearing_or_submitting_in_a_late_tab_leaves_the_other_tabs_work`, `no_pre_fill_from_an_answer_of_another_type`
- [x] 3.5 `web/src/answer/KeptText.vue`, `app.css`, `PageView.vue`: the panel, click to copy with its icon, and Dismiss (D11); in `type-change.spec.ts`: `typed_text_is_listed_after_a_type_change`, `clicking_kept_text_copies_it`, `typed_text_from_blocks_and_drafts_is_listed`, `typed_text_is_listed_when_the_tab_was_closed`, `earlier_edits_are_listed_when_nothing_else_is_unsent`, `submit_saved_before_a_type_change_keeps_no_text`, `kept_text_goes_on_submit_dismiss_and_close`, `two_tabs_keep_typed_text_once`, `closed_tabs_typed_text_survives_a_pick_here`
- [x] 3.6 `web/src/answer/outbox.ts`, `PageView.vue`: the type a Submit was sent on, and the words after a refusal (D13); in `type-change.spec.ts`: `submit_caught_by_a_type_change_keeps_the_text`, `submit_caught_by_a_rewrite_into_another_type_says_so`, `submit_caught_by_a_change_and_back_says_so`
- [x] 3.7 `DESIGN.md`: the kept-text panel; `pnpm --dir web design:lint`

## 4. Browser: The Open Page (T2: what can be submitted)

- [x] 4.1 `PageView.vue`, `app.css`: the line, Got It and the hold on Submit (D12), with the line in the page's `holdReload('here', …)`; in `type-change.spec.ts`: `submit_waits_after_a_type_change`, `changing_the_form_ends_the_type_notice`, `no_type_notice_on_a_fresh_page`; `background_tab_with_a_type_line_waits`, beside the other background reload tests
- [x] 4.2 `web/src/answer/AnswerEntry.vue`, `AnswerList.vue`: an answer is read as its own type, named from its own version (D14); `answer_row_from_another_type_says_what_was_sent` in `type-change.spec.ts`
- [x] 4.3 `PageView.vue`: the report's root goes with the report (D15); in `web/e2e/item-comments.spec.ts`: `report_comments_wait_through_a_type_change`, `half_written_comment_survives_a_type_change`
- [x] 4.4 `web/e2e/a11y.spec.ts`: `type_notice_and_kept_text_pass_axe`; the page list shows the new type's icon without a reload, in `web/e2e/list.spec.ts`: `list_follows_a_type_change`
- [x] 4.5 `DESIGN.md`: the notice

## 5. Skill and Docs (T1)

- [x] 5.1 `plugin/skills/agent-office/SKILL.md`: the Rounds rule, the publish output, and Superseded under Remove Pages When Done; `skill_covers_changing_a_pages_type` and `skill_covers_links_and_page_replies` in `crates/agent-office/tests/plugin_files.rs`
- [x] 5.2 `docs/guide.md`, `docs/architecture/flows.md`, and `concepts.md` where it speaks of a page's type; `sh scripts/docs/check-links.sh`
- [x] 5.3 `docs/roadmap.md`: this change's row

## 6. Acceptance

- [ ] 6.1 `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web typecheck`, `test`, `e2e`, `design:lint`, `sh scripts/release/test.sh`, `openspec validate --all --strict`, `sh scripts/docs/check-links.sh`
- [x] 6.2 A copy of a real schema 11 database, made with SQLite's backup, opens in a throwaway home with every page, version and answer readable
- [x] 6.3 By eye on a throwaway service, in light, dark and a narrow window, in Chromium and WebKit: an open options page with a note becoming a plan, a report and a blocks page, with the line, the kept text and the earlier answer's row

## Workflow Follow-Up

- At archive: the roadmap row moves to Done, and the decisions go in `docs/decisions/README.md`.
- The 0.4.0 release notes tell owners to reload open tabs once after the update, and why.
- After the release installs: one real page changes type on the owner's Mac, with the owner's yes.
