# Design: Add Visual Identity

## Context

See `proposal.md` for why. Sources: the owner's feedback after the UX polish walkthrough (12/5/2026), his answers on the theme pages (below, D1), the main specs in `openspec/specs/`, the UI under `web/src/`, and the DESIGN.md format published by Google Labs (`github.com/google-labs-code/design.md`, `docs/spec.md`, format version `alpha`). The clean-room rule holds: nothing here comes from It; `docs/reference/it-ux.md` says only that It's shell is dark grey with one green accent, which this theme avoids.

**Shape of the change.** Mostly browser work: tokens and a stylesheet, an icon component, a table-like row, a shared modal, a page store with a batched read, and a card that previews a page by drawing it with the page components the UI already has. Agent-office draws every page itself from its data (no frames), so a preview costs one read and a small render, not a sandboxed load. The service gains one read-only route. The notifier gains an icon file.

## Goals / Non-Goals

**Goals:**
- A documented identity an agent can follow: `DESIGN.md` is the source, the CSS mirrors it, tests keep them equal.
- More definition: AA contrast for all text in both modes, 3:1 for icons and control borders, stripes, firm lines.
- Rows that scan as a table: every field in a fixed column; icons where words add nothing.
- See what is on a page without opening it, from the list and the finder.
- Keep the hard rule: nothing an agent does opens a dialog, moves focus, scrolls or navigates.

**Non-Goals:**
- A thumbnail card layout for the list (follow-up `add-card-layout`).
- A bundled typeface (owner chose the system font).
- Changing the native macOS dialog that turns on unattended reopen (its security rule stays; see Q1).
- Phone layouts (laptop only).

## Decisions

### D1. Owner Choices (12/5/2026)

Recorded from the theme decisions page. The first page's answers were read from a local preview copy whose Submit was a stand-in; the owner confirmed in chat that those were his answers.

| Question | Answer |
|---|---|
| Palette | Blueprint |
| Row columns | Icons for type, agent, pin and delete, with hover and click effects that give further detail |
| Column headings | Show |
| Typeface | System font, tuned |
| Previews | Finder pane and hover card in this change, on a central data layer (an entity store injected into components) that collapses requests by debouncing and aggregating them, with a loading version of every view. A thumbnail card layout toggle is a follow-up |
| Icon set | Lucide |
| Icon reach | Throughout |
| App icon | Desk and Screen with a smaller monitor and a desk lamp ("With a Desk Lamp", round 3, drawn by a design subagent; small mark below 24 px). Masters in `web/src/assets/app-icon.svg` and `app-icon-small.svg` |
| Confirms | Modal dialogs with a backdrop (owner feedback, relayed 12/5/2026), opened only by the owner's own action |
| DESIGN.md format | Google Labs DESIGN.md (alpha), as proposed on the page |
| Pros and cons | A green plus before each pro and a red minus before each con (owner, in chat, 12/5/2026, during implementation) |

### D2. DESIGN.md

- Lives at the repo root as `DESIGN.md`, beside `CLAUDE.md`, where design agents look for it.
- Front matter: `version: alpha`, `name: Agent Office`, `description`, `colors` (mode-free roles at the top, `light` and `dark` groups), `typography`, `rounded`, `spacing`, `motion`, `components`. Components reference tokens with `{colors.light.surface}` and so on; each colour-bearing component has a `-dark` twin so the linter checks both modes.
- Prose sections in the format's order: Overview, Colors, Typography, Layout, Elevation & Depth, Shapes, Motion & Micro-interaction, Voice & Content Strategy, Components, Do's and Don'ts. Components covers: top bar, navigation, buttons, inputs, list table and rows, pills, tooltips, page card and preview, finder, dialogs, toasts, banners, skeletons, icons, app icon.
- `pnpm --dir web design:lint` runs `design.md lint ../DESIGN.md` from the pinned dev dependency `@google/design.md`; it must report no errors. Warnings for `orphaned-tokens` are allowed only for tokens the prose says are CSS-only.
- **As built (group 1, `@google/design.md` 0.4.0):** the package's schema has no `motion` group (an unknown top-level key draws a `token-like-ignored` warning and is dropped by its exporters), so motion and the two shadows are in the prose (Motion & Micro-interaction, Elevation & Depth) and in `theme.css` (`--ao-motion-*`, `--ao-elevation-*`), not in the front matter. The mode-free role at the top of `colors` is `primary: "{colors.light.primary}"`, which satisfies the `missing-primary` rule. Extra tokens: typography `row-title` (D4's row titles) and spacing `content-max` (64 rem). The package's section list has eight sections; Motion & Micro-interaction and Voice & Content Strategy are kept as extra sections between Shapes and Components, which the format allows. Every colour is referenced by a component, so the lint has no warnings at all.
- `web/src/theme.css` holds every colour token as a CSS custom property, `--ao-<group>-<name>` (for example `--ao-surface`), with the light values on `:root` and the dark values under `@media (prefers-color-scheme: dark)`. `app.css` uses only these properties, never raw colours (enforced by a test).

### D3. Blueprint Tokens

