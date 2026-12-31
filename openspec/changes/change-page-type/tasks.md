# Tasks: Let a Page Change Its Type

Every step is test first. Groups run in order, and each ends with its own tests passing. Before group 1, take in `main` once `separate-yes-no-from-choices` has merged, and check that migration 12 is still free.

## 1. Store (T2: a migration and stored data)

- [ ] 1.1 `crates/ao-core/src/migrations/0012_version_types.sql` and `db.rs`: the two columns, filled from `pages.type` (D3); test `migration_0012_gives_versions_and_answers_their_pages_type` in `crates/ao-core/tests/db.rs`, from a schema 11 fixture, and the schema tests there
- [ ] 1.2 `error.rs`: `TypeChangeRefused` and its two sentences (D5); `error_codes_are_stable` in `tests/db.rs`
- [ ] 1.3 `pages.rs`: `publish` changes the type, refuses the rest, empties the state, and gives `changed_type_from` (D1, D2, D4, D6); in `tests/pages.rs`: `page_changes_between_every_pair_of_round_types`, `same_type_reports_no_type_change`, `type_change_checks_data_as_the_new_type`, `checks_and_work_pages_keep_their_type`, `other_session_cannot_change_a_type`, `type_change_empties_the_state`; `republish_with_different_type_is_refused` goes
- [ ] 1.4 `pages.rs`: `version_data` gives the type with the data; `earlier_version_reads_with_its_own_type` in `tests/pages.rs`
- [ ] 1.5 `answers.rs`, `model.rs`: a submit is checked as its version's type and stores it, and `AnswerView` carries it; in `tests/answers.rs`: `answers_keep_the_type_they_were_made_on`, `comment_on_the_version_before_a_type_change_is_accepted`, `submit_on_the_version_before_a_type_change_is_stale`
- [ ] 1.6 `docs/architecture/storage.md`: the two columns, schema 12, and that `pages.type` is the current version's; `sh scripts/docs/check-links.sh`

## 2. Service and CLI (T1)

- [ ] 2.1 `crates/agent-office/src/service/agent_api.rs`: the 409; `error_codes_map_to_http_status` in `crates/agent-office/tests/service.rs`
- [ ] 2.2 `service/browser_api.rs`: `page_type` on an earlier version and on each answer of a page read; `api_earlier_version_returns_its_type`, `api_page_answers_carry_the_type_they_were_made_on` in `tests/browser_api.rs`
- [ ] 2.3 `cli/publish.rs`: `changed_type_from`; `publish_prints_version`, `publish_prints_the_type_a_page_changed_from`, `type_change_refusals_say_what_to_do` in `tests/cli.rs`

## 3. Browser: Staged Work and Kept Text (T2: the owner's unsent work)

- [ ] 3.1 `web/src/answer/types.ts`, `staged.ts`: `Staged.type`, `fresh` takes it, and work loaded without one gets the page's (D7); unit tests in `staged.test.ts`, one of them pinning today's fingerprints
- [ ] 3.2 `web/src/answer/keptText.ts`: typed text by label, with and without the version's data, earlier edits included (D9, D10); unit tests in `keptText.test.ts` for each question type and each block input
- [ ] 3.3 `web/src/answer/versions.ts`, `api.ts`, `types.ts`: one place that reads and keeps earlier versions with their type; unit tests in `versions.test.ts`
- [ ] 3.4 `web/src/views/PageView.vue`: work of another type is taken apart, on every type of page and before anything reads it as the new one; no pre-fill across types; text is stored before the work is cleared; another tab's work is left alone (D8); `web/e2e/type-change.spec.ts`: `nothing_staged_crosses_a_type_change`, `stored_work_of_another_type_is_not_restored`, `no_pre_fill_from_an_answer_of_another_type`
- [ ] 3.5 `web/src/answer/KeptText.vue`, `app.css`, `PageView.vue`: the panel, Copy and Dismiss (D11), and the words after a refused Submit (D13); in `type-change.spec.ts`: `typed_text_is_listed_after_a_type_change`, `typed_text_from_blocks_and_drafts_is_listed`, `typed_text_is_listed_when_the_tab_was_closed`, `submit_caught_by_a_type_change_keeps_the_text`, `submit_saved_before_a_type_change_keeps_no_text`, `kept_text_goes_on_submit_dismiss_and_close`, `two_tabs_keep_typed_text_once`
- [ ] 3.6 `DESIGN.md`: the kept-text panel; `pnpm --dir web design:lint`

## 4. Browser: The Open Page (T2: what can be submitted)

- [ ] 4.1 `PageView.vue`, `app.css`: the line, Got It and the hold on Submit (D12); in `type-change.spec.ts`: `submit_waits_after_a_type_change`, `changing_the_form_ends_the_type_notice`, `no_type_notice_on_a_fresh_page`
- [ ] 4.2 `web/src/answer/AnswerEntry.vue`, `AnswerList.vue`: an answer is read as its own type, named from its own version (D14); `answer_row_from_another_type_says_what_was_sent` in `type-change.spec.ts`
- [ ] 4.3 `PageView.vue`: the report's root goes with the report (D15); in `web/e2e/item-comments.spec.ts`: `report_comments_wait_through_a_type_change`, `half_written_comment_survives_a_type_change`
- [ ] 4.4 `web/e2e/a11y.spec.ts`: `type_notice_and_kept_text_pass_axe`; the page list shows the new type's icon without a reload, in `web/e2e/list.spec.ts`: `list_follows_a_type_change`
- [ ] 4.5 `DESIGN.md`: the notice

## 5. Skill and Docs (T1)

- [ ] 5.1 `plugin/skills/agent-office/SKILL.md`: the Rounds rule, the publish output, and Superseded under Remove Pages When Done; `skill_covers_changing_a_pages_type` and `skill_covers_links_and_page_replies` in `crates/agent-office/tests/plugin_files.rs`
- [ ] 5.2 `docs/guide.md`, `docs/architecture/flows.md`, and `concepts.md` where it speaks of a page's type; `sh scripts/docs/check-links.sh`
- [ ] 5.3 `docs/roadmap.md`: this change's row

## 6. Acceptance

- [ ] 6.1 `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web typecheck`, `test`, `e2e`, `design:lint`, `sh scripts/release/test.sh`, `openspec validate --all --strict`, `sh scripts/docs/check-links.sh`
- [ ] 6.2 A copy of a real schema 11 database, made with SQLite's backup, opens in a throwaway home with every page, version and answer readable
- [ ] 6.3 By eye on a throwaway service, in light, dark and a narrow window, in Chromium and WebKit: an open options page with a note becoming a plan, a report and a blocks page, with the line, the kept text and the earlier answer's row

## Workflow Follow-Up

- At archive: the roadmap row moves to Done, and the decisions go in `docs/decisions/README.md`.
- After the release installs: one real page changes type on the owner's Mac, with the owner's yes.
