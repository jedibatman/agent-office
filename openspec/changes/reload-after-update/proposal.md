## Why

On 12/31/2026 the owner couldn't see the reasons an agent had put on a page, and saw them only after refreshing. The page's changes had arrived live. The tab had not: it was opened before the service updated itself from 0.2.0 to 0.3.0 the night before, so it still ran 0.2.0's code, which drops the `why` of a recommended option without a word. Nothing tells a tab that the app it runs has been replaced.

Reproduced with both releases on a scratch home: a tab opened on 0.2.0 followed three versions of the page after the update and drew none of the reasons; a refresh drew them all.

The owner asked that "the frontend should auto reload or at the very least have a persistent message to the user that a new version of the app is available to allow them to do it".

## What Changes

- **A tab notices.** Each time its event stream opens, as it does after every update, a tab compares the web app the service now serves with the one it runs.
- **The top bar stays in view** as the page scrolls, above everything but a dialog. Today it scrolls away with the page.
- **An out-of-date tab says so,** in an update bar attached under the top bar, with a Reload button, that stays until the tab reloads.
- **It reloads by itself when nothing can be lost:** when you go to another screen, or while the tab is in the background and you have left nothing in it.
- **A tab on a deleted page stays quiet** instead of asking for the page again on every change to any other page.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: fourteen new requirements on keeping the top bar in view, noticing a new web app, saying so, reloading, and leaving deleted pages alone. Three modified for the pinned top bar: Nothing an Agent Does Moves the Screen, A Click Outside Closes a Thread, and A Sent Thread Fits the Window.

## Impact

- **Code:** new `web/src/update/build.ts`, `web/src/update/reload.ts`, `web/src/update/UpdateBar.vue`, `web/src/top/raise.ts` and `web/src/top/inset.ts`; `web/src/main.ts`, `App.vue`, `app.css`, `live.ts`, `answer/outbox.ts`, `answer/pillHidden.ts`, `list/ClearClosed.vue`, `views/PageView.vue`, `preview/PageCard.vue`, `preview/rowCard.ts`, and `CommentSurface.vue`, `ThreadCard.vue`, `CommentBox.vue`, `layer.ts` and `sight.ts` in `comment/`.
- **Tests:** new `web/src/update/build.test.ts`, `web/src/update/reload.test.ts`, `web/src/top/raise.test.ts`, `web/src/top/inset.test.ts` (with `web/src/top/pinForTest.ts`), `web/e2e/top.spec.ts` and `web/e2e/update.spec.ts`; `web/src/live.test.ts`; `outbox.test.ts`, `pillHidden.test.ts` and `staged.test.ts` in `web/src/answer/`; `CommentBox.test.ts`, `ThreadCard.test.ts`, `layer.test.ts` and `sight.test.ts` in `web/src/comment/`; `PageCard.test.ts` and `rowCard.test.ts` in `web/src/preview/`; `web/src/design/tokens.test.ts`; `harness.ts`, `comments.spec.ts`, `grid.spec.ts` and `layout.spec.ts` in `web/e2e/`.
- **Docs:** `docs/guide.md`, `docs/operations.md`, `docs/architecture/flows.md`, `docs/architecture/runtime.md`, `DESIGN.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No service, CLI, plugin, event or schema change, and no sensitive path.
- Tabs open when this ships don't have it, so they need one last refresh by hand.
