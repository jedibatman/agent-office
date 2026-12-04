# Spec Delta: Answers

## MODIFIED Requirements

### Requirement: Messages and Comments
A `Message` SHALL carry `{text}` of at most 4,000 characters. A `Comment` SHALL carry `{text}` of at most 4,000 characters and an anchor `{start, end, quote}`. `quote` is the exact text you selected, at most 500 characters, and is the anchor the agent relies on. `start` and `end` are offsets in UTF-16 code units into the report's text as the UI draws it; they are hints, and the service checks only that `start <= end` (M2 decisions page, 12/3/2026).

#### Scenario: Message over 4,000 characters (`message_over_4000_chars_rejected`)
- **WHEN** a message longer than 4,000 characters is submitted
- **THEN** it is refused and nothing is stored

#### Scenario: Comment quote over 500 characters (`comment_quote_over_500_chars_rejected`)
- **WHEN** a comment's anchor quote is longer than 500 characters
- **THEN** it is refused and nothing is stored

#### Scenario: Offsets are not checked against the report (`comment_offsets_beyond_report_are_accepted`)
- **WHEN** a comment's anchor has `start <= end` but offsets past the end of the report's text
- **THEN** it is accepted, while one with `start > end` is refused

### Requirement: Client-Id Dedupe
A submit whose `(page, client_id)` already exists with identical kind, version, data and anchor, and who made it (person or agent), SHALL return the existing answer id. If any of those differ, it SHALL fail with `ClientIdReused`.

#### Scenario: Different payload under a used client id (`resubmit_different_payload_is_client_id_reused`)
- **WHEN** a submit reuses a client id for that page with different data
- **THEN** it fails with `ClientIdReused`

#### Scenario: Same client id from the other channel (`same_client_id_from_other_channel_is_client_id_reused`)
- **WHEN** a submit reuses a client id for that page with the same payload, but one is person-made (browser) and the other agent-made (socket)
- **THEN** it fails with `ClientIdReused`, and an identical resubmit from the same channel still returns the existing id
