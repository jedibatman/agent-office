## Why

The hands-on check of `add-comment-popover` (12/18/2026, release `0.1.0-pre.935`) found that the top bar doesn't fit a phone-width window. At 375 px its nav (All Pages, Waiting on You with its count, Settings) is 478 px wide, because the bar's flex row neither wraps nor shrinks. The browser then widens the layout viewport to 478 px, so every page column ends about 100 px short of the screen's right edge.

The page header has the same problem one level down. A page's title shares its row with Message and Delete, and with `overflow-wrap: anywhere` it breaks mid-word in the little space left. On the check's test page, "Comment" split into "Comme" and "nt".

This was there before `add-comment-popover`: `web/src/App.vue` and the top bar's styles weren't touched by it. It matters more now, because that change made narrow windows a supported layout (the bottom sheet below 56 rem, tap below 40 rem).

## What Changes

- **The top bar fits every width from 320 px up.** When the nav's labels don't fit, the links show their icons only. The Waiting count stays, and each link keeps its accessible name. On a narrower window still, the brand keeps its mark and drops its words, and the Reconnecting status shows as an icon with its words in a tooltip. Wider windows look exactly as they do today.
- **An icon-only link shows its label in a tooltip,** on pointer rest or keyboard focus, through the existing `Tip` component.
- **The page header stacks in narrow windows.** Below 40 rem the title takes its own line and Message and Delete sit under it at the right, so the title wraps between words.
- **No page scrolls sideways** at 320 px or wider. A new end-to-end test checks this on the page list, a page view, Waiting on You and Settings.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: three new requirements: The Top Bar Fits Narrow Windows, The Narrowest Top Bar Keeps the Status, and The Page Header Stacks in Narrow Windows.

## Impact

- **Code:** `web/src/App.vue` (label spans, tooltips, the status icon), `web/src/app.css` (top bar and `.head-row` media rules), `web/src/icons/map.ts` (the status icon).
- **Tests:** `web/e2e/layout.spec.ts` (overflow and header), `web/e2e/a11y.spec.ts` (axe and names at 375 px).
- **Docs:** `DESIGN.md` (Top bar, Layout), `docs/architecture/README.md` (Known Gaps entry removed), `docs/roadmap.md`.
- No service, CLI, plugin or schema change.