Checked by `design_tokens_meet_contrast`, in both modes:
- Text (≥ 4.5:1): `ink`, `muted`, `primary`, `danger` on `bg`, `surface`, `stripe` and `stripe-hover`; `on-primary` on `primary`; `on-waiting` on `waiting`; `on-danger` on `danger`; `on-working` on `working`; `ink`, `muted`, `primary` and `danger` on `highlight`; `on-bar` and `bar-waiting` on `bar`.
- Non-text (≥ 3:1): `control`, `working`, `waiting` on `bg`, `surface`, `stripe` and `stripe-hover`; `mark` on `bar` (the focus ring inside the top bar, where `primary` would be too faint).
- Light-mode floors measured 12/5/2026: `control` on `stripe-hover` 3.02, `working` on `stripe` 4.10, `danger` on `stripe-hover` 4.99. Any token change re-runs the test.

| Token | Light | Dark | Use |
|---|---|---|---|
| bg | `#EDF1F7` | `#0B111E` | Page background |
| surface | `#FFFFFF` | `#111A2B` | Lists, cards, dialogs, inputs |
| stripe | `#E3E9F2` | `#1A263C` | Every second row |
| stripe-hover | `#D9E1EE` | `#22304A` | A row under the pointer |
| line | `#C9D2E0` | `#26324A` | Row dividers, card edges (decorative) |
| control | `#72809B` | `#6B7A99` | Input, select and icon-button borders |
| ink | `#0D1626` | `#E7EDF8` | Body text, icons |
| muted | `#435069` | `#A6B3CB` | Secondary text, column headings |
| primary | `#3436C9` | `#A5ADFF` | Links, primary buttons, focus ring, pinned pin |
| on-primary | `#FFFFFF` | `#0B111E` | Text on primary |
| waiting | `#A84B00` | `#FBBE4E` | Waiting pill, edge bar, Held and Closed status badges |
| on-waiting | `#FFFFFF` | `#0D1626` | Text on waiting |
| working | `#17803D` | `#6EE29A` | Agent working dot, success status badges |
| on-working | `#FFFFFF` | `#0B111E` | Text on working (status badges such as Passed) |
| danger | `#B42318` | `#FF8B80` | Delete confirm button, errors, failure status badges |
| on-danger | `#FFFFFF` | `#0B111E` | Text on danger (white on dark `danger` is only 2.27:1) |
| highlight | `#FFE08A` | `#4A3800` | Report `mark` and comment highlights (solid, replacing today's translucent yellow) |
| bar | `#16204A` | `#070B14` | Top bar (dark in both modes) |
| on-bar | `#EDF1F7` | `#E7EDF8` | Top bar text and icons |
| bar-waiting | `#FBBE4E` | `#FBBE4E` | Waiting count in the top bar (`waiting` is too dark on the light-mode bar) |
| mark | `#8C90FF` | `#8C90FF` | Active nav underline, brand mark, focus ring inside the top bar |
| scrim | `rgb(13 22 38 / 45%)` | `rgb(0 0 0 / 60%)` | Dialog backdrop |

Shadows: `elevation-1` `0 1px 2px rgb(13 22 38 / 8%)` for cards; `elevation-3` `0 12px 32px rgb(13 22 38 / 24%)` for dialogs, popovers and the page card (dark: `rgb(0 0 0 / 50%)`).

### D4. Type, Space, Shape, Motion

- **Type:** `system-ui, -apple-system, sans-serif`. Scale: `label-sm` 12/16 600 uppercase +0.05em (column headings, section labels); `body-sm` 13/18; `body-md` 15/22 (default); `title-sm` 16/22 650; `title-md` 20/28 700; `title-lg` 28/34 750 (page titles). Row titles 15 px weight 560. Ages and counts use `font-variant-numeric: tabular-nums`.
- **Space:** 4 px base: `xs` 4, `sm` 8, `md` 12, `lg` 16, `xl` 24, `2xl` 32. Main column max width 64 rem (was 60) to fit the columns.
- **Radii:** `sm` 4 px (pills' inner, icon buttons), `md` 6 px (inputs, buttons, list frame), `lg` 10 px (cards, dialogs), `full` 999 px (pills, dots).
- **Motion:** `fast` 120 ms ease-out (hover, tooltip), `medium` 180 ms ease-out (card, dialog). Under `prefers-reduced-motion: reduce` every transition and animation is off.

### D5. Icons

- Dependency `lucide` (exact version pinned at install, ISC). Its exports are icon nodes (`[tag, attrs][]`); `web/src/icons/Icon.vue` renders them with Vue's `h()` into an `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">`. No `innerHTML`, so `web_src_has_no_html_sinks` keeps passing and Trusted Types are untouched. Sizes: 16 px in rows, toolbar and buttons; 18 px in the top bar; 20 px in page headers.
- `web/src/icons/map.ts` names every icon the UI uses, in one place: options `ListChecks`, decisions `SquareCheckBig`, plan `ListOrdered`, draft `PenLine`, checks `CircleCheck`, work `Table2`, report `FileText`; All Pages `Layers`, Waiting on You `Inbox`, Settings `SlidersHorizontal`, find `Search`, filter `Funnel`, sort `ArrowUpDown`, back `ArrowLeft`; pin `Pin`, unpin `PinOff`, delete `Trash2`, message `MessageSquare`, open `SquareArrowOutUpRight`, Clear Closed `BrushCleaning`, dismiss `X`, stop `CircleStop`; waiting `Bell`, closed `Archive`, unattended run `Moon`, stale `Clock`. If a name is missing from the pinned version, the group's implementer picks the nearest Lucide icon and records it here. Group 2 pinned `lucide` 1.87.0: every name resolves, so nothing was substituted (`Trash2` and `SquareArrowOutUpRight` are that version's kept aliases of `Trash` and `SquareArrowUpRightExit`, the same drawings). The working and idle agent marks stay CSS dots (filled with a soft ring; hollow).
- An icon beside a word is `aria-hidden`. An icon alone carries meaning through its control's or cell's accessible name.
- **Tooltips** (`web/src/icons/Tip.vue`): a small dark label (`ink` on `surface` inverted) after 150 ms of pointer rest or at once on keyboard focus of the control it names; it hides on pointer leave, blur or Escape (WCAG 1.4.13: dismissable, hoverable, persistent). Tooltips repeat the accessible name; they never hold the only copy of information.
- `web/THIRD-PARTY-NOTICES.md` carries Lucide's ISC notice.

### D6. List Rows

- The list becomes an ARIA table (`role="table"`, `rowgroup`, `row`, `columnheader`, `cell`) laid out with CSS grid, so every row shares one column template: `1.5rem minmax(0,1fr) 9rem 5.75rem 1.75rem 4.5rem 2rem 2rem` (type, page, repo, state, agent, age, pin, delete). Row height 2.5 rem; one line; long titles and repos end in an ellipsis and are whole in the accessible name.
- Heading row: (Type, sr-only), Page, Repo, State, Agent (icon column, visible label "Agent"), Age (right-aligned), (Actions, sr-only). Not sortable (sorting stays in the toolbar).
- Cells: type icon (`role="img"`, name "<Type> page"); title link; repo label (muted); Waiting pill (`waiting`) or Closed pill (outlined, muted) or empty; agent dot (`role="img"`, name "Agent working" / "Running unattended" / "Agent idle"; the visible word moves into the tooltip and the name); age (muted, tabular). Pin is one toggle button, `aria-pressed`, named "Pin <title>" (the name stays fixed; the pressed state says pinned; no "Unpin" name and no "Pinned" badge), filled `primary` when pressed. Delete is an icon button named "Delete <title>".
- These change what existing tests expect, so the main spec's Agent Indicator and Pin From the List requirements are modified, and these tests change their expectations in group 5 (by name): `agent_indicator_follows_turn_live` (read the row's agent cell name, not a visible word; the page header keeps its dot and word; `busy_turn_reads_idle_after_30_minutes_without_event` is a unit test of the indicator logic and is unchanged), `pin_from_row_moves_page_first_in_every_tab` and every other `list.spec.ts` test that looks for the text "Pinned" (read `aria-pressed="true"` on the Pin toggle), and the tests in `agent.spec.ts` and `a11y.spec.ts` that press a button named "Unpin <title>" (press the Pin toggle and check `aria-pressed`).
- Every second row in each table is `stripe`; Waiting rows have a 3 px `waiting` bar on their left edge. Hover raises the row to `stripe-hover`; the held-list and gone-row behaviour from `add-ux-polish` is unchanged.
- The finder's rows use the same type icon, pill and age columns (no actions).

