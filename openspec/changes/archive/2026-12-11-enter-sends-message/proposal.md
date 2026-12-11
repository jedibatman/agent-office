## Why

From the replies hands-on check on 12/10/2026 ([roadmap](../../../../docs/roadmap.md#owner-requests-12102026), item 6): a message only goes once the owner clicks Send Message or Send Reply. Every chat tool the owner uses sends on Enter, so the click is friction each time. The owner asked for Enter to send, and "something like Cmd+Enter" for a new line.

## What Changes

- In a page's message box, Enter on its own sends the message (or the reply, while a Replying To chip is set), just as the send button does. It never adds a line break, including when there is nothing to send.
- Enter with a modifier (Shift, Cmd, Ctrl or Option) adds a line break where the caret is, and sends nothing. Shift+Enter is in the list because most chat tools use it.
- Enter pressed while an input method is still composing text (as in Japanese or Chinese input) is left to the input method, and sends nothing.
- A short hint beside the counter names the keys. The text box is described by the hint, so a screen reader hears it on focus.
- Only the message box changes. The report comment box and the inputs on block pages keep their current keys.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: a new requirement, Enter Sends From the Message Box. Message Box on Every Page is unchanged.

## Impact

- `web/src/answer/MessageBox.vue`, a new `web/src/answer/messageKeys.ts` with its unit test, `web/src/app.css`, `web/e2e/status.spec.ts` and `web/e2e/replies.spec.ts`.
- Docs: `docs/guide.md` (Message), `DESIGN.md` (the message box hint).
- No service, CLI, plugin or schema change.
