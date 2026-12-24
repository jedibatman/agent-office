## 1. The Edited Tag (Review Tier T1)

- [x] 1.1 In `web/src/pages/Draft.vue` and `web/src/app.css`, draw the tag (D1 to D3). Test in `web/e2e/drafts.spec.ts`: `edited_tag_shows_while_the_text_is_yours`.
- [x] 1.2 Describe it in `DESIGN.md` and `docs/guide.md`, and add the change to `docs/roadmap.md`. Record there that the hands-on checks of `add-comments-everywhere` and `fix-lost-draft-edits` passed. Test: `sh scripts/docs/check-links.sh` and `pnpm --dir web design:lint`.
- [x] 1.3 Look at the card in light, dark and a narrow window, beside the Changed mark, the icons and the Earlier Edits tab.

## 2. Acceptance

- [x] 2.1 Run and record in `design.md`: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build` then `cargo build`, `cargo test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate add-edited-tag --strict`.
