## 1. The Top Bar Stays in View (Review Tier T2)

- [x] 1.1 `web/src/top/raise.ts` with `web/src/top/raise.test.ts`: a closing popover, the block's own `toggle` and a dialog's don't raise it; an open modal dialog puts the raise off until none is left; focus in the block puts it off until focus leaves; a dialog taken away without a `close` doesn't lose it after a screen change. jsdom has no `showModal`, `showPopover` or `ToggleEvent`, so these are stubbed; the real layering is 1.4's.
- [x] 1.2 `web/src/top/inset.ts` with `web/src/top/inset.test.ts`: the height is published, and the scroll moves with it only on a scrolled page, and callbacks run after both and before the `scroll` event. `web/src/App.vue` holds the pinned block, with Reconnecting…'s status outside it (`web/e2e/layout.spec.ts`: the four text checks follow the status; `barWords` and the in-window check look for the visible words); `web/src/app.css` for the popover reset, the page's top padding, `scroll-padding-top`, the bottom sheet's height and print; `top-inset` in `RUNTIME_PROPERTIES` in `web/src/design/tokens.test.ts`.
- [x] 1.3 Start from `topInset()` where the window's top is taken as 0: `ThreadCard.vue`, `CommentBox.vue`, `CommentSurface.vue` (which also leaves the block out of its three `[popover]` tests), `layer.ts` and `sight.ts` in `web/src/comment/`; `web/src/preview/PageCard.vue`; `web/src/views/PageView.vue`. `CommentSurface.vue` and `web/src/preview/rowCard.ts` move what is open through `onTopInset`, in the order D2 gives. Their unit tests gain a case with a pinned top.
- [x] 1.4 `web/e2e/top.spec.ts`: every scenario of "The Top Bar Stays in View" and "Nothing Is Left Behind the Top Bar", by its name. The ones that name the update bar run again with it in 2.5. The layering, focus and place-keeping cases run in WebKit once too, by hand. The existing browser tests pass, and any that is changed is named here with why.
  - `sent_thread_near_the_bottom_opens_inside_the_window` (`comments.spec.ts`): the words of its last case end at 410 px down the window, not 370. With the bar pinned there is more room under words at 370 px than above them, and the case is of a card above its words.
  - `sent_thread_opens_inside_the_window_when_its_words_scrolled_away` (`comments.spec.ts`), and the one above: the card's top edge is checked against the top bar's lower edge, not the window's top, since the window starts there for a card now.
  - `layout_switch_shows_cards_and_is_remembered` (`grid.spec.ts`): its small scroll is 8 px, not 40, which put the switch behind the bar, so that Playwright scrolled the page to press it.
  - `top_bar_fits_narrow_windows`, `top_bar_keeps_its_labels_when_they_fit`, `narrow_top_bar_keeps_the_status` and `top_bar_gives_way_in_order` (`layout.spec.ts`): Reconnecting…'s status is outside the bar now (1.2).
  - The WebKit check is recorded in `design.md`, Acceptance Record.

## 2. Notice, Say So, Reload (Review Tier T2)

- [x] 2.1 `web/src/update/build.ts` with `web/src/update/build.test.ts`: `a_new_style_sheet_alone_counts`, `a_shell_without_assets_is_ignored`, and that the built `web/dist/index.html` yields its script and style sheet.
- [x] 2.2 `web/src/update/reload.ts` with `web/src/update/reload.test.ts`: `a_failed_shell_read_is_tried_again`, `reloads_once_for_the_same_web_app`, no reload without session storage, `no_reload_while_reconnecting`, a non-success reply, and each hold in both cases (D3 to D8).
- [x] 2.3 The holds (D5): `hasItems` in `web/src/answer/outbox.ts` with a test in `outbox.test.ts`; `web/src/list/ClearClosed.vue`; `web/src/answer/pillHidden.ts` with `a_page_with_an_ask_holds_the_reload` in `pillHidden.test.ts`; `web/src/views/PageView.vue`. `connected` exported from `web/src/live.ts`.
- [x] 2.4 `web/src/update/UpdateBar.vue`, in the pinned block under the top bar, with its status outside the block (D2), styled in `web/src/app.css`; `web/src/main.ts` wires the check and the screen change.
- [x] 2.5 `web/e2e/update.spec.ts`: every other scenario in the spec, by its name, with an axe check of the bar. The new web app is made by routing `/` in Playwright to a shell that names a renamed copy of the script, then `restart`; the background by overriding `visibilityState`.
- [x] 2.6 D9 in `web/src/live.ts`, with `deleted_page_is_not_read_for_other_pages` and `deleted_page_comes_back_when_published_again` in `web/src/live.test.ts`.

## 3. Docs (Review Tier T0)

- [x] 3.1 `docs/guide.md`, `docs/architecture/flows.md` (self-update), `docs/architecture/runtime.md` (Live Updates), `DESIGN.md` (Top Bar and Navigation, the update bar, and the rule to start from `topInset()`), `docs/roadmap.md`. `docs/decisions/README.md` follows at the archive.

## 4. Acceptance

- [x] 4.1 Run and record in `design.md`: `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build` then `cargo build`, `cargo test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate reload-after-update --strict`.
- [x] 4.2 With two real builds of this branch that differ in the web app, on a scratch home: swap one for the other under open tabs and see each case (reloaded in the background, reloaded on navigation, the bar with half-written text). Record it in `design.md`.
- [x] 4.3 An independent review of the branch ends with no material findings.
