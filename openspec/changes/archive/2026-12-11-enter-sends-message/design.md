## Context

The message box (`web/src/answer/MessageBox.vue`) is a `textarea` with a send button that is disabled when the box is empty or over 4,000 characters. Until now, pressing Enter added a line break.

## Decisions

- **D1 (12/11/2026, owner):** Enter sends, and a modifier plus Enter adds a new line. The owner asked for "something like Cmd+Enter". Shift+Enter is accepted as well, since most chat tools use it, and Ctrl and Option are accepted too so that no Enter with a modifier sends by accident.
- **D2:** Enter never adds a line break, even when the box can't send (empty, or over the limit). A key that sometimes sends and sometimes adds a line would be surprising. When the box is over the limit, the limit message is already showing.
- **D3:** Enter while an input method is composing (`isComposing`, or `keyCode` 229 for browsers that report it that way) is left to the input method, which uses it to commit the text.
- **D4:** a browser adds the line break itself only for Shift+Enter, and for no other modifier, Shift mixed with another included. So the box adds the break itself for every Enter with a modifier, with `execCommand('insertText')`. That goes through the browser's own editing, so Undo takes it back and the `input` event keeps `v-model` and the counter in step. The browser doesn't scroll to a caret moved this way, so a new line at the end of the text scrolls the box to its bottom; a new line added mid-text scrolls into view with the next key. `setRangeText` plus an `input` event is the fallback if `execCommand` ever refuses. Found in review: an earlier version used `setRangeText` alone, which broke Undo, and it left Shift mixed with another modifier to the browser, which then did nothing.
- **D5:** the key decision is a pure function, `messageKey(event)`, returning `send`, `newline` or `default`. It is unit-tested, so the composing case is covered without driving an input method in a browser.

## Risks / Trade-offs

- A new line added with a modifier in the middle of a long text can leave the caret below the box's visible lines until the next key is typed. Typing at the end, the usual case, scrolls.

- Someone who expects Enter to add a line break will send a half-written message. The hint names the keys, and nothing else on the page changes.

## Hands-On Check

Run 12/11/2026 on release v0.1.0-pre.678 (built from main at 042abe6, installed with the owner's yes after a database backup; no migration, the schema stayed at 8), in the owner's own browser on a test page, deleted afterwards. What was seen:

- **Enter sends:** a one-line message, "a line", arrived as one line.
- **New line, then Enter:** a second message arrived as two lines, "a line" and "with another", which means a modifier added the break and Enter sent it.
- **One more send:** a third one-line message, "okay we are done here", arrived the same way, and ended the check.
- **Not reported one by one:** the hint, Undo after a new line, and Enter in an empty box. The e2e tests cover these: `message_hint_names_the_keys`, `modified_enter_adds_a_new_line` and `enter_sends_the_message`.
