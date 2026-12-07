# Tasks: Clear Staged Work Only for the Matching Reply

## 1. Browser: Clear Only the Matching Send (Tier T1)

- [x] 1.1 `web/src/answer/staged.test.ts`: `reply_leaves_a_newer_send_from_another_tab_in_storage` and `reply_leaves_newer_unsent_work_in_storage` fail on `main` (storage cleared on the older reply).
- [x] 1.2 `web/src/answer/staged.ts`: `clearSent(pageId, clientId)` (D1). `web/src/views/PageView.vue`: `handleReply` calls `clearSent` on success and resets the form with `startOver(p, d, false)` (D2). Test: both 1.1 tests pass; existing `clears_on_success_closed_or_gone`, `second_tab_reuses_client_id`, `reply_for_a_replaced_page_leaves_the_new_page_alone` pass unchanged.
- [x] 1.3 `web/e2e/answer.spec.ts`: `other_tabs_newer_send_survives_this_tabs_reply` (this tab's send held with `page.route`; the other tab changes the work and submits while its answers are aborted; this tab's reply arrives; the other tab's record keeps its `sending`, survives a reload, and its Submit sends that client id; two answers are taken). Fails on `main` at the stored-record check.
- [x] 1.4 Group gate: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e` pass.

## 2. Docs and Acceptance (Tier T0)

- [x] 2.1 `docs/roadmap.md`: a row for this change. Test: `openspec validate clear-staged-on-matching-reply --strict` passes.
- [x] 2.2 Acceptance: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, `cargo build`, `pnpm --dir web e2e`, `openspec validate --all --strict` all pass, with the UI rebuilt before `cargo build`. Run 12/7/2026 at fe6b29d: vitest 270 passed, e2e 194 passed, openspec 19 passed.
