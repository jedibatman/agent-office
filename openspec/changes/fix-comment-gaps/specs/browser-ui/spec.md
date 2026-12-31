## ADDED Requirements

### Requirement: Cancel Brings the Selection Back
Cancel, and Escape with focus in the compose box, SHALL select the words again and show the control for them, however Comment was pressed, if the quote is where it was selected on the version shown and nothing newer is selected. A box opened from an item's icon has no selection to bring back. One more Escape SHALL close the control. After a click on Comment, focus SHALL be where it was before the click.

#### Scenario: After a click (`cancel_after_a_click_brings_the_selection_back`)
- **WHEN** you select a sentence, click Comment, type, and press Cancel or Escape, with focus on the page or on Message before the click
- **THEN** the sentence is selected and the control is back in its place, focus is where it was, and one more Escape closes the control; and after Send neither comes back

## MODIFIED Requirements

### Requirement: Keyboard Comment Returns to the Text
After Comment is pressed from the keyboard, closing the box with focus still in it and nothing newer selected in the report SHALL return to the text: Cancel and Escape SHALL bring back the selection and the control as "Cancel Brings the Selection Back" says, with focus on Comment; Sending, or a moved quote, SHALL leave a collapsed selection at the quote's end, with focus in the sheet if the thread opens there. Otherwise the selection, the control and focus SHALL be left alone.

#### Scenario: Caret after a keyboard send (`keyboard_comment_leaves_the_caret_at_the_quote_end`)
- **WHEN** you select a sentence, Tab to Comment, press Enter, type, and press Enter
- **THEN** the comment is sent, no control shows, and the selection is collapsed at the quote's end

#### Scenario: A newer selection stays (`keyboard_comment_leaves_a_newer_selection`)
- **WHEN** you Tab to Comment, press Enter and type; then select other text in the report with the mouse, and press Escape
- **THEN** the box is gone, and the new selection, its control and focus are as they were

#### Scenario: Limits (`compose_box_refuses_blank_and_overlong_text`)
- **WHEN** the box holds only spaces, then 4,001 characters
- **THEN** Send is disabled both times, Enter sends nothing, and the counter is marked over the limit the second time

### Requirement: Compose Box Keys and Sending
In the compose, reply and message boxes, Enter SHALL send, unless held since before the box had focus; Enter with any modifier SHALL add a line break, and an input method's Enter SHALL be left to it. Send SHALL be disabled for blank text or over 4,000 characters. Sending SHALL hand the comment to the outbox, close the box and show its thread. Cancel and Escape SHALL close it unsent, bring back the selection and the control ("Cancel Brings the Selection Back"), and return focus to where it was before Comment was pressed, or to Comment when that was the control's own button.

#### Scenario: Cancel (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** you open the box, type, and press Cancel; then open it again, type, and press Escape; then select again, Tab to Comment, press Enter, type, and press Escape twice
- **THEN** nothing is sent any time and the box is gone; from the keyboard the first Escape brings back the selection and the control with focus on Comment, and the second closes the control

#### Scenario: Enter held down on Dismiss (`held_enter_on_dismiss_sends_no_message`)
- **WHEN** a message is half-written, and you press Enter on a refused comment's Dismiss and keep it held down
- **THEN** the comment is gone, focus is on the message box and the message is still there, unsent, until you press Enter again

#### Scenario: Enter held down on another icon (`held_enter_on_another_icon_sends_nothing`)
- **WHEN** a comment is half-written in the compose box, and you press Enter on another item's icon and keep it held down
- **THEN** the box is on that item with its text, and nothing is sent until you press Enter again

#### Scenario: Enter held down on Reply (`held_enter_on_reply_sends_no_kept_reply`)
- **WHEN** a thread has a kept, half-written reply, and you press Enter on Reply in its hover card and keep it held down
- **THEN** the thread is pinned with the reply in its box, and nothing is sent until you press Enter again

### Requirement: Comments Index
When a page has comments, Answers and Messages SHALL begin with a list headed "Comments" and the count, then the message rows under "Messages". Each comment SHALL be one row: its quote and its text, one line each, its state in words with its icon (the accent dot when a reply is unseen), and Show, which scrolls the highlight into view, sideways too in a table or code that scrolls, and pins its card with focus inside. Comments still in the outbox SHALL be listed too. Without comments the section SHALL be drawn as before.

#### Scenario: Index rows (`comments_index_lists_every_comment`)
- **WHEN** a report has two comments on the version shown, one replied and one taken, one comment on version 1, and a message
- **THEN** the section shows "Comments (3)" with each row's quote, text and state, and under "Messages" the message alone; a comment on an options page is listed the same way

#### Scenario: Show (`index_show_pins_the_thread_at_its_highlight`)
- **WHEN** you scroll to the index and press Show on a comment whose highlight is out of view
- **THEN** the highlight is in view, its card is pinned, and focus is in the card

#### Scenario: A refused comment (`refused_comment_shows_in_the_index_until_dismissed`)
- **WHEN** a comment is refused with `version_gone`
- **THEN** no highlight is painted for it, its index row says "Not Sent (version_gone)" with Dismiss, and pressing Dismiss removes the row

#### Scenario: Words past the edge (`show_scrolls_sideways_to_the_words`)
- **WHEN** a comment is on the end of a long line of code, and another on the last column of a wide table, and you press Show on each row
- **THEN** the code, then the table, has scrolled sideways until the words show, and the page itself hasn't
