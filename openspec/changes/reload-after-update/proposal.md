## Why

On 12/31/2026 the owner couldn't see the reasons an agent had put on a page, and saw them only after refreshing. The page's changes had arrived live. The tab had not: it was opened before the service updated itself from 0.2.0 to 0.3.0 the night before, so it still ran 0.2.0's code, which drops the `why` of a recommended option without a word. Nothing tells a tab that the app it runs has been replaced.

Reproduced with both releases on a scratch home: a tab opened on 0.2.0 followed three versions of the page after the update and drew none of the reasons; a refresh drew them all.

The owner asked that "the frontend should auto reload or at the very least have a persistent message to the user that a new version of the app is available to allow them to do it".

## What Changes

- **A tab notices.** Each time its event stream opens, as it does after every update, a tab compares the web app the service now serves with the one it runs.
- **An out-of-date tab says so,** in a toast that floats above everything on the page and stays until the tab reloads, with a Reload button.
- **It reloads by itself when nothing can be lost:** when you go to another screen, or while the tab is in the background and you have left nothing in it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: twelve new requirements on noticing a new web app, saying so, and reloading. Toast Lifetime now speaks of toasts for pages only, and A Click Outside Closes a Thread names the toasts as an exception among popovers. The Sheet Keeps the Page Clear allows for a window too small to hold everything.

## Impact

- **Code:** new `web/src/update/build.ts`, `web/src/update/reload.ts` and `web/src/update/UpdateToast.vue`; `web/src/main.ts`, new `web/src/toast/raise.ts` and `web/src/keyClearance.ts`; `toast/Toasts.vue`, `answer/ReplyPill.vue`, `preview/PageCard.vue`, `comment/CommentSurface.vue`, `app.css`, `live.ts`, `answer/outbox.ts`, `answer/pillHidden.ts`, `list/ClearClosed.vue`, `views/PageView.vue`.
- **Tests:** `web/src/update/build.test.ts`, `web/src/update/reload.test.ts`, `web/src/toast/raise.test.ts`, `web/src/answer/outbox.test.ts`, `web/src/answer/pillHidden.test.ts`, `web/src/design/tokens.test.ts`, new `web/e2e/update.spec.ts`.
- **Docs:** `docs/guide.md`, `docs/architecture/flows.md`, `docs/architecture/runtime.md`, `DESIGN.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No service, CLI, plugin, event or schema change, and no sensitive path.
- Tabs open when this ships don't have it, so they need one last refresh by hand.
