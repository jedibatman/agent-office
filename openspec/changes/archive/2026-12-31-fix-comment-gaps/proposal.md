# Fix Two Gaps in Comments

## Why

The review of `add-rendered-diff` found two gaps that are older than it:

- **Cancel after a click drops the selection.** From the keyboard, Cancel brings the selected words and the Comment control back. After a mouse click on Comment they are gone, and you select the words again. `add-comment-popover` D3 only covered the keyboard, where focus would otherwise have been lost.
- **Show can leave the words out of sight.** It scrolls the window up and down, but not a wide table or a long line of code sideways.

## What Changes

- Cancel, and Escape in the compose box, select the words again and bring the control back however Comment was pressed. After a click, focus still goes back to where it was. This extends `add-comment-popover` D3 (owner, 12/31/2026).
- Show also scrolls the table or code that a comment's words are in, sideways, until they show. Words that show already move nothing (owner, 12/31/2026).

What it gives up: after Cancel the words stay selected until you click elsewhere, and a press on them drags them, as with any selected text.

## Impact

- `web/src/comment/CommentSurface.vue`, `DESIGN.md`, `docs/guide.md`, and the browser-ui spec. No change to the service, stored data or the skill.