### D7. Detail on Hover, Focus and Click: The Page Card

- `web/src/preview/PageCard.vue` shows, for one page: type icon and type name, title, state (Waiting, Closed or Open), owner label, agent state and last activity ("Working · last hook 2 min ago"; "Running unattended" — the preview carries `run_open` only, no start time), changed age, undelivered answers ("2 answers not yet delivered", from `held + claimed`), pinned, and a live preview (D8). It is a popover (`popover="manual"`, `role="dialog"`, `aria-label="<title>: details"`), placed to the right of the row's title cell when there is room, else below; never covering the row it describes.
- **Placement:** the popover element lives inside the row's title cell (so the table structure stays valid) and shows in the top layer. Its position is computed from the title cell's `getBoundingClientRect()` and set through Vue's `:style` binding, which writes through the CSSOM (allowed by `style-src 'self'`; no `style` attribute in markup, no inline `<style>`).
- Opens: pointer rests 500 ms on a row (not on its pin or delete); the title link has keyboard focus for 500 ms (the keyboard route to the card); a click on the type, state or agent cell opens it at once and pins it (it then stays until closed; these cells are not focusable, so keyboard users get the same card from the title). Only the person's pointer, focus or click opens it.
- Closes: pointer leaves the row and the card for 250 ms (unpinned cards); focus leaves the row and the card; Escape (focus returns to the title link if it was inside the card); clicking outside; the list scrolling; a pinned card's close button. At most one card is open.
- While open its content follows live changes (that changes text, never focus or position). If the page is deleted, the card says "This page was deleted" and closes when the pointer or focus leaves.
- Icon cells and the agent dot also show their tooltip (D5) on hover, so a glance gives the name and a rest gives the card.

### D8. Live Preview

- `web/src/preview/PagePreview.vue` draws the page with the same components the page view uses (`Options`, `Decisions`, `Plan`, `Draft`, `Checks`, `Work`; none of them touches the outbox or global state), passed a page object built from the preview read (empty answers, empty staging, `closed: true`), inside an `inert` frame scaled to 50 % (`transform: scale(0.5)`, origin top left), clipped to 24 × 15 rem with a fade at the bottom. The frame is `aria-hidden="true"`; the card's text carries the meaning.
- `closed: true` draws an open page's controls disabled. Accepted: the preview shows content, not controls, and the card's text says whether the page is open.
- Element ids inside page components come from a scope (`provide('idScope', …)`, a `useScopedId()` helper), so a preview never repeats an id of the page behind it.
- **Reports** in previews do not use `ReportView`: it sets the document-wide `CSS.highlights` entry `ao-comment` (a preview with no answers would delete the open report's comment highlights), subscribes to the outbox and listens for selection changes. New `web/src/report/ReportBody.vue` takes `report_html`, sanitises it with the same sanitiser module and writes it into its own shadow root with `report.css`, and does nothing else. `ReportView` is refactored to use `ReportBody` for its body, so both share one sanitising path: `ReportBody` exposes its shadow root and emits `filled` each time it writes the body, and `ReportView` keeps selection, anchors and `paint()` on that root. Test: `report_preview_keeps_open_report_highlights`.
- While loading, the frame shows the preview skeleton; if the read fails, "Preview unavailable" with the card's text still shown.

### D9. Finder Preview Pane

- The finder dialog widens to `min(64rem, 100vw - 2rem)` with two panes: results (24 rem) and the highlighted page's card (D7 content without the popover behaviour). The preview follows the highlight after 120 ms of rest (arrow keys held down don't fetch every row). The combobox, listbox and keyboard rules are unchanged; the pane is `aria-live="off"` and labelled "Preview".
- Below 52 rem of viewport width the pane is hidden.

