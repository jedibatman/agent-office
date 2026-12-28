## MODIFIED Requirements

### Requirement: The Run's Note Covers Asks
The fixed note a run writes to stdin SHALL say to answer a comment with `ask` in its thread, with `agent-office reply`, and to change nothing because of it, and to do the same for a comment without `ask` that asks a question; and that only a Submit is a yes to anything consequential, while a message or comment never is and never closes a page that waits for its Submit. So both rules hold in a conversation that has an older copy of the skill.

#### Scenario: Note (`run_note_says_an_ask_changes_nothing`)
- **WHEN** a run starts for an Ask
- **THEN** the note on stdin contains `"ask": true`, `agent-office reply` and `change nothing`

#### Scenario: Only a Submit (`run_note_says_only_a_submit_is_a_yes`)
- **WHEN** a test reads the note
- **THEN** it says that only a Submit is a yes to anything consequential, that a message or comment never is and never closes a page that still waits, and that outside writes wait for the owner even after a Submit

#### Scenario: A question without `ask` (`run_note_covers_a_question_without_ask`)
- **WHEN** a test reads the note
- **THEN** it says to answer a comment that asks a question in its thread and change nothing because of it
