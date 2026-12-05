# Tasks: Add Visual Identity

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Rust tests use a temporary home and port 0. Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for tokens, constants, copy and decisions. Groups run in order; each ends with its own tests passing.

"The e2e steps" means, from the repo root: `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`.

## 0. Baseline

Review tier: T0 (no behaviour).

- [x] 0.1 Fetch and confirm `feat/add-visual-identity` is on current `origin/main`; if `main` moved, merge it with one merge commit. Check no open PR or active OpenSpec change touches `web/src/app.css`, `web/src/list/`, `web/src/find/`, `browser_api.rs` or `macos/notifier/`
- [x] 0.2 Run the Acceptance Commands; record any failure that also fails on `origin/main` as pre-existing in `design.md`

## 1. Design Document and Tokens

Review tier: T1 (a document, a stylesheet of properties, tests).

- [x] 1.1 Add dev dependencies `@google/design.md` and `yaml` at exact versions to `web/package.json` (`pnpm --dir web add -D -E`), and the script `"design:lint": "design.md lint ../DESIGN.md"`. Write the failing tests in new `web/src/design/tokens.test.ts`: `design_md_front_matter_parses_with_both_modes` (front matter parses; `colors.light` and `colors.dark` hold the same keys, every D3 token), `theme_css_matches_design_md` (each D3 colour equals `--ao-<name>` in `web/src/theme.css` for its mode), and `design_tokens_meet_contrast` (every text and non-text pair listed in `design.md` D3, both modes). Run `pnpm --dir web test` and expect FAIL
- [x] 1.2 Write `DESIGN.md` at the repo root per `design.md` D2–D4 (front matter tokens and components, prose sections in format order, including the icon, page card, preview, dialog, skeleton and app-icon rules), and `web/src/theme.css` with every colour as `--ao-*` in both modes; import it first from `web/src/main.ts`. Leave `app.css` colours for group 3 by temporarily mapping the old variables (`--fg`, `--muted`, `--line`, `--accent`, `--bg`, `--tag-bg`) to theme properties in `theme.css`. Verify the three tests pass, `pnpm --dir web design:lint` reports no errors, and the e2e steps pass
- [x] 1.3 Commit "Add DESIGN.md and the Blueprint tokens"

## 2. Icons and Tooltips

Review tier: T1 (presentational components, unit-tested).

- [x] 2.1 Add `lucide` at an exact version to `web/package.json` dependencies. Write the failing tests: new `web/src/icons/Icon.test.ts`: `icon_renders_svg_elements_from_lucide_nodes` (an `<svg>` with `path` children, `stroke="currentColor"`, `aria-hidden="true"` without a label), `icon_with_label_is_named_image` (`role="img"`, `aria-label`), `every_mapped_icon_exists` (each name in `web/src/icons/map.ts` resolves to a Lucide node). New `web/src/icons/Tip.test.ts` (fake timers): `tip_shows_after_rest_and_on_focus`, `tip_hides_on_leave_blur_and_escape`, `tip_stays_while_pointer_is_on_it`. Run `pnpm --dir web test` and expect FAIL
- [x] 2.2 Implement `web/src/icons/Icon.vue`, `web/src/icons/map.ts` and `web/src/icons/Tip.vue` per D5; add `web/THIRD-PARTY-NOTICES.md` with Lucide's ISC notice. Record any substituted icon name in `design.md` D5. Verify `pnpm --dir web test`, `pnpm --dir web typecheck` and `web_src_has_no_html_sinks` pass
- [x] 2.3 Commit "Add Lucide icons and tooltips"

## 3. Theme the Shell

Review tier: T1 (styles and markup; behaviour unchanged).