### D10. Page Store and Batched Reads

- `web/src/data/pageStore.ts`: `createPageStore({ request, subscribe, now })` returns `{ watch(id): Handle, peek(id) }`. A handle exposes `entry: Ref<{ preview?: PagePreview; loading: boolean; error?: ApiError; gone: boolean }>` and `release()`. Components get the store through `provide(PAGE_STORE, store)` in `main.ts` and `usePageStore()` (`inject` with a clear error if missing); composable `usePagePreview(id: Ref<string | undefined>)` wraps watch and release.
- **Batching:** ids asked for are queued; the queue flushes 16 ms after its first id, or at once at 50 ids, as one `POST /api/page-previews` with `{ids}` (deduplicated, at most 50; more ids flush in further requests). At most one request per id is in flight; a re-read asked for during one waits for it.
- **Freshness:** the store follows the same event stream as `live.ts` (through its subscribe hook) and the same catch-up rule: an entry is stale when `page_changed`, `answer_changed`, `page_deleted` or `page_pinned` names its page with a `seq` above the entry's, or `session_changed` or `run_changed` names its owner session, or `boot` changes. Stale entries with a watcher are re-queued; stale entries without one are dropped. A stream reopen and a `resync` event each re-queue every watched entry and drop every unwatched one.
- **Where batching pays in this change:** one card and one finder pane are open at most, so ordinary use asks for one id at a time. Batching collects the re-reads after a reopen or `resync` (a pinned card plus the finder pane, say) and is what the follow-up card layout needs. Tests prove it at the unit level; the e2e suite checks, from the list (a page view sends its own `GET /api/pages/{id}`), that previews go only through the batch route.
- **Eviction:** unwatched entries stay cached 60 s, then go; at most 100 entries are kept (least recently used out first).
- **Errors:** a network error or 5xx retries after 1 s, doubling to 5 s, as `live.ts` does; a 401 sets `unpaired` as `api()` already does (test `store_401_sets_unpaired`); ids reported `missing` become `gone: true`.
- The existing `useListing`, `usePage` and `useSettings` stay as they are; the row delete confirm keeps using `usePage` (it needs answers).

### D11. The Batch Route

