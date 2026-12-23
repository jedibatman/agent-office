## Why

After you delete a page from its own header, you land on the page list, and now and then the list still shows the page: greyed out, with "1 change waiting", until the pointer leaves the list. The `browser-ui` spec already says the page is not listed there.

It showed up as the browser test `delete_page_from_header_with_confirm` failing now and then, first noted under load in `add-card-layout` and measured in `fix-narrow-nav` (10 of 120 runs on `main` with six runners at once). The test is right: this is a fault in the app.

## What Changes

- **A page you delete from its header leaves the browser's own copy of the list at once,** before the list opens, so the list you land on never shows it. The Waiting on You count drops with it.
- **The hold itself doesn't change.** Rows still hold still under the pointer for every other change, including a page an agent deletes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: Sending a Delete says the list you land on never shows the page, with a scenario for a late listing read.

## Impact

- **Code:** `web/src/live.ts`, `web/src/views/PageView.vue`.
- **Tests:** `web/e2e/delete.spec.ts`, `web/src/live.test.ts`.
- **Docs:** `docs/architecture/flows.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No service, CLI, plugin or schema change.
