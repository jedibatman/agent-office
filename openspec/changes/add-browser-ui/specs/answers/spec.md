# Spec Delta: Answers

## MODIFIED Requirements

### Requirement: Messages and Comments
A `Message` SHALL carry `{text}` of at most 4,000 characters. A `Comment` SHALL carry `{text}` of at most 4,000 characters and an anchor `{start, end, quote}`. `quote` is the exact text you selected, at most 500 characters, and is the anchor the agent relies on. `start` and `end` are offsets in UTF-16 code units into the report's text as the UI draws it; they are hints, and the service checks only that `start <= end` (decided on the M2 decisions page, pending).

#### Scenario: Message over 4,000 characters (`message_over_4000_chars_rejected`)
- **WHEN** a message longer than 4,000 characters is submitted
- **THEN** it is refused and nothing is stored

#### Scenario: Comment quote over 500 characters (`comment_quote_over_500_chars_rejected`)
- **WHEN** a comment's anchor quote is longer than 500 characters
- **THEN** it is refused and nothing is stored

#### Scenario: Offsets are not checked against the report (`comment_offsets_beyond_report_are_accepted`)
- **WHEN** a comment's anchor has `start <= end` but offsets past the end of the report's text
- **THEN** it is accepted, while one with `start > end` is refused
