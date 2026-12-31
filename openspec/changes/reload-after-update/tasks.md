## 1. Notice, Say So, Reload (Review Tier T2)

- [ ] 1.1 `web/src/update/build.ts` with `web/src/update/build.test.ts`: `a_new_style_sheet_alone_counts`, `a_shell_without_assets_is_ignored`, and that the built `web/dist/index.html` yields its script and style sheet.
- [ ] 1.2 `web/src/update/reload.ts` with `web/src/update/reload.test.ts`: `a_failed_shell_read_is_tried_again`, `reloads_once_for_the_same_web_app`, no reload without session storage, `no_reload_while_reconnecting`, a non-success reply, and each hold in both cases (D3 to D8).
- [ ] 1.3 The holds (D5): `hasItems` in `web/src/answer/outbox.ts` with a test in `outbox.test.ts`; `web/src/list/ClearClosed.vue`; `web/src/answer/pillHidden.ts` with `a_page_with_an_ask_holds_the_reload` in a new `pillHidden.test.ts`; `web/src/views/PageView.vue`. `connected` exported from `web/src/live.ts`.
- [ ] 1.4 `web/src/update/UpdateToast.vue`, drawn last by `web/src/toast/Toasts.vue`, which raises the stack (D2); `web/src/app.css` for its look, the foot room and the scroll padding; `web/src/comment/CommentSurface.vue` leaves the stack out of its `[popover]` tests; `web/src/main.ts` wires the check and the screen change.
- [ ] 1.5 `web/e2e/update.spec.ts`: every other scenario in the spec, by its name, with an axe check of the toast. The layering and focus cases run in WebKit once too, by hand. The new web app is made by routing `/` in Playwright to a shell that names a renamed copy of the script, then `restart`; the background by overriding `visibilityState`.

## 2. Docs (Review Tier T0)

- [ ] 2.1 `docs/guide.md`, `docs/architecture/flows.md` (self-update), `docs/architecture/runtime.md` (Live Updates), `DESIGN.md` (Toasts), `docs/roadmap.md`. `docs/decisions/README.md` follows at the archive.

## 3. Acceptance

- [ ] 3.1 Run and record in `design.md`: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build` then `cargo build`, `cargo test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate reload-after-update --strict`.
- [ ] 3.2 With two real builds of this branch that differ in the web app, on a scratch home: swap one for the other under open tabs and see each case (reloaded in the background, reloaded on navigation, the toast with half-written text). Record it in `design.md`.
- [ ] 3.3 An independent review of the branch ends with no material findings.
