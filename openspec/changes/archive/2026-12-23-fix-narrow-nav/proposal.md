## Why

The hands-on check of `add-comment-popover` (12/18/2026, release `0.1.0-pre.935`) found that the top bar doesn't fit a phone-width window. At 375 px its nav (All Pages, Waiting on You with its count, Settings) is 478 px wide, because the bar's flex row doesn't wrap and its parts shrink no further. The browser then widens the layout viewport to 478 px, so every page column ends about 100 px short of the screen's right edge.

The page header has the same problem one level down. A page's title shares its row with Message and Delete, and with `overflow-wrap: anywhere` it breaks mid-word in the little space left. On the check's test page, "Comment" split into "Comme" and "nt".

The page list is worse still, found when this plan was checked against `main` on 12/23/2026. Its table's fixed columns and gaps take 552 px beside the title, so at 375 px every title is squeezed to nothing and the page is 589 px wide. Its cards are at least 19 rem wide, 32 px more than a 320 px window has room for.

This was there before `add-comment-popover`: `web/src/App.vue` and the top bar's styles weren't touched by it. It matters more now, because that change made narrow windows a supported layout (the bottom sheet below 56 rem, tap below 40 rem).

## What Changes

- **The top bar fits every width from 320 px up.** As the window narrows, the Reconnecting status turns into an icon first (49 rem), then the nav's links show their icons only (45 rem), then the brand keeps its mark and drops its words (29 rem). The Waiting count stays, and each link keeps its accessible name. Wider windows look exactly as they do today.
- **An icon-only link shows its label in a tooltip,** on pointer rest or keyboard focus, through the existing `Tip` component.
- **The page header stacks in narrow windows.** Below 40 rem the title takes its own line and Message and Delete sit under it at the right, so the title wraps between words. The unattended mark's Settings link wraps too, instead of running off a 320 px window.
- **The page list fits too.** Below 48 rem each row stacks, with nothing dropped: the title with its age and state at the right, then agent, repo and buttons. A card is never wider than the window's column.
- **No page scrolls sideways** at 320 px or wider. A new end-to-end test checks this on the page list, a page view, Waiting on You and Settings.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: five new requirements (The Top Bar Fits Narrow Windows, A Narrow Top Bar Keeps the Status, The Page Header Stacks in Narrow Windows, The Page List Fits Narrow Windows, Cards Fit Narrow Windows) and four changed ones: List Table Layout, Card Grid Widens With the Column and Open Control Fits and Is Accessible, whose fixed columns and 19 rem cards now start at a width, and Loading States, whose rows stack like the list's.

## Impact

- **Code:** `web/src/App.vue` (label spans, tooltips, the status icon), `web/src/app.css` (media rules for the top bar, `.head-row`, the list rows with their skeleton, and the cards), `web/src/icons/map.ts` (the status icon).
- **Tests:** `web/e2e/layout.spec.ts` (overflow and header), `web/e2e/a11y.spec.ts` (axe and names at 320 and 375 px), `web/src/icons/Icon.test.ts` (its list of icon names).
- **Docs:** `DESIGN.md` (Top Bar and Navigation, Layout, List Table and Rows, Card Grid and Tiles, Icons, Tooltips), `docs/guide.md`, `docs/architecture/README.md` (Known Gaps entry replaced), `docs/roadmap.md`.
- No service, CLI, plugin or schema change.
