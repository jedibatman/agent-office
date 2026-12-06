# Tasks: Match Sent Answers by Client Id

## 1. Service: Client Ids in the Page Read (Tier T2)

- [ ] 1.1 `crates/ao-core/src/model.rs`, `crates/ao-core/src/answers.rs`: `AnswerView` gains `client_id: String`; `answers_for_page` selects `client_id` and fills it (D1). Test: `crates/ao-core/tests/answers.rs` `answers_for_page_lists_every_status` also asserts each view's client id equals the one it was submitted with.
- [ ] 1.2 `crates/agent-office/tests/browser_api.rs`: `api_page_includes_answers_without_tokens` asserts the listed client ids are `c1`, `c2`, `c3` in order and that no `token` or `claim_token` appears; its text check counts each client id twice (once as data, once as `client_id`). Existing `answer_then_take_prints_and_acks` (`crates/agent-office/tests/cli.rs`), `post_tool_use_delivers_held_as_context` (`crates/agent-office/tests/hooks.rs`) and `api_page_previews_has_no_answers_tokens_or_folders` pass unchanged.
- [ ] 1.3 Group gate: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` pass.

## 2. Browser: One Used-Up Rule (Tier T2)

- [ ] 2.1 `web/src/types.ts`: `AnswerView.client_id: string`. `web/src/views/PageView.vue`: `Answered` picks `client_id`; the stand-in answer built in `handleReply` carries the item's client id (D3). Test: `pnpm --dir web typecheck` passes; covered by the e2e tests in 2.3.
- [ ] 2.2 `web/src/views/PageView.vue`: `usedUp(p, work)` is true when `work.sending` is set and `answersOf(p)` has an answer with that `client_id`, whatever its status (D2); the page watcher's payload "saved" check is removed and its branch runs on `usedUp` alone; the restore path keeps `unchangedOn(...) || usedUp(...)`; the outbox exception is gone; doc comments say client id, not payload. Test: existing `reload_during_send_restores_the_lock`, `two_tabs_store_one_answer`, `set_aside_answer_unlocks_the_form`, `set_aside_answer_from_a_closed_tab_goes_again_as_new`, `other_tab_answer_shows_over_your_locked_answer`, `submitted_picks_stay_on_the_form` pass unchanged.
- [ ] 2.3 `web/e2e/answer.spec.ts`: `set_aside_resend_survives_a_reload` (the resend's request held with `page.route` and never let through, then a reload; the stored `sending` is unchanged, the picks are unlocked with Submit on, and the next submit's request body carries that client id; `take` returns one answer) and `set_aside_resend_survives_another_tab` (a second tab; the first tab's resend held; a `state` patch makes the second tab read the page again; the first tab closes; the second tab still shows "Submitted in another tab" and the stored record, and its Submit sends the resend's client id; `take` returns one answer). Each fails on `main`'s payload rule (the stored copy is cleared and a new client id is minted) and passes after 2.2.
- [ ] 2.4 Group gate: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e` pass.

## 3. Docs and Acceptance (Tier T0)

- [ ] 3.1 `docs/roadmap.md`: a row for this change. Test: `openspec validate match-answers-by-client-id --strict` passes.
- [ ] 3.2 Acceptance: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, `cargo build`, `pnpm --dir web e2e`, `openspec validate --all --strict` all pass.
- [ ] 3.3 Manual check (no automated test), after the owner's yes to reinstall, on a test options page in the in-app browser (deleted afterwards): the page read lists each answer's `client_id`; with the answer request held by a page-script `fetch` wrapper, Submit then reload restores the lock once the answer is saved, and storage is cleared; `take` lines carry no `client_id`. A set-aside answer needs an unattended run and a Stop, so the set-aside resend itself is covered by the e2e tests only. Record what was seen under Hands-On Check in `design.md`.
