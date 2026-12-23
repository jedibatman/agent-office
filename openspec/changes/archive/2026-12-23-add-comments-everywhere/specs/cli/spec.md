## MODIFIED Requirements

### Requirement: Answer Command
`agent-office answer <page> --version N [--kind answer|message|comment] --data <file|-> [--anchor <file|->] [--client-id X]` SHALL submit and print `{"id"}`. `--anchor` SHALL be passed through as the comment's anchor (see answers, "Messages and Comments"); `--data -` with `--anchor -` SHALL be a usage error (exit 2). `--client-id` SHALL default to a generated ULID. Answers made this way SHALL never be person-made.

#### Scenario: CLI answers are not person-made (`answer_prints_id_and_is_not_person_made`)
- **WHEN** an agent submits with `agent-office answer`
- **THEN** it prints the answer id and the stored answer is not person-made

#### Scenario: Comment with an anchor (`answer_comment_with_anchor`)
- **WHEN** an agent submits `--kind comment` with `--anchor` to a report page, and one whose anchor names an option to an options page
- **THEN** each stored answer is a comment whose anchor matches, and `take` prints it with that anchor

### Requirement: Thread Command
`agent-office thread <page> <answer-id> [--session S]` SHALL print the thread one JSON line per entry, in thread order: `{"id", "kind", "by_person", "made_ms", "text"}`, plus `to` on a reply, `anchor` on a comment and `ask` on an Ask. It SHALL change nothing. It SHALL exit 2 before any request for a page id outside `[a-z0-9-]{1,64}`, a missing answer id, or no session id; a refusal exits 3 with `{code, detail}` on stderr, an unreachable service 4, a 5xx 1.

#### Scenario: Read a thread back (`thread_prints_entries_in_order`)
- **WHEN** a message has a reply, a held reply-back and a second reply, and the owning session runs `agent-office thread` with the reply-back's id
- **THEN** it prints four lines in order (the message, the reply, the reply-back, the reply), each in that shape, and the reply-back is still Held

#### Scenario: An Ask read back (`thread_prints_ask_on_an_ask`)
- **WHEN** a person asks about an option, and the owning session replies and runs `agent-office thread` with the comment's id
- **THEN** the first line holds the anchor with its item and `"ask":true`, and the reply's line has neither

#### Scenario: A message with no replies yet (`thread_of_unreplied_message_prints_it_alone`)
- **WHEN** the owning session runs `agent-office thread` on a person-made message nobody has replied to
- **THEN** it prints that message as the only line

#### Scenario: Usage errors (`thread_usage_errors_exit_2`)
- **WHEN** `thread` runs with the page id `Bad Id`, without an answer id, and with no session id
- **THEN** each exits 2 and sends nothing

#### Scenario: Refusals (`thread_refusals_exit_3`)
- **WHEN** `thread` names a Submit, runs from a session that doesn't own the page, or names an unknown page
- **THEN** each exits 3 with `invalid_data`, `not_owner` and `not_found` on stderr
