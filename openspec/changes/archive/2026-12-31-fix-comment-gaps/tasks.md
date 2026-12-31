## 1. Both Gaps (Review Tier T1)

- [x] 1.1 `web/src/comment/CommentSurface.vue`: Show scrolls sideways to the words. Test: `show_scrolls_sideways_to_the_words` in `web/e2e/comments.spec.ts`.
- [x] 1.2 `web/src/comment/CommentSurface.vue`: Cancel and Escape bring the selection and the control back after a click. Tests: `cancel_after_a_click_brings_the_selection_back`, `cancel_gives_a_text_box_its_focus_back_to_type_in` and `compose_box_cancel_and_escape_send_nothing` in `web/e2e/comments.spec.ts`.
- [x] 1.3 `DESIGN.md` and `docs/guide.md` say both.

## 2. Acceptance

- [x] 2.1 `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `cargo test`, `sh scripts/docs/check-links.sh` and `openspec validate fix-comment-gaps --strict` pass, but for three browser tests that fail on `main` too with this Mac's older Chromium. WebKit: Show, and Cancel and Escape after a click, checked; the tests that focus a button first stop there, since that clears WebKit's selection.
- [x] 2.2 An independent review of the branch ends with no material findings.
