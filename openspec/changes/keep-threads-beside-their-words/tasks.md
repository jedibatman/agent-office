## 1. Open Surfaces Move With the Page (Review Tier T1)

- [x] 1.1 In `web/e2e/item-comments.spec.ts`, the six tests the spec names. Each fails on `main` before the fix.
- [x] 1.2 In `web/src/comment/layer.ts`, `carriedTo` (D1, D2), with unit tests in `layer.test.ts`.
- [x] 1.3 In `ThreadCard.vue`, `CommentBox.vue` and `CommentSurface.vue`, carry the open card and box when the page changes (D1 to D5).
- [x] 1.4 Say it in `DESIGN.md`, `docs/guide.md` and `docs/roadmap.md`.
- [x] 1.5 Compare the build before and after in WebKit and Chromium.

## 2. Acceptance

- [ ] 2.1 Run and record in `design.md`: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build` then `cargo build`, `cargo test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate keep-threads-beside-their-words --strict`.
- [ ] 2.2 An independent review of the branch ends with no material findings.
