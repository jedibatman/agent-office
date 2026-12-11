Review tier: T1 (one browser component, no service or storage change).

## 1. Key Handling

- [x] 1.1 `web/src/answer/messageKeys.ts`: `messageKey(e)` returns `send`, `newline` or `default` (D1–D3). Test first in `web/src/answer/messageKeys.test.ts`: `plain_enter_sends`, `modified_enter_is_a_new_line` (Shift, Meta, Ctrl, Alt), `composing_enter_is_left_alone` (`isComposing`, `keyCode` 229), `other_keys_are_left_alone`.
- [x] 1.2 `web/src/answer/MessageBox.vue`: on `keydown`, `send` prevents the default and calls `sendMessage`; `newline` (any modifier) inserts `\n` at the caret with `execCommand('insertText')`, falling back to `setRangeText` plus `input` (D4). The hint (`#message-hint`) sits beside the counter, and the text box's `aria-describedby` lists the chip and the hint. `web/src/app.css` styles the hint. e2e in `web/e2e/status.spec.ts`: `enter_sends_the_message`, `modified_enter_adds_a_new_line`, `modified_enter_at_the_end_keeps_the_caret_in_view`, `message_hint_names_the_keys`, and in `web/e2e/replies.spec.ts` `enter_sends_a_reply_with_the_chip`; `message_box_sends_message_answer` still passes. `thread_controls_work_from_keyboard` (`web/e2e/a11y.spec.ts`) and `reply_back_through_chip_reaches_agent_with_thread` (`web/e2e/replies.spec.ts`) now expect the hint in the box's description, alone once the chip clears.

## 2. Docs

- [x] 2.1 `docs/guide.md` (Message) and `DESIGN.md` (the message box hint) name the keys. `pnpm --dir web design:lint` reports 0 errors.

## 3. Acceptance

- [x] 3.1 `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate enter-sends-message --strict`.

## 4. After Merge

- [x] 4.1 Done 12/11/2026, in part (see Hands-On Check in `design.md`: the hint, Undo and Enter in an empty box were not confirmed one by one): install the release with the owner's yes and check Enter in the owner's browser on a test page; recorded under Hands-On Check in `design.md`.
