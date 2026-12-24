## Why

A draft opens as text (`add-comments-everywhere`), so a draft you have edited looks just like the agent's words. Reset to Agent Text is no clue: it shows on every editable draft, edited or not. You can approve a page without noticing that the text is yours, or whose it is.

The owner saw it in the hands-on look at drafts and picked the tag on 12/23/2026, from pictures with and without it.

## What Changes

- **An Edited tag on a draft card** while the card's draft is your text rather than the agent's, right after the target tag (such as Release Note). No edit, no tag; Reset to Agent Text removes it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: a new requirement, Edited Tag on a Draft.

## Impact

- **Code:** `web/src/pages/Draft.vue`, `web/src/app.css`.
- **Tests:** `web/e2e/drafts.spec.ts`.
- **Docs:** `DESIGN.md`, `docs/guide.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No service, CLI, plugin or schema change.
