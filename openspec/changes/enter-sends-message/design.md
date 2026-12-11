## Context

The message box (`web/src/answer/MessageBox.vue`) is a `textarea` with a send button that is disabled when the box is empty or over 4,000 characters. Until now, pressing Enter added a line break.

## Decisions

- **D1 (12/11/2026, owner):** Enter sends, and a modifier plus Enter adds a new line. The owner asked for "something like Cmd+Enter". Shift+Enter is accepted as well, since most chat tools use it, and Ctrl and Option are accepted too so that no Enter with a modifier sends by accident.
- **D2:** Enter never adds a line break, even when the box can't send (empty, or over the limit). A key that sometimes sends and sometimes adds a line would be surprising. When the box is over the limit, the limit message is already showing.
- **D3:** Enter while an input method is composing (`isComposing`, or `keyCode` 229 for browsers that report it that way) is left to the input method, which uses it to commit the text.
- **D4:** a browser adds the line break itself for Shift+Enter, but not for Cmd, Ctrl or Option with Enter. The box inserts the break for those three with `setRangeText` at the caret and fires an `input` event, so `v-model` and the counter follow.
- **D5:** the key decision is a pure function, `messageKey(event)`, returning `send`, `newline` or `default`. It is unit-tested, so the composing case is covered without driving an input method in a browser.

## Risks / Trade-offs

- Someone who expects Enter to add a line break will send a half-written message. The hint names the keys, and nothing else on the page changes.
