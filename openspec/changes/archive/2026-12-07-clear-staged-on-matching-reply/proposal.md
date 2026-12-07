# Proposal: Clear Staged Work Only for the Matching Reply

## Why

When an answer's reply comes back saved, the browser clears the page's staged work in local storage (`ao:staged:<page id>`) whatever it holds by then. The review of `match-answers-by-client-id` named this as a pre-existing gap and left it for later. If another tab has meanwhile changed the work and sent it under a new client id, that newer send is wiped from storage. Should it not have reached the service yet (answers can't get through) and that tab reload, the work is gone and its next Submit starts over.

**Goal:** a saved reply clears storage only while storage still holds the copy sent with that reply's client id, the same check the page watcher already makes.

## What Changes

- **The reply clears only its own send.** On a saved reply, the page's stored staged work is removed only when its `sending` equals the reply's client id. Newer work stays, sent or not, from this tab or another.
- **The reply's reset of the form leaves storage alone.** When the replying view resets its form after the save, it no longer writes that empty form through to storage; the matched clear above already did what storage needs.

## Capabilities

### Modified Capabilities

- `browser-ui`: "Staged Choices Kept Until Sent" removes staged work on an accepted answer only while storage still holds that answer's send.

## Impact

- **Changed code:** `web/src/answer/staged.ts` (`clearSent`), `web/src/views/PageView.vue` (`handleReply`).
- **Tests:** `web/src/answer/staged.test.ts`, `web/e2e/answer.spec.ts`.
- **No service, schema or API change.**
- **Docs:** `docs/roadmap.md` gains a row.
