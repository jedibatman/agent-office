# Tasks: Add Card Layout

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for constants, copy and decisions. Groups run in order; each ends with its own tests passing.

"The e2e steps" means, from the repo root: `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`.

Branch review tier: T2 (shared held-list logic, a new motion path against the hard rule, store watch lifetimes). Four reviewers.

## 0. Baseline

Review tier: T0 (no behaviour).

- [x] 0.1 Fetch and confirm `feat/add-card-layout` is on current `origin/main`; if `main` moved, merge it with one merge commit. Check no open PR or active OpenSpec change touches `web/src/list/`, `web/src/preview/PagePreview.vue`, `web/src/data/`, `web/src/app.css` or `DESIGN.md` (`switch-over` touches only `docs/roadmap.md` and `README.md` of this change's files: merge, don't overwrite)
- [x] 0.2 Run the Acceptance Commands; record any failure that also fails on `origin/main` as pre-existing in `design.md` under a Baseline heading

## 1. Design Document and Tokens

Review tier: T1 (a document, tokens, two icons).

- [x] 1.1 Write the failing tests: in `web/src/icons/Icon.test.ts`, `layout_icons_are_mapped` (`ICONS.layoutList` and `ICONS.layoutCards` resolve to Lucide `List` and `LayoutGrid`); in `web/src/design/tokens.test.ts`, `theme_css_has_move_motion` (`theme.css` defines `--ao-motion-move: 200ms cubic-bezier(0.2, 0, 0, 1)`) and `design_md_has_page_tile_tokens` (front matter components `page-tile` and `page-tile-dark` with `width: 19rem`). Run `pnpm --dir web test` and expect FAIL
- [x] 1.2 Edit `DESIGN.md` per `design.md` D8 (Overview exception, Layout, Motion, Components: Layout Switch and Card Grid and Tiles, Icons, Voice, Do's and Don'ts; front matter `page-tile` and `page-tile-dark`); add `--ao-motion-move` to `web/src/theme.css`; add `layoutList` and `layoutCards` to `web/src/icons/map.ts`. Verify `pnpm --dir web test`, `pnpm --dir web design:lint` (no errors or warnings) and `pnpm --dir web typecheck` pass
- [x] 1.3 Commit "Describe the card layout in DESIGN.md"

## 2. Many Previews and the Window

Review tier: T2 (new exported composables and a prop; owns store watch lifetimes).

- [x] 2.1 Write the failing unit tests: in `web/src/data/pageStore.test.ts`, `use_page_previews_watches_and_releases_as_ids_change` (ids `[a,b]` then `[b,c]`: one watch each of a, b, c; a released when dropped; all released on scope dispose; one batch request for the first two), `use_page_previews_never_watches_an_id_twice` (a repeated id in the list is watched once); new `web/src/list/nearScreen.test.ts` with a fake `IntersectionObserver`: `near_screen_follows_intersection` (false until the observer reports intersecting, true then, false after), `near_screen_shares_one_observer_with_margin` (two elements, one observer, `rootMargin` `100% 0px`, unobserved on dispose); new `web/src/preview/PagePreview.test.ts`: `tile_preview_draws_at_forty_percent` (`size="tile"` sets the canvas to 48 rem and `scale(0.4)` through the CSSOM and adds the tile frame class; the default stays a 24 rem frame (48 rem canvas) at 0.5). Run `pnpm --dir web test` and expect FAIL
- [x] 2.2 Implement `usePagePreviews(ids: Ref<readonly string[]>): ComputedRef<ReadonlyMap<string, PreviewEntry>>` in `web/src/data/usePagePreview.ts`, `useNearScreen` in new `web/src/list/nearScreen.ts`, and the `size` prop in `web/src/preview/PagePreview.vue` with `.preview-frame-tile` in `web/src/app.css`, per D7. Verify `pnpm --dir web test` and `pnpm --dir web typecheck` pass
- [x] 2.3 Commit "Watch many previews and tell which tiles are near the screen"

## 3. Layout Switch

Review tier: T2 (a new exported module and a stored preference both views read).

