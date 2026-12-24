## ADDED Requirements

### Requirement: Edited Tag on a Draft
While a draft's text is your edit rather than the agent's text, its card SHALL show an outlined tag reading "Edited" right after its target tag, whether the draft is shown as text or in its box or its Earlier Edits tab is open, and whether or not the edit was sent. A draft whose text is the agent's SHALL show none, earlier edits or not.

#### Scenario: Edit, reset and restore (`edited_tag_shows_while_the_text_is_yours`)
- **WHEN** you type in a draft, show it as text, reload, and reset it to the agent's text; then edit it again, the agent rewrites it, you type once more, open Earlier Edits, restore the edit, and submit
- **THEN** the tag is there from the first key, through the reload, until the reset; it goes with the rewrite, is back beside the Changed mark while you type, with the list open and on the restore, and stays on the read-only form
