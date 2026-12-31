## 1. Notice, Say So, Reload (Review Tier T2)

- [ ] 1.1 `web/src/update/build.ts` with `web/src/update/build.test.ts`: `a_new_style_sheet_alone_counts`, `a_shell_without_assets_is_ignored`, and that the built `web/dist/index.html` yields its script and style sheet.
- [ ] 1.2 `web/src/update/reload.ts` with `web/src/update/reload.test.ts`: `a_failed_shell_read_is_tried_again`, `reloads_once_for_the_same_web_app`, no reload without session storage, `no_reload_while_reconnecting`, a non-success reply, and each hold in both cases (D3 to D8).
- [ ] 1.3 The holds (D5): `hasItems` in `web/src/answer/outbox.ts` with a test in `outbox.test.ts`; `web/src/list/ClearClosed.vue`; `web/src/answer/pillHidden.ts` with `a_page_with_an_ask_holds_the_reload` in `pillHidden.test.ts`; `web/src/views/PageView.vue`. `connected` exported from `web/src/live.ts`.
- [ ] 1.4 `web/src/toast/raise.ts` with `web/src/toast/raise.test.ts`: a closing popover, the stack's own `toggle` and a dialog's don't raise it; an open modal dialog, already open or opened later, puts the raise off until none is left; focus in the stack puts it off until focus leaves; a dialog taken away without a `close` doesn't lose it after a screen change. jsdom has no `showModal`, `showPopover` or `ToggleEvent`, so these are stubbed; the real layering is 1.7's.
- [ ] 1.5 `web/src/update/UpdateToast.vue`, drawn last by `web/src/toast/Toasts.vue`, which also draws its hidden status beside the stack and moves its live region to the list of page toasts (D2). `web/src/comment/CommentSurface.vue` leaves the stack out of its three `[popover]` tests. `web/src/main.ts` wires the check and the screen change.
- [ ] 1.6 Room for it (D2): `web/src/keyClearance.ts`, taken from `web/src/answer/ReplyPill.vue`; `web/src/app.css` for its look, the popover reset, the foot room, the scroll padding, the cap in a small window and the print rule; `web/src/preview/PageCard.vue`; `update-inset` in `RUNTIME_PROPERTIES` in `web/src/design/tokens.test.ts`.
- [ ] 1.7 `web/e2e/update.spec.ts`: every other scenario in the spec, by its name, with an axe check of the toast. The layering and focus cases run in WebKit once too, by hand, and VoiceOver reads the toast once. The new web app is made by routing `/` in Playwright to a shell that names a renamed copy of the script, then `restart`; the background by overriding `visibilityState`.

## 2. Docs (Review Tier T0)

- [ ] 2.1 `docs/guide.md`, `docs/architecture/flows.md` (self-update), `docs/architecture/runtime.md` (Live Updates), `DESIGN.md` (Toasts, and the Reply pill's line that a toast means another page needs you), `docs/roadmap.md`. `docs/decisions/README.md` follows at the archive.

## 3. Acceptance

- [ ] 3.1 Run and record in `design.md`: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build` then `cargo build`, `cargo test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate reload-after-update --strict`.
- [ ] 3.2 With two real builds of this branch that differ in the web app, on a scratch home: swap one for the other under open tabs and see each case (reloaded in the background, reloaded on navigation, the toast with half-written text). Record it in `design.md`.
- [ ] 3.3 An independent review of the branch ends with no material findings.
