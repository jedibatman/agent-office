## Why

The owner commented on words in a draft and the agent published a version without them. The open thread was then far below the page's content, cut off by the bottom of the window (12/30/2026).

An open thread is placed once, at a fixed distance from the top of the page, and again only when the window is resized. A new version that makes the page above it shorter or longer moves everything but the thread. That happens whether or not its words are still there. An open compose box has the same fault, so a comment being written can leave the window.

## What Changes

- **An open thread moves with what it is on:** its words, else its item, when the page changes around them. If nothing moves, it doesn't either.
- **One you could see stays in the window.** One you had scrolled away from stays away.
- **An open compose box does the same,** with its text, caret and focus left alone.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: a new requirement, Open Comment Surfaces Move With the Page; Agents Open No Comment Surface, Closing a Pinned Card and Compose Box Keeps Its Place give way to it.

## Impact

- **Code:** `web/src/comment/CommentSurface.vue`, `ThreadCard.vue`, `CommentBox.vue`, `layer.ts`.
- **Tests:** `web/src/comment/layer.test.ts`, `web/e2e/item-comments.spec.ts`.
- **Docs:** `DESIGN.md` and `docs/guide.md` where they say how a thread is placed, `docs/roadmap.md`, `docs/decisions/README.md`.
- No service, CLI, plugin or schema change.