- [x] 3.1 Write the failing tests: new `web/src/list/layout.test.ts`: `layout_reads_unknown_value_as_list` (missing, `''`, `grid` and a storage that throws all read as `list`), `layout_saves_choice` (setting `cards` writes `ao-layout`; a throwing storage keeps the in-memory value). New `web/e2e/grid.spec.ts`: `layout_switch_shows_cards_and_is_remembered`, `layout_defaults_to_list_on_first_visit` (per the spec scenarios, in both views: the Layout group and its two named buttons with `aria-pressed` and tooltips; focus stays on the pressed button; `window.scrollY` unchanged by switching; the held list's `data-layout` attribute says `cards` or `list`. That the grid is drawn is checked from group 4 on). Run the e2e steps and expect FAIL in these only
- [x] 3.2 Implement `web/src/list/layout.ts` and `web/src/list/LayoutSwitch.vue` per D2; put the switch in `web/src/list/ListToolbar.vue` and in a toolbar row at the top of `web/src/views/Waiting.vue`; pass the layout to `web/src/list/HeldList.vue`, which sets `data-layout` and still draws the table (group 4 draws the grid). Verify the e2e steps pass, every existing `list.spec.ts` test included
- [x] 3.3 Commit "Add the List and Cards switch"

## 4. Card Grid

Review tier: T2 (a second rendering of the held list; the shared focus-restore and delete paths).

- [x] 4.1 Write the failing tests in `web/e2e/grid.spec.ts`: `card_shows_row_fields_and_undelivered_line`, `card_grid_is_three_across_with_aligned_fields`, `card_pin_and_delete_work_like_rows`, `card_click_on_preview_opens_page`, `no_page_card_opens_in_the_grid`, `card_grid_shows_skeleton_until_first_listing` (delay `GET /api/pages` with `page.route`), `grid_reads_every_listed_preview_in_batches`, `grid_draws_previews_only_near_the_screen`, `offscreen_preview_data_stays_live` (with `?sort=newest`, so the change doesn't bring the card on screen), `switching_to_list_releases_every_preview_watch`, `card_gone_page_greys_and_keeps_focus` (per the spec scenarios; requests counted with `page.on('request')`; keyboard focus by Tab, not by click). Extend `layout_switch_shows_cards_and_is_remembered` to assert the grid is drawn (a `list` of cards) in each case. Run the e2e steps and expect FAIL in these only
- [x] 4.2 Implement per D3, D4 (the `layout` prop only; `holdOnPointer` stays true here, so the grid holds like the table until group 5), D6 and D7: new `web/src/list/PageTile.vue` and `web/src/list/TileSkeleton.vue`; `web/src/list/HeldList.vue` draws sections as tile lists in `cards`, calls `usePagePreviews` with `layout === 'cards' ? shownIds : []` and passes each tile its entry, and each tile uses `useNearScreen`; `web/src/views/PageList.vue` and `web/src/views/Waiting.vue` pass the layout and show `TileSkeleton` before the first listing in `cards`; styles in `web/src/app.css`. Verify the e2e steps pass, including every `list.spec.ts`, `preview.spec.ts`, `dialog.spec.ts` and `delete.spec.ts` test unchanged
- [x] 4.3 Commit "Draw the page list as a card grid"

## 5. Hold and Motion

Review tier: T2 (changes when the grid holds; animation against the hard rule).

- [x] 5.1 Write the failing tests in `web/e2e/grid.spec.ts`: `grid_applies_changes_under_a_still_pointer`, `grid_click_focus_does_not_hold`, `click_focus_survives_a_card_moving_or_leaving`, `grid_holds_while_focus_inside` (keyboard focus by Tab), `leaving_card_never_takes_focus`, `grid_moves_slide_and_stop_under_reduced_motion` (read the moving tile's `getAnimations()` and computed `transition-duration` during the move), `waiting_section_comes_and_goes_without_a_jump`, `click_on_a_card_that_just_moved_does_nothing` (`page.clock.install()`, then step with `page.clock.runFor()` so the store's 16 ms flush and Vue's transition timers run), `tooltip_never_opens_from_a_card_sliding_under_the_pointer`, and `grid_changes_never_open_or_focus`. Both "no scroll call" checks stub `window.scrollTo`, `window.scrollBy`, `Element.prototype.scrollIntoView` and `Element.prototype.scrollTo` with counters in an init script and expect zero calls. Extend `reduced_motion_turns_transitions_off` in `web/e2e/theme.spec.ts` to the card grid. In `web/src/icons/Tip.test.ts`, add `tip_ignores_enter_without_a_move`, and change every existing rest from a bare `pointerenter` to `pointerenter` then a `pointermove` at new coordinates (an event change only). Keep `list_holds_order_while_pointer_inside` and every other table hold test passing unchanged. Run the e2e steps and expect FAIL in these only
- [x] 5.2 Implement per D4 and D5 in `web/src/list/HeldList.vue`: `holdOnPointer` (false for `cards`) with `keyboardFocusIn` (`:focus-visible` checked on `focusin`) and `dialogOpenIn`; the focus repair for an unheld apply (record row and role first, `focusQuietly` back if focus was lost); a `TransitionGroup` per section, kept mounted, and, only when `layout === 'cards'`, one around the sections whose move class slides them (a leaving section out of flow at its last box; the List layout renders its sections as today), with move, enter and leave classes in `web/src/app.css`; `onBeforeLeave` places the leaving tile at its last box through the CSSOM, sets `inert` and removes `data-row`; the click guard's `movedUntil` per tile from index changes around each release, passed to `web/src/list/PageTile.vue`, whose capture-phase `click` listener stops pointer clicks (`event.detail > 0`) while it lasts. In `web/src/icons/Tip.vue`, start the rest only on a `pointermove` at a new screen position. Verify the e2e steps pass
- [x] 5.3 Commit "Let the card grid follow changes with a short slide"

## 6. Accessibility, Docs and Roadmap

Review tier: T1 (checks and docs).

- [x] 6.1 Extend `a11y_no_serious_violations_light_and_dark` in `web/e2e/a11y.spec.ts` to the card grid with cards and its skeleton, in light and dark, and add `card_grid_works_from_keyboard`. Fix any serious or critical finding in the grid's code. Verify the e2e steps pass
- [x] 6.2 Update `README.md` (the page list section: the two layouts and the switch) and `docs/roadmap.md` (the Card layout row links this change, Status "Done; archived, specs in `openspec/specs/`" at archive time; the TL;DR mentions it). Verify `openspec validate add-card-layout --strict` passes
- [x] 6.3 Commit "Check the card grid with axe and document it"

## Acceptance

From the repo root, all must pass:

- `cargo test --workspace`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`
- `pnpm --dir web design:lint` (no errors)
- `openspec validate add-card-layout --strict`

After merge (owner's yes needed, it changes the machine): rebuild, `agent-office service install`, then in the owner's browser switch to Cards, check three across, previews near the screen, a live change sliding a card, the focus hold with Show Now, reduced motion, and that the choice survives a reload.
