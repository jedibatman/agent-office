## ADDED Requirements

### Requirement: Enter Sends From the Message Box
In a page's message box, Enter with no modifier SHALL do what the send button does and SHALL never add a line break. Enter with Shift, Cmd, Ctrl or Option SHALL add a line break at the caret and send nothing. Enter while an input method is composing SHALL be left to the input method. A hint beside the counter SHALL say Enter sends and Shift or Cmd with Enter adds a new line, and SHALL describe the text box.

#### Scenario: Enter sends (`enter_sends_the_message`)
- **WHEN** you type a message and press Enter, then press Enter in the empty box
- **THEN** the message is sent once, with no line break in its text, and the box is empty with no line break in it

#### Scenario: Enter with a modifier adds a line (`modified_enter_adds_a_new_line`)
- **WHEN** you type "one", press Shift+Enter, type "two", press Meta+Enter (Control+Enter in the test's other run), type "three", press Shift with that modifier and Enter, then Undo, then press Enter
- **THEN** nothing is sent until the last Enter, the Shift press added a line that Undo took back, and the message sent reads "one", "two" and "three" on three lines

#### Scenario: Enter sends a reply (`enter_sends_a_reply_with_the_chip`)
- **WHEN** a Replying To chip is set and you type and press Enter
- **THEN** the message is sent with that thread and the chip clears

#### Scenario: The hint names the keys (`message_hint_names_the_keys`)
- **WHEN** a page is open
- **THEN** the hint beside the counter names Enter to send and Shift or Cmd with Enter for a new line, and the text box is described by it