- `POST /api/page-previews` with `{ids: [string]}` (`deny_unknown_fields`), behind the same Host, Origin, header and cookie checks as every `/api` route. 1 to 50 ids, each a valid page id; otherwise 422 `invalid_data: ids` (a body with no `ids` at all is `invalid_data: body`, as for every route's missing field). Duplicate ids are allowed and answered once, at their first position.
- Reply `{boot, seq, pages: [PagePreview], missing: [id]}` from one store read (one transaction), in the order asked. `PagePreview` is the page view (`id, page_type, title, session, version, data, state, revision, created_ms, updated_ms`) plus `closed` and `owner` (as `GET /api/pages/{id}` gives them), `pinned_ms`, `held` and `claimed` (as the listing summary in `GET /api/pages` gives them), and, for reports, `report_html` rendered by the same function `GET /api/pages/{id}` uses. No answers, tokens, folders or config dirs.
- Logs one DEBUG line with the route and the number of ids, nothing else (like every other read route, nothing at INFO; branch review round 1).
- Read-only: no event, no state change.

### D12. Modal Confirm Steps

- `web/src/ui/ConfirmDialog.vue` wraps a native `<dialog>` opened with `showModal()`: a backdrop (`scrim`), the rest of the page inert (native), focus on the safe action (Cancel) when it opens, Tab and Shift-Tab cycling inside (native), Escape and Cancel close it, and on close focus returns to the control that opened it. After a successful row delete, focus always goes to the current list view's `h1` ("Pages" or "Waiting on You", made focusable with `tabindex="-1"`), because a held list may keep the deleted row greyed in place with its Delete button still in the document. A finished Clear Closed Pages keeps today's behaviour: its result line gets focus when `focusResult` is true, else focus returns to the Clear Closed Pages button. Clicking the backdrop does nothing (a confirm needs a button).
- Focus starts on Cancel, not on the dialog itself. These existing checks change their expectations in group 4: `delete.spec.ts` (the alertdialog has focus), `delete_from_row_uses_confirm_step_and_stays_on_list`, `clear_closed_removes_only_closed_unpinned_delivered_pages` and `run_banner_stop_ends_run` (the confirm step has focus) all become "focus is on Cancel inside the alertdialog"; the check in `list.spec.ts` that the held list (group "Pages") has focus after a row delete becomes "the list view's `h1` has focus".
- Used by: the page header's Delete (body `DeleteConfirm.vue`, unchanged text and counts), a row's Delete (`RowDelete.vue`), Clear Closed Pages (`ClearClosed.vue`), and Stop in the run banner (`RunBanner.vue` until branch review round 1; now `StopConfirm.vue`, mounted outside the banner so it outlives the run). Each dialog keeps its `alertdialog` role and its heading as its name.
- A dialog opens only inside a click or key handler of the person; no watcher, event or timer calls `open()`. If its page is deleted while it is open, the delete dialog shows the existing "already deleted" state with one Close button. Likewise, if the page is republished while page Delete is open, it says the page was replaced, and if the run ends while Stop is open, it says the run has already ended; each then offers only Close, and focus moves (to the page `h1` for Stop) only when you close it.

### D13. Loading States

- List: until the first listing arrives, the table shows its heading row and 6 skeleton rows (striped, shimmering blocks in the title, repo and age columns; still under reduced motion), with a visually hidden "Loading pages" status. Page view: header and three card skeletons. Finder: 5 skeleton rows. Page card: the preview skeleton. Settings: one skeleton line.
- Skeleton blocks use `stripe` on `surface` (and `line` on `stripe` rows), not new colours.

### D14. App Icon

- Master SVG `web/src/assets/app-icon.svg` (round 3 "With a Desk Lamp", 64 × 64 viewBox, Blueprint colours; added with the plan) plus `app-icon-small.svg` for sizes under 24 px. `web/index.html` links both as icons (`sizes="any"` for the master, `sizes="16x16"` for the small one) through Vite, so they land in `/assets/` with hashed names under `img-src 'self'` (the shell serves only `/assets/*` files; a root `/favicon.svg` would get the HTML shell).
- `macos/notifier/make-icon.sh` renders the masters to PNG at 16, 32, 64, 128, 256, 512 and 1024 px (small master for 16 and 32) with the Playwright Chromium the web tests already install, assembles `AppIcon.iconset`, runs `iconutil -c icns`, and writes `macos/notifier/AppIcon.icns`, which is committed. `build.sh` copies it into `Contents/Resources/` before signing; `Info.plist` adds `CFBundleIconFile` = `AppIcon`. `service install` copies the bundle whole, so no Rust change.
- Seeing it needs a notifier rebuild and `service install`, which change the machine: asked for after merge.

### D15. Theme Switch and Turn On (Plan Questions)

Answered on the plan page (12/5/2026, plan approved at version p1): **Q1 Mac dialog plus a waiting modal** and **Q2 follow the system setting**, the recommended picks below. Task 4.2 builds the waiting modal (`turn_on_shows_waiting_modal_while_mac_dialog_is_up`); task 3.2 adds no theme switch.
- **Q1, unattended Turn On.** Default (recommended): the native Mac dialog stays the only confirm (its security rule is unchanged); while the Turn On request is waiting on it, the browser shows a modal "Confirm in the dialog on your Mac" with the same backdrop. The modal closes when the request returns, and Settings shows the outcome as today. Its Close button closes only the browser modal: the Mac dialog still decides, and the service gains no route. Alternatives: a browser modal before the Mac dialog (two confirms), or no change.
- **Q2, theme switch.** Default (recommended): follow the system setting, no switch. Alternative: a Light, Dark, System choice in Settings, stored in the browser.

## Global Constraints

- Every colour in `web/src/**/*.css` and `.vue` styles comes from a `--ao-*` property (test `css_uses_only_theme_properties`; the report stylesheet's own reset is allowed its `inherit` and `currentColor`).
- The CSP stays exactly as it is (`shell.rs`, `tests/browser_api.rs`, `e2e/live.spec.ts`); no inline styles or data: URIs (`build_inlines_no_assets` keeps passing). Lucide renders as elements, so Trusted Types are untouched.
- Constants: `CARD_DELAY_MS = 500`, `CARD_CLOSE_GRACE_MS = 250`, `TIP_DELAY_MS = 150`, `FINDER_PREVIEW_DELAY_MS = 120`, `STORE_FLUSH_MS = 16`, `STORE_MAX_IDS = 50`, `STORE_TTL_MS = 60_000`, `STORE_MAX_ENTRIES = 100`, `PREVIEW_SCALE = 0.5`; server `MAX_PREVIEW_IDS = 50`.
- UI copy (our own words): column headings "Page", "Repo", "State", "Agent", "Age"; pills "Waiting", "Closed"; agent names "Agent working", "Running unattended", "Agent idle"; card lines "<n> answers not yet delivered" ("answer" for 1), "<Working or Idle> · last hook <age>", "Running unattended", "This page was deleted", "Preview unavailable"; loading status "Loading pages"; finder pane label "Preview".
- The hard rule from `add-ux-polish` holds: no event, toast, card, store read or live change changes the route, focus, scroll, or opens a dialog, finder or card.

## Interfaces per Task Group

| Group | Consumes | Produces |
|---|---|---|
| 1 Design document and tokens | D2–D4 | `DESIGN.md`, `web/src/theme.css`, `design:lint` script, token tests |
| 2 Icons and tooltips | D5, group 1 | `Icon.vue`, `map.ts`, `Tip.vue` |
| 3 Theme the shell | groups 1–2 | restyled `app.css`, top bar, toolbar, buttons, cards, banners, toasts, page header, favicon link (placeholder until group 9) |
| 4 Modal confirms | group 3, D12 | `ConfirmDialog.vue`, four confirm steps moved into it (out of the list, before it becomes a table) |
| 5 List table | groups 1–4, D6 | `PageRow.vue` as a table row, heading row, pin toggle, list skeleton |
| 6 Batch route | D11 | `POST /api/page-previews`, `pages::previews` store read |
| 7 Page store and loading | group 6, D10, D13 | `pageStore.ts`, provider, `usePagePreview`, skeletons |
| 8 Cards and previews | groups 5, 7, D7–D9 | `PageCard.vue`, `PagePreview.vue`, `ReportBody.vue`, id scope, finder pane |
| 9 App icon | D14, the masters already in `web/src/assets/` | `app-icon*.svg`, `AppIcon.icns`, `make-icon.sh`, `build.sh`, `Info.plist` |
| 10 Accessibility, docs, roadmap | all | axe and keyboard specs, README, roadmap, follow-up row |

**As built (group 3):** the top bar's app mark is drawn by `app.css` as a background image (`url('./assets/app-icon.svg')`, emitted to `/assets/` by Vite), because `web_src_has_no_html_sinks` allows `src` only in `SafeLink.ts` and `Markdown.ts`. The run banner's Stop opener is a secondary button with the stop icon (DESIGN.md: danger only on the confirming button). `agent_html_in_fields_renders_as_text` in `pages.spec.ts` now excludes the page header's own Message and Delete icons (`.page-head .head-row > button > svg.icon`) from its no-SVG check; a selector change only. Until group 5, the list keeps its flex rows: type, owner, agent, age and actions have fixed widths, and the state pill and Pinned sit after the title, so the fixed fields line up.

**As built (group 4):** `ConfirmDialog.vue` draws its heading, body and confirm button only while open (Cancel always, so it takes focus the moment `showModal()` runs), and owns Escape (`preventDefault`, so `Tip.vue`, which now ignores an Escape whose default is prevented, leaves it alone). Chromium lets Tab leave a modal for its own toolbar, so the dialog wraps Tab and Shift-Tab itself. Clear Closed Pages closes its dialog when you confirm, and the deletes go out after: `clear_closed_result_leaves_focus_you_moved` moves focus to the search box while they are pending, which a modal open over the page would block; the result line takes focus when focus is still on Clear Closed Pages or nowhere. A row's dialog whose page went meanwhile shows the deleted line with Close, and closing it focuses the list view's heading as after a delete (the row is greyed or gone). Command-K does nothing while a confirm dialog is open. `row_actions_and_finder_work_from_keyboard` in `a11y.spec.ts` checks Cancel has focus where it checked the alertdialog (the same D12 change), and `row_delete_shows_page_deleted_meanwhile` in `dialog.spec.ts` covers the deleted-meanwhile state.

**As built (group 5):** the heading row is its own `ListHead.vue`, shared by `HeldList.vue` and `ListSkeleton.vue`; its Actions heading spans the pin and delete columns (`aria-colspan="2"`). The skeleton is drawn by the two list views (`PageList.vue`, `Waiting.vue`) in place of their old "Loading…" line, since `HeldList` needs a listing; its table is `aria-hidden` and a visually hidden status says "Loading pages". Each icon cell (type, agent, pin, delete) is its `Tip`'s anchor, so the whole cell takes the pointer and only the title and repo text clip; the Pin and Delete tooltips read "Pin" and "Delete". `AgentDot` gains a `bare` mode for the row (the dot alone, named from `INDICATOR_NAMES`); the header keeps its dot and word. Finder rows also show the Closed pill. Two test changes beyond those named in 5.1: `message_box_sends_message_answer` (`status.spec.ts`) looks for the page's Closed pill inside `main`, because the closed finder dialog now holds one too (a selector change), and the axe `check` in `a11y.spec.ts` waits for finite animations to end, because it could read a confirm dialog's colours mid-fade.

**As built (group 6):** `GET /api/pages/{id}` has no top-level `closed` (only `state.closed`), so a preview's `closed` comes from the listing summary, with `pinned_ms`, `held` and `claimed`: true only when `state.closed` is `true`. `owner` is the same owner status the page read gives. `Store::previews` takes the ids, drops repeats, and reads summaries, page views and owners in one deferred transaction that it rolls back; `page_summaries` now takes SQL parameters for its id filter. `report_html` comes from one `report_html` function in `browser_api.rs` that `get_page` also calls, and it is left out (not null) for any page that isn't a report. The log line (DEBUG since branch review round 1) is `route=api_page_previews ids=<n>`, with `n` the number of ids asked, repeats included. An id list that isn't an array of strings is also `invalid_data: ids`; a missing `ids` is `invalid_data: body`.

**As built (group 7):** `live.ts` exports `subscribe(feed)`, where a `StreamFeed` gets every envelope and `opened()` each time the stream opens or another tab pairs this browser (the moments the live views read again); the store subscribes on its first watch, and `main.ts` gives it `readPreviews` from `api.ts` (which goes through `api()`, so its headers and 401 rule). An entry let go before its read went out, or whose last read failed, is dropped at once rather than cached, and a failed read of an entry nobody watches drops it (a read only happens when an entry is new or stale). A page the reply leaves out is treated as missing; a page deleted after a read keeps its last preview with `gone: true`. The skeletons are one `ui/Skeleton.vue` (`kind` page, finder or line); the page view and Settings add visually hidden statuses "Loading page" and "Loading the setting", and the finder's existing status line reads "Loading pages" (visually hidden) until the first listing. The page-view header's blocks sit on the page background, so they take `line`, as blocks on striped rows do.

**As built (group 8):** the card's text is `preview/CardDetails.vue`, shared by the list's card (`preview/PageCard.vue`, the popover) and the finder's pane; the open and close rules are `preview/rowCard.ts`, which keeps the one open card app-wide. The card is drawn only while open, so a row holds no hidden dialog. Placement: the title cell's right-hand neighbours are the row's own cells, so "to the right of the title cell" is read as beside the row's right edge; with no room there the card goes below the row, or above it when there is more room above (then held by its bottom edge, so text that grows later grows away from the row). The card has `tabindex="-1"`, so a click inside it keeps focus within it; it is not a Tab stop (Tab from the title goes to Pin). `focusQuietly()` marks focus the UI puts back itself (the held list after a listing, the finder on close, a closed card): a title link that gets it doesn't open its card. Radio group names in the page components take the id scope too, so a preview's radios never join the page's groups. `.row-state` now stretches to the row's height, so an empty state cell still takes a click. "Preview unavailable" stands in place of the frame, outside it, so it is read. Finder: the results take the width left beside a 26 rem pane (the card's width), not a fixed 24 rem, which can't hold D6's columns; the pane mounts only while the window is at least 52 rem wide (`matchMedia`), so a hidden pane reads nothing. `ReportBody` exposes `root()` and emits `filled` with the root; `ReportView` keeps selection, anchors and `paint()` on it.

**As built (group 9):** group 3 already linked both masters, so `build_links_svg_icons_from_assets` passed on the first real build; it was seen failing against a built `index.html` with the 16 px link removed. `web/scripts/render-icon.mjs <svg> <size>:<png>...` does the rendering for `make-icon.sh`. In the iconset the small master draws `icon_16x16`, `icon_16x16@2x` and `icon_32x32` (16 and 32 px images); `icon_32x32@2x` (64 px) and up use the full master. The masters' tile fills about 92% of the canvas with no margin or shadow, larger than the roughly 80% tile of current macOS app icons, so `render-icon.mjs --mac-grid` (coordinator ruling) scales the master so its tile, stroke included, is 824/1024 of the canvas, centred, over a drop shadow 1% of the canvas down with 1% blur at 30% black; `make-icon.sh` uses it for every iconset size, and the browser icons stay full-bleed.

**As built (group 10):** axe found nothing serious or critical on the new screens, so no app code changed. The axe test's service now runs the fake Mac dialog and the fake `claude` (as in `dialog.spec.ts`), so it can show the Stop confirm over a real open run and the Turn On waiting modal; `a11y.spec.ts` carries its own `hookedSession` and `fakeGroups`, a third copy beside `dialog.spec.ts` and `unattended.spec.ts` (moving them into `harness.ts` is left for later). Each tab holds its first `GET /api/pages` until the skeleton has been checked. The tooltip checked is a row's Pin tooltip, because resting on any other cell also opens the page card. In each scheme the setting is switched off through the test hook and back on through the slow fake dialog; the run stays open throughout. The test's timeout is 120 s (about 32 s in practice, mostly the run starting and the 5 s fake dialog). The keyboard test rests on the row's title after Clear Closed, so its card opens with the preview drawn, and Escape closes it with focus kept on the title, before it goes on to Pin.

**As built (branch review round 1):** only a real pointer move starts or restarts a row's rest (`pointermove` at a new screen position; the browser's move when rows shift under a still pointer is ignored), so the rest no longer counts from the first `pointerover`. A gone row stays usable while its card is open, and its card's own clicks get through. The page Delete and Stop dialogs live outside what they confirm (`StopConfirm.vue` is new; `RunBanner` only asks): when the run ends under the Stop dialog it says "This run has already ended." with only Close, and closing it puts focus on the page's `h1` (now `tabindex="-1"`); when another page takes the id under the page Delete dialog it says the page was replaced, with only Close (`open_tab_does_not_carry_staged_work_onto_recreated_page` in `delete.spec.ts` now expects that state where it expected the dialog gone). Each delete and Clear Closed dialog's body is its `aria-describedby`. A row's Delete names its page in plain text. The open card is placed again after a held list releases (`cardMoved` in `rowCard.ts`) and on window resize; a release leaves focus inside an open card alone, and Escape leaves the card alone while a modal dialog is open. The store marks an id that fails `PageId::parse`'s rule gone without asking for it, and a new watcher of an entry whose last read was refused (no retry waiting) reads it again. `ConfirmDialog` loses the unused `cancelDisabled`. Deferred: buffering every envelope per in-flight slot in `pageStore.ts` (the same pattern as `live.ts`); focus after a row delete landing on a visually hidden `h1` (the D12 choice) and an overflowing card not being keyboard-scrollable; moving the fake-run helpers into the shared e2e harness.

## Review Focus

- Contrast and token sync are tested, not eyeballed; check the pairs list covers every text-on-surface use.
- The hard rule: search for any path where an event, watcher or timer can open a dialog or card, or move focus.
- The batch route: no answers, tokens, folders or config dirs; one transaction; 50-id cap; logs hold only a count.
- Store correctness: catch-up rule, no lost re-read, eviction never drops a watched entry, no request storm on held arrow keys.
- Accessibility: table semantics with grid layout, tooltip rules (1.4.13), modal focus return, popover focus handling, `aria-hidden` previews with no focusable content, no duplicate ids.

## Risks / Trade-offs

- **Bigger change than earlier UI work** (owner chose previews in this change). Mitigated by ten small groups, each reviewed before the next.
- **`@google/design.md` is alpha.** Pinned exact; if a later version changes the format, the lint script stays on the pinned version until a deliberate update.
- **Rendering previews with live components** costs a render per open card; one card at a time and the finder's debounce keep it small. Reports render their sanitised HTML at half size.
- **Notification Center caches app icons.** After install the old blank icon may stay until macOS refreshes it; the post-merge check says what was seen.

## Assumptions

- The owner's answers in D1 stand as recorded.
- `lucide` keeps exporting icon nodes as `[tag, attrs][]` arrays (true of its current releases).
- Chromium from `@playwright/test` can render the SVG masters for `make-icon.sh`; `iconutil` is present on macOS.

## Baseline (12/5/2026)

On the branch at the plan commit (code identical to `origin/main` 89a1456): `cargo test --workspace`, clippy, fmt, build, typecheck and 127 unit tests pass; the e2e suite passed 72 of 73. `listing_ignores_sessions_that_own_no_listed_page` failed once in the full run and passed three times alone: a pre-existing timing flake, not caused by this change (the listing is read at start and again when the event stream opens, and the second read could land after the test started counting; branch review round 1 fixed the test to wait for that read before counting, and it passes 10 of 10 in a whole-file run). It also reads the row's `.agent-dot` word, so group 5 updates it with `agent_indicator_follows_turn_live`.

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
| 1 (12/5/2026) | Fresh general-purpose subagent, adversarial plan review | 9: tests whose expectations change (agent word, Pinned, Unpin, dialog focus) not named and two requirements not modified; `css_uses_only_theme_properties` could not pass in group 1; missing tokens (`on-danger`, `on-working`, highlight, hover stripe) and failing top-bar pairs; `ReportView` unusable as a preview (shared highlight registry, outbox); report-render test in the wrong crate; "since <time>" has no data; `resync` missing from the store rule; the hover batching test proved nothing; reduced-motion test ran before cards and dialogs existed, and D15 was open | Named the changed tests (D6, D12, groups 4–5) and modified Agent Indicator and Pin From the List; moved the CSS test to 3.1; added `stripe-hover`, `on-working`, `on-danger`, `highlight`, `bar-waiting` and the bar pairs, `mark` as the top-bar focus ring; added `ReportBody.vue`; moved the render test to `browser_api.rs`; dropped "since <time>"; added `resync`; replaced the hover test with a batch-route check and kept batching proof in unit tests; extended the reduced-motion test in groups 4 and 8; D15 now holds the recommended defaults. Minor: swapped the list-table and modal groups, card placement and keyboard route stated, duplicate ids and data sources in D11, focus target named, `store_401_sets_unpaired`, plist read in Rust |
| 2 (12/5/2026) | Same reviewer, confirmation pass | 3: four more focus checks the modal change breaks were unnamed; the Q1 default's Cancel needed a withdraw route the service lacks; test 3.1 expected `waiting` for the top-bar count | Named the four checks (D12, 4.1); the Q1 default's browser modal closes only itself and the Mac dialog still decides; 3.1 expects `bar-waiting`. Minor: 3.1 text fixed; focus goes to the current list view's `h1` after any successful delete; dropped the unit test from the changed list; dark `highlight` darkened to `#4A3800` and all text pairs on it checked; `ReportBody` exposes its root and a `filled` signal, with the report tests in 8.2's must-pass list; the batch-route test runs from the list |
| 3 (12/5/2026) | Same reviewer, confirmation pass | 1: D12 sent focus to the `h1` after Clear Closed, dropping today's focus on the result line (`list.spec.ts` checks it) | Narrowed the `h1` rule to a successful row delete; Clear Closed keeps today's focus. The reviewer stated no further material findings once this was narrowed |
| Branch review round 1 (12/5/2026, base 066035d) | Four fresh reviewers: correctness, security, runtime, use and docs | 4: M1 rows arriving under a still pointer opened a page card (the hard rule); M2 the Delete and Clear Closed dialogs had no `aria-describedby`, so their warnings were never read; M3 the README's page list described the old row; M4 a kept card of a deleted page went inert (Close dead, clicks falling through, its text out of the accessibility tree) | M1 rest starts only on a real pointer move (`rows_arriving_under_a_still_pointer_open_no_card`); M2 each body is the dialog's description (`confirm_dialogs_describe_their_warning`); M3 README rewritten to D6, cards and the finder pane; M4 the row stays usable while its card is open (`kept_card_of_a_deleted_page_still_answers`). Minor m1–m14: Stop dialog survives the run ending; page Delete dialog survives the id being republished; preview reads log at DEBUG (spec scenario reworded); the sanitised-report test clicks the kept link; the store skips invalid ids and re-reads a refused entry for a new watcher; a row's Delete names its page; the card follows its row after a release or resize; focus in a card survives a release; Escape goes to a modal over a card first; Tip on the card's Close; DESIGN.md card line and finder widths match the code; `cancelDisabled` removed; the flaky listing test waits for the post-open read. Deferred items are in the As-built note above |
| Branch review round 1, confirmation (12/5/2026, base acc19b0) | One fresh reviewer | 0. All of M1–M4 fail on the old code and pass now; m1–m14 fixed. Minor: the browser-ui spec and D12 did not describe the Stop and replaced-page dialog states; `read_error_shows_try_again_that_reads_again` failed far more often on the branch than on main, because it paused the page clock only 10 ms ahead of Node's clock while the first render was busy | Two scenarios added under Modal Confirm Dialogs and D12 updated; the test pauses 1 s ahead of the page's own clock (15 of 15 passed). No further material findings |
