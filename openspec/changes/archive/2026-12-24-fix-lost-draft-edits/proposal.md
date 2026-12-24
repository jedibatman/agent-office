## Why

When an agent rewrites a draft you have edited, your edit is set aside and offered back with Restore. That offer can be lost, and with it text you typed that exists nowhere else. A reviewer of `add-comments-everywhere` found the first two ways; the tests for them turned up two more:

1. **Two rewrites.** Any key typed after the first rewrite is a new edit. When the agent rewrites the draft again, that new edit replaces the first one.
2. **A reload.** Set-aside edits live only in memory.
3. **Change Answer, then a rewrite.** The new version is pre-picked from your last answer, and that replaces what was just set aside.
4. **Restore.** It overwrites what you typed since.

## What Changes

- **Every set-aside edit is kept,** not one per draft, in this browser's storage, until you submit or the page closes or goes.
- **Restore swaps:** what you had typed becomes an earlier edit in turn.
- **An Earlier Edits tab** on the draft lists them by version, in place of the box that stood under the draft. A draft with none shows no tabs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: Changed Draft Text Is Never Approved Unseen points to the new requirement, Earlier Edits Are Kept, which says what is kept, how long, how it is shown and what Restore does. Sending a Delete clears earlier edits too.

## Impact

- **Code:** `web/src/answer/earlier.ts` (new), `web/src/answer/carry.ts`, `web/src/answer/outbox.ts`, `web/src/views/PageView.vue`, `web/src/pages/Draft.vue`, `web/src/pages/deletePage.ts`, `web/src/app.css`.
- **Tests:** `web/src/answer/earlier.test.ts` (new), `web/src/answer/carry.test.ts`, `web/src/answer/submitted.test.ts`, `web/e2e/drafts.spec.ts`, `web/e2e/answer.spec.ts`.
- **Docs:** `DESIGN.md`, `docs/guide.md`, `docs/architecture/README.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No service, CLI, plugin or schema change.
