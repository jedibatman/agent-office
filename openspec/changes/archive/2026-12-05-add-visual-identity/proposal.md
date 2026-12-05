# Proposal: Add Visual Identity

## Why

After the UX polish walkthrough (12/5/2026) the owner asked for agent-office to look like itself: a formally documented design, its own palette in light and dark, more contrast, striped lists, list rows whose badges line up in fixed columns (some as icons), modal confirm steps, an app icon, and a live preview of what is on each page. Today the UI is plain system blue on white or near-black, rows are ragged because every badge is as wide as its word, confirm steps sit inline in the list, and nothing shows a page's content until you open it.

**Goal:** give the browser UI and the notifier a distinct, documented visual identity, make the page list scan as a table, and let the owner see a page's content from the list and the finder, without breaking the rule that nothing an agent does moves the screen.

## What Changes

- **`DESIGN.md`** at the repo root, in the Google Labs DESIGN.md format (alpha): design tokens in YAML front matter (colours with `light` and `dark` groups, typography, spacing, radii, motion, components) and prose in the format's section order. The web app's CSS custom properties mirror its tokens, and tests keep the two equal and every text pair at WCAG AA.
- **Blueprint theme.** Cool blue-grey surfaces, indigo for links and primary actions, amber for Waiting on You, a deep navy top bar with the app mark; light and dark from the system setting. Stronger lines and control borders for definition. Striped rows in every list.
- **Icons.** Lucide icons (the `lucide` package, rendered as Vue elements, never as HTML strings) throughout: top bar, toolbar, section headings, buttons, page-type marks, row columns, finder, toasts. Icon-only controls have accessible names and tooltips.
- **List rows as a table.** Fixed columns: type icon, title, repo, Waiting or Closed, agent icon, age, pin toggle, delete. A heading row (Page, Repo, State, Agent, Age). Pin and Pinned merge into one toggle. Waiting rows get an amber edge.
- **Detail on hover, focus and click.** A page card opens when the pointer rests on a row, when its title has focus, or at once when you click its type, state or agent icon: the page's type, state, owner, agent state and last activity, undelivered answers, and a live preview of the page.
- **Finder preview pane.** The Command-K finder shows the highlighted page's card beside the results.
- **A shared page store.** Previews read through one store, provided to components, that batches the ids asked for in a short window into one request to a new `POST /api/page-previews` route, re-reads only watched entries on live events, and evicts unwatched ones. Every view gets a loading state.
- **Modal confirm steps.** Page Delete, row Delete, Clear Closed Pages and Stop become modal dialogs with a backdrop, focus kept inside and returned on close. They open only from the owner's own click or key press.
- **App icon.** A desk-and-monitor mark (final variant chosen on the owner's page) as the browser tab icon and as the notifier helper's macOS icon.

## Capabilities

### New Capabilities

- `visual-identity`: the design document, tokens, theme, contrast and icon rules, the app icon.

### Modified Capabilities

- `browser-ui`: list rows, the confirm steps, the finder, loading states, page cards and previews, the accessibility check.
- `browser-api`: the batch preview route.
- `notifications`: the helper carries the app icon.

## Impact

- **New code:** `DESIGN.md`; `web/src/theme.css`; `web/src/icons/` (`Icon.vue`, the icon map, `Tip.vue`); `web/src/ui/ConfirmDialog.vue`; `web/src/data/pageStore.ts` and its provider; `web/src/preview/` (`PageCard.vue`, `PagePreview.vue`, skeletons); `web/src/assets/app-icon.svg`; `macos/notifier/AppIcon.icns` and `macos/notifier/make-icon.sh`; new e2e specs `theme`, `preview`, `dialog`.
- **Changed code:** `crates/agent-office/src/service/browser_api.rs` (one route), `crates/ao-core/src/pages.rs` (one batch read), `web/src/{app.css,App.vue,main.ts,live.ts,types.ts}`, `web/src/list/*`, `web/src/find/Finder.vue`, `web/src/pages/{DeleteConfirm.vue,RunBanner.vue,PageHeader.vue}`, `web/src/views/*`, `web/src/toast/Toasts.vue`, `web/index.html`, `macos/notifier/{build.sh,Info.plist}`, `web/e2e/a11y.spec.ts`, `README.md`, `docs/roadmap.md`.
- **No schema change.** One new read-only route.
- **Dependencies:** runtime `lucide` (ISC); dev `@google/design.md` (Apache-2.0, alpha, pinned) and `yaml`.
- **Follow-up:** `add-card-layout`, a thumbnail card layout you can switch to instead of the list, on the same store and previews.
