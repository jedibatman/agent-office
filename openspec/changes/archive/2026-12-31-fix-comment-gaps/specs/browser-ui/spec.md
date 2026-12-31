## ADDED Requirements

### Requirement: Cancel Brings the Selection Back
Cancel, and Escape with focus in the compose box, SHALL select the words again and show the control for them, however Comment was pressed, if the quote is where it was selected on the version shown and nothing newer is selected. With nothing else open, one more Escape SHALL close the control. Where focus goes back to a text box, the words SHALL stay unselected. After a click on Comment, focus SHALL be where it was before the click.

#### Scenario: After a click (`cancel_after_a_click_brings_the_selection_back`)
- **WHEN** you select a sentence, click Comment, type, and press Cancel or Escape, with focus on the page or on Message before the click
- **THEN** the sentence is selected and the control is back in its place, focus is where it was, and one more Escape closes the control; and after Send neither comes back

#### Scenario: Focus in a text box (`cancel_gives_a_text_box_its_focus_back_to_type_in`)
- **WHEN** focus is in the message box, with text in it, as you click Comment for selected words, and you press Cancel and type
- **THEN** what you type goes into the message box

### Requirement: Show Scrolls Sideways to the Words
Where a comment's words are in a table or code that scrolls sideways, Show SHALL scroll it until they show, or from their start when they are wider than it. It SHALL move nothing sideways when they show already, and SHALL never scroll the page itself sideways.

#### Scenario: Words past the edge (`show_scrolls_sideways_to_the_words`)
- **WHEN** a comment is on the end of a long line of code, and another on the last column of a wide table, and you press Show on each row
- **THEN** the code, then the table, has scrolled sideways until the words show, and the page itself hasn't
- **AND** a quote of several coloured pieces, of which only the first shows, is scrolled until all of it shows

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