- [x] 3.1 Write the failing e2e tests in new `web/e2e/theme.spec.ts`: `top_bar_uses_bar_colours_and_icons` (the header's computed background equals the `bar` token in light and in dark; All Pages, Waiting on You and Settings each have an icon and a visible word; the Waiting count uses `bar-waiting`), `buttons_inputs_and_focus_ring_follow_tokens` (a primary button's background is `primary`; a focused button shows a 2 px `primary` outline), `top_bar_focus_ring_uses_mark` (a focused nav link in the top bar shows a `mark` outline), `reduced_motion_turns_transitions_off` (extended to dialogs in 4.1 and to the page card in 8.1), `favicon_is_linked_from_assets` (the document has an icon link under `/assets/` that serves `image/svg+xml`). Add `css_uses_only_theme_properties` to `web/src/design/tokens.test.ts` (no hex, `rgb(`, `hsl(` or named colour in `web/src/app.css`, `web/src/report/report.css` or any `.vue` `<style>` outside `theme.css`; the report's `mark` and `::highlight(ao-comment)` use `highlight`). Run the e2e steps and expect FAIL in `theme.spec.ts` and `css_uses_only_theme_properties` only
- [x] 3.2 Rewrite `web/src/app.css` on `--ao-*` properties per D3–D4 (drop the temporary old-variable mapping from `theme.css`): top bar with the app mark and icon nav in `web/src/App.vue`; toolbar icons in `web/src/list/ListToolbar.vue`; section headings with icons in `web/src/list/HeldList.vue`; Message and Delete with icons in `web/src/pages/PageHeader.vue`; Clear Closed Pages with its icon; banners, cards, pills, toasts (`web/src/toast/Toasts.vue`, dismiss as an icon button named "Dismiss <title>") and the report stylesheet `web/src/report/report.css`. Link `web/src/assets/app-icon.svg` and `app-icon-small.svg` (already in the repo) from `web/index.html`. Verify the e2e steps pass, including every earlier spec and `css_uses_only_theme_properties`
- [x] 3.3 Commit "Theme the shell in Blueprint"
- [x] 3.4 (Added 12/5/2026 at the owner's request.) Mark pros with a `working` plus and cons with a `danger` minus in `web/src/app.css` (CSS `::before` with empty alternative text, no list bullets), test `pros_and_cons_have_coloured_markers` in `web/e2e/theme.spec.ts`, and describe it in `DESIGN.md`. Commit "Mark pros and cons with a plus and a minus"

## 4. Modal Confirm Steps

Review tier: T2 (delete and stop flows; focus handling; the hard rule).

- [x] 4.1 Write the failing e2e tests in new `web/e2e/dialog.spec.ts`: `delete_confirm_is_modal_with_backdrop` (page header Delete opens a `dialog:modal` with a `::backdrop`, focus on Cancel, the rest of the page inert), `confirm_traps_focus_and_returns_it` (Tab from the last control lands on the first; Escape closes; focus is back on the Delete that opened it), `row_delete_and_clear_closed_are_modal` (both open as modals; after a row delete succeeds, in the page list and in Waiting on You, focus goes to that view's `h1`; after a clear, focus is on its result line as today), `stop_confirm_is_modal` (run banner Stop, with a fake run), `no_event_opens_a_dialog` (while the list is open, another session publishes a waiting page, a page is deleted and one is pinned in a second tab; no dialog, card or finder opens and focus is unchanged), `backdrop_click_keeps_confirm_open`. Extend `reduced_motion_turns_transitions_off` in `web/e2e/theme.spec.ts` to an open confirm dialog. Change these expectations, by name (D12): the focus checks in `delete.spec.ts` (alertdialog has focus), `delete_from_row_uses_confirm_step_and_stays_on_list`, `clear_closed_removes_only_closed_unpinned_delivered_pages` and `run_banner_stop_ends_run` become "focus is on Cancel inside the alertdialog"; the `list.spec.ts` check that the held list (group "Pages") has focus after a row delete becomes "the list view's `h1` has focus"; the two focus checks in `a11y.spec.ts` `row_actions_and_finder_work_from_keyboard` (the Clear Closed and row Delete alertdialogs have focus) become "focus is on Cancel inside the alertdialog". Keep every other `delete.spec.ts`, `unattended.spec.ts`, `list.spec.ts` and `a11y.spec.ts` test passing with selector changes only. Run the e2e steps and expect FAIL in `dialog.spec.ts` only
- [x] 4.2 Implement `web/src/ui/ConfirmDialog.vue` per D12 and move `web/src/pages/DeleteConfirm.vue` (as the body), `web/src/list/RowDelete.vue`, `web/src/list/ClearClosed.vue` and the Stop confirm in `web/src/pages/RunBanner.vue` into it (the inline row confirm leaves `HeldList.vue`); make the `h1` of `web/src/views/PageList.vue` and `web/src/views/Waiting.vue` focusable with `tabindex="-1"`; update `web/src/views/PageView.vue` and `web/src/views/PageList.vue`. Add the Turn On waiting modal (D15, Q1) on `ConfirmDialog.vue` in `web/src/views/Settings.vue`, with its failing-first test `turn_on_shows_waiting_modal_while_mac_dialog_is_up` in `dialog.spec.ts` (the modal shows while the Turn On request is pending, closes when it returns, and its Close dismisses only the browser modal; no service change). Verify the e2e steps pass
- [x] 4.3 Commit "Make confirm steps modal dialogs"

## 5. List Table

Review tier: T2 (rewrites the list every flow uses; table semantics; held-list behaviour must survive).

- [x] 5.1 Write the failing tests. In `web/e2e/list.spec.ts`: `list_is_a_table_with_fixed_columns` (role table; heading cells Page, Repo, State, Agent, Age; for three rows with titles of 5, 40 and 120 characters and repos of different lengths, each column's left edge is equal across rows to the pixel), `rows_are_striped_and_waiting_rows_have_an_edge` (second row's background is `stripe`; hover gives `stripe-hover`; a waiting row has the `waiting` left edge), `pin_is_one_toggle_with_pressed_state` (one Pin button per row, `aria-pressed` false then true, no separate Pinned badge), `icon_cells_have_names_and_tooltips` (type cell named "Plan page", agent cell "Agent working"; hovering each shows its tooltip), `list_shows_skeleton_until_first_listing` (delay `GET /api/pages` with `page.route`; skeleton rows and the "Loading pages" status show, then real rows). Update `list_row_shows_state_owner_and_age` for the new cells. Change these expectations, by name (D6): `agent_indicator_follows_turn_live` reads the row's agent cell name instead of a visible word (the page header keeps its word); `pin_from_row_moves_page_first_in_every_tab` and the other `list.spec.ts` tests that look for the text "Pinned" (around lines 175–180, 222–223, 267, 396 and 594 today) check `aria-pressed="true"` on the Pin toggle named "Pin <title>"; the `agent.spec.ts` and `a11y.spec.ts` tests that use a button named "Unpin <title>" or the text "Pinned" press and check the Pin toggle instead. Keep every other `list.spec.ts`, `delete.spec.ts`, `dialog.spec.ts` and `finder.spec.ts` test passing with selector changes only. Run the e2e steps and expect FAIL in the new tests only
- [x] 5.2 Implement per D6 and D13: `web/src/list/PageRow.vue` (cells, pin toggle, icon cells with `Tip`), `web/src/list/HeldList.vue` (table, rowgroups, heading row, skeleton), new `web/src/list/ListSkeleton.vue`, finder rows in `web/src/find/Finder.vue` with type icon and pill; styles in `web/src/app.css`. Verify the e2e steps pass
- [x] 5.3 Commit "Lay the page list out as a striped table"

## 6. Batch Preview Route

Review tier: T2 (a new authenticated read route; must not leak answers, tokens or folders).

- [ ] 6.1 Write the failing tests. In `crates/ao-core/tests/pages.rs`: `previews_read_pages_in_order_with_missing`, `previews_carry_owner_counts_and_pin`. In `crates/agent-office/tests/browser_api.rs`: `api_page_previews_reads_many_in_one_reply` (three pages, one repeated, and one unknown id; order of first appearance kept; the repeat answered once; `missing` has the unknown; one `boot`/`seq`), `api_page_previews_render_report_like_get_page` (a Markdown report's `report_html` equals what `GET /api/pages/{id}` returns), `api_page_previews_has_no_answers_tokens_or_folders`, `api_page_previews_refuses_bad_bodies` (no ids, 51 ids, an invalid id, an extra field: each 422 `invalid_data`), `api_page_previews_needs_cookie_header_and_origin`, `api_page_previews_logs_count_only`, `api_page_previews_changes_nothing` (no event sent, `GET /api/pages` unchanged). Keep `unknown_api_route_is_404_after_auth` passing. Run `cargo test --workspace` and expect FAIL
- [ ] 6.2 Add `pages::previews(&[PageId]) -> Previews` (one transaction) in `crates/ao-core/src/pages.rs` with its model types in `crates/ao-core/src/model.rs`, and `POST /api/page-previews` in `crates/agent-office/src/service/browser_api.rs` per D11, reusing the report rendering of `get_page`. Verify `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass
- [ ] 6.3 Commit "Add the batch page preview read"

## 7. Page Store and Loading States

Review tier: T2 (shared data layer; catch-up correctness; request volume).

- [x] 7.1 Write the failing unit tests in new `web/src/data/pageStore.test.ts` (fake timers, fake request and events): `store_batches_ids_asked_within_one_window`, `store_flushes_at_fifty_ids_and_splits_more`, `store_dedupes_and_never_double_fetches_an_id`, `store_rereads_watched_entries_on_relevant_events_only`, `store_drops_stale_unwatched_entries`, `store_rereads_all_watched_on_stream_reopen`, `store_rereads_watched_and_drops_unwatched_on_resync`, `store_marks_missing_pages_gone`, `store_401_sets_unpaired`, `store_evicts_after_ttl_and_over_cap_never_watched_ones`, `store_retries_network_errors_with_backoff`, `use_page_preview_releases_on_unmount`, `use_page_store_without_provider_throws_clearly`. Add `PagePreview` and `PreviewsReply` to `web/src/types.ts`. Run `pnpm --dir web test` and expect FAIL
- [x] 7.2 Implement `web/src/data/pageStore.ts` and `web/src/data/usePagePreview.ts` per D10; export the event subscription the store needs from `web/src/live.ts` without changing its views; provide the store in `web/src/main.ts`. Add the page view, finder and settings skeletons per D13 (`web/src/ui/Skeleton.vue`, used in `web/src/views/PageView.vue`, `web/src/find/Finder.vue`, `web/src/views/Settings.vue`). Verify `pnpm --dir web test`, `pnpm --dir web typecheck` and the e2e steps pass
- [x] 7.3 Commit "Add the shared page store and loading states"

## 8. Page Cards and Previews

Review tier: T2 (popover focus rules; renders agent content in a new place; the hard rule).

- [ ] 8.1 Write the failing e2e tests in new `web/e2e/preview.spec.ts`: `card_opens_after_rest_on_row_and_closes_on_leave`, `card_opens_on_title_focus_and_escape_returns_focus`, `click_on_type_icon_pins_card_until_closed`, `card_shows_state_owner_agent_and_undelivered`, `card_preview_draws_the_page_inert_and_hidden` (the preview frame is `inert` and `aria-hidden`, holds the page's question text, and contains no focusable element in the tab order), `card_follows_live_change_without_moving_focus`, `card_says_deleted_when_page_goes`, `finder_shows_preview_of_highlight` (after 120 ms of rest; holding Down across 10 rows sends at most 2 preview requests, counted with `page.on('request')`), `no_duplicate_ids_with_preview_over_page` (finder open on a page view with a preview of the same page type: `document.querySelectorAll('[id]')` has no duplicates), `report_preview_is_sanitised`, `report_preview_keeps_open_report_highlights` (a report with a comment is open; opening the finder pane on another report leaves `CSS.highlights.get('ao-comment')` with the same ranges), `previews_read_only_through_the_batch_route` (from the list, opening a card and the finder pane sends `POST /api/page-previews` and no `GET /api/pages/{id}`). Extend `reduced_motion_turns_transitions_off` to an open page card. Batching itself is proven by the unit tests of group 7. Run the e2e steps and expect FAIL in `preview.spec.ts` only
- [ ] 8.2 Implement `web/src/preview/PageCard.vue`, `web/src/preview/PagePreview.vue`, `web/src/preview/PreviewSkeleton.vue`, `web/src/preview/scope.ts` (`useScopedId`) and `web/src/report/ReportBody.vue` (with `web/src/report/ReportView.vue` refactored onto it) per D7–D9; switch the ids in `web/src/pages/*.vue` and `web/src/answer/*.vue` to `useScopedId`; wire the card into `web/src/list/PageRow.vue` and the pane into `web/src/find/Finder.vue`. Verify the e2e steps pass, including `live_changes_never_move_focus_or_route`, every finder test, `comment_on_selected_report_text` and `report_with_script_onerror_and_javascript_link_runs_nothing`
- [ ] 8.3 Commit "Show page cards with live previews in the list and the finder"

## 9. App Icon

Review tier: T1 (assets and a build script; no service code).

- [ ] 9.1 Write the failing tests: in `web/src/build.test.ts` `build_links_svg_icons_from_assets` (the built `index.html` links an `/assets/*.svg` icon with `sizes="any"` and one with `sizes="16x16"`); new `crates/agent-office/tests/notifier_bundle.rs` `notifier_plist_names_app_icon_and_icns_exists` (reads `macos/notifier/Info.plist` as text and finds the `CFBundleIconFile` key with the string `AppIcon`; `macos/notifier/AppIcon.icns` exists and starts with the `icns` magic). `build_links_svg_icons_from_assets` reads `web/dist/`, so run `pnpm --dir web build` first. Run `pnpm --dir web test` and `cargo test --workspace` and expect FAIL
- [ ] 9.2 Using the masters `web/src/assets/app-icon.svg` and `app-icon-small.svg`, write `macos/notifier/make-icon.sh` (and `web/scripts/render-icon.mjs`, Playwright Chromium, PNG at the D14 sizes) and run it to produce `macos/notifier/AppIcon.icns`; copy it into `Contents/Resources/` in `macos/notifier/build.sh`; add `CFBundleIconFile` to `macos/notifier/Info.plist`; update `DESIGN.md`'s app-icon section with the final mark. Run `macos/notifier/build.sh` and check the built bundle has `Contents/Resources/AppIcon.icns`. Verify the tests pass
- [ ] 9.3 Commit "Add the desk app icon to the browser and the notifier"

## 10. Accessibility, Docs and Roadmap

Review tier: T1 (tests and documents).

- [ ] 10.1 Extend `web/e2e/a11y.spec.ts` `a11y_no_serious_violations_light_and_dark` to cover the list table, a list skeleton, each modal confirm, an open page card with its preview, the finder with its pane, and a tooltip, in light and in dark; extend `row_actions_and_finder_work_from_keyboard` to Tab through a row (title, pin, delete), open the card from the title and close it with Escape. Run and fix until both pass
- [ ] 10.2 Update `README.md` (DESIGN.md, `design:lint`, `make-icon.sh`) and `docs/roadmap.md` (a row for this change and a "Not yet proposed" row for `add-card-layout`); in `docs/reference/it-ux.md`'s gap table mark live previews and modal confirms as had. Commit "Check the new look for accessibility and document it"

## Acceptance

From the repo root, all must pass:

- `cargo test --workspace`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`
- `pnpm --dir web design:lint` (no errors)
- `macos/notifier/build.sh` (bundle has the icon)
- `openspec validate add-visual-identity --strict`

After merge (owner's yes needed, it changes the machine): rebuild, `agent-office service install`, then check the favicon, the theme in light and dark, a card preview, a modal confirm, and the notifier icon on a real notification.
