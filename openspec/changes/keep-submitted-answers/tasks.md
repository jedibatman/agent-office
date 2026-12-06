# Tasks: Keep Submitted Answers

## 1. Earlier-Version Route (Tier T2)

- [ ] 1.1 `crates/ao-core/src/pages.rs`: read-only `version_data(id, v)` per D3a. Test: `crates/ao-core/tests/pages.rs` `version_data_reads_kept_versions_only`.
- [ ] 1.2 `crates/agent-office/src/service/browser_api.rs`: `GET /api/pages/{id}/versions/{v}` per design D3a. Test: `crates/agent-office/tests/browser_api.rs` `api_earlier_version_returns_its_data`, `api_pruned_version_is_version_gone`; existing `unknown_api_route_is_404_after_auth` passes.
- [ ] 1.3 `web/src/api.ts`: `fetchVersion(id, v)`. Test: `web/src/api.test.ts` `fetch_version_reads_the_version_route`.
- [ ] 1.4 Group gate: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm --dir web typecheck`, `pnpm --dir web test` pass.

## 2. Reading an Answer Back (Tier T1)

- [ ] 2.1 `web/src/answer/submitted.ts`: `yourAnswer(answers, version)` (latest person-made `answer` for the version by `made_ms`, any status), `earlierAnswer(answers, version)` (the same for any earlier version) and `isLocked({ answer, changing, closed, state })` (locks only a standing answer) per design D3–D5. Test: `web/src/answer/submitted.test.ts` `your_answer_ignores_agents_messages_and_other_versions`, `earlier_answer_takes_the_latest_earlier_version`, `lock_ends_on_result_close_set_aside_or_changing`.
- [ ] 2.2 `web/src/answer/submitted.ts`: `readAnswer(type, data, answerData, version, title, created)` turning a payload back into form state for options, decisions, plan and draft (Other, notes, partial decisions, edited drafts with `base`), `undefined` for data it can't read. Test: `read_answer_round_trips_every_type` (`buildAnswer` → `readAnswer` → `buildAnswer` equal), `read_answer_ignores_unreadable_data`.
- [ ] 2.3 `web/src/answer/submitted.ts`: `prefill(type, fromData, answer, toData, toVersion, title, created)` (`readAnswer` against the earlier data, `carryOver`, then the stricter note rule) per D3. Test: `prefill_carries_only_compatible_items` (an unchanged pick and its note carry; changed options, a removed option, a changed plan section, changed draft text and a note on a changed item don't; the page note carries only with a pick), `prefill_of_unreadable_answer_is_undefined`.
- [ ] 2.4 `web/src/answer/submitted.ts`: `sameAsAnswer(type, data, work, answerData)` (built payload equals the answer as sorted JSON) and `answerLines(type, data, answerData)` per design D8. Test: `same_as_answer_compares_payloads`, `answer_lines_name_items_and_cut_long_text`.
- [ ] 2.5 Group gate: `pnpm --dir web test` and `pnpm --dir web typecheck` pass.

## 3. The Form After Submit (Tier T2)

- [ ] 3.1 `web/src/views/PageView.vue`: the `changing` flag and the work shown (staged work, else your answer read back, else empty), Submit copying the work shown into `staged` before today's submit, the `changing` on and off paths (a change you make, differing carry-over, another page under the same id), the saved-copy rule, and the stand-in answer tied to its page id, creation time and version (D4); on a closed page, your answer greyed (D5); on a new version, unchanged work dropped before carry-over (D6). Test: `web/e2e/answer.spec.ts` `submitted_picks_stay_on_the_form`, `each_type_shows_its_submitted_answer`, `closed_page_shows_your_submitted_answer`; `race_banner_names_saved_version` also checks version 2 isn't read-only and has no Submitted tags.
- [ ] 3.2 `web/src/views/PageView.vue`, `web/src/answer/{types,staged}.ts`: the new-version pre-fill (D3): `prefilledFrom` on `Staged`, kept by `readStaged` when a number and dropped by `stage()` and Submit; the conditions (including no pending answer or stand-in) re-checked on every change and run once per page, creation time and version, `earlierAnswer`, `fetchVersion` with its cache, `prefill`, a late read applied only if the conditions still hold, marks replaced, `prefilledFrom` and the pre-fill line, nothing on a failed or pruned read. an untouched pre-fill dropped before carry-over (D6). Test: `web/src/answer/staged.test.ts` `read_staged_keeps_prefilled_from`; `new_version_pre_picks_from_your_last_answer`, `untouched_prefill_is_redone_on_the_next_version`, `pruned_version_pre_picks_nothing`, `prefill_never_overwrites_your_picks`; existing `race_banner_names_saved_version` extended to expect the version 1 picks on version 2 with the pre-fill line.
- [ ] 3.3 `web/src/views/PageView.vue`, `web/src/app.css`: the lock (choices disabled, Read Only tag, the Held and working lines, Submit off), its ends, and Change Answer on every open answered page, `aria-disabled` with its reason whenever the form isn't locked (D5). Test: `form_is_read_only_until_the_agent_replies`, `set_aside_answer_unlocks_the_form`, `set_aside_resend_refused_as_stale_keeps_the_picks`.
- [ ] 3.4 `web/src/views/PageView.vue`: Change Answer (copy into staged work, `changing` on, focus the first control), Submit off with "Nothing changed since you submitted" while unchanged, the save watcher and the load path clearing storage for unchanged work (D6), and the storage event turning `changing` on when it adopts another tab's work and its clear branch resetting nothing (D4). Test: `change_answer_unlocks_the_form`, `unchanged_answer_keeps_submit_off`, `reload_during_send_restores_the_lock`, `other_tab_answer_shows_over_your_locked_answer`; existing `reload_keeps_staged_choices_and_draft_edits` (extended with the standing-answer clear) and `two_tabs_store_one_answer` pass.
- [ ] 3.5 `web/src/pages/{QuestionCard,Options,Decisions,Plan,Draft}.vue`: a `submitted` prop and the Submitted tag (D7). Test: covered by `submitted_picks_stay_on_the_form` and `each_type_shows_its_submitted_answer`; `web/e2e/a11y.spec.ts` `a11y_no_serious_violations_light_and_dark` gains a locked page.
- [ ] 3.6 Group gate: `pnpm --dir web typecheck`, `pnpm --dir web test`, and `pnpm --dir web e2e` (all specs, including the carry-over, stale, race, two-tab and delete specs) pass.

## 4. Answer Summaries (Tier T1)

- [ ] 4.1 `web/src/answer/AnswerList.vue`: new props `type: PageType` and `data: PageData | undefined` (passed from `PageView.vue`); an answer row lists `answerLines` (D8) as plain text. Test: `web/e2e/answer.spec.ts` `answer_row_lists_what_was_sent`; existing `answer_status_goes_held_then_taken` passes.
- [ ] 4.2 Group gate: `pnpm --dir web test` and `pnpm --dir web e2e` pass.

## 5. Docs and Acceptance (Tier T1)

- [ ] 5.1 `DESIGN.md`: the read-only form state, Change Answer's unavailable state, the pre-fill line and the Submitted tag (D9). Test: `pnpm --dir web design:lint` passes with no errors or warnings.
- [ ] 5.2 `README.md` page notes (what stays after Submit, the new-version pre-fill) and `docs/roadmap.md` row for this change. Test: `openspec validate keep-submitted-answers --strict` passes.
- [ ] 5.3 Acceptance: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, `cargo build`, `pnpm --dir web e2e`, `openspec validate --all --strict` all pass.
- [ ] 5.4 Manual check (no automated test), after the owner's yes to reinstall: submit on a real page, reload, watch an agent reply unlock it, use Change Answer, publish a next round and see the pre-fill, and close a page; record what was seen under Hands-On Check in `design.md`.
