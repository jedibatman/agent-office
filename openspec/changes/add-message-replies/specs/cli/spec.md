## ADDED Requirements

### Requirement: Reply Command
`agent-office reply <page> --to <answer-id> --text <file|-> [--client-id X] [--session S]` SHALL send the session's reply and print `{"id", "thread"}`. The session comes from Context Discovery. `--text` is plain UTF-8 text read from a file or stdin, sent with trailing line breaks removed. `--client-id` SHALL default to a generated ULID; repeating it repeats the reply.

#### Scenario: Reply prints its id and thread (`reply_prints_id_and_thread`)
- **WHEN** the owning session runs `agent-office reply` with a message's id and text on stdin, then runs it again with the same `--client-id`
- **THEN** both print the same `{"id", "thread"}` with the message's id as `thread`, and one reply is stored without the trailing line break

### Requirement: Reply Command Exit Codes
`reply` SHALL exit 2 before any request for a page id outside `[a-z0-9-]{1,64}`, a missing `--to` or `--text`, unreadable or non-UTF-8 text, or no session id; 3 with `{code, detail}` on stderr when the service refuses (`not_found`, `not_owner`, `invalid_data`, `too_large`, `client_id_reused`); 4 when the service is unreachable; and 1 on a 5xx reply.

#### Scenario: Usage errors (`reply_usage_errors_exit_2`)
- **WHEN** `reply` runs with the page id `Bad Id`, without `--to`, with a `--text` file holding invalid UTF-8, and with no session id
- **THEN** each exits 2 and sends nothing

#### Scenario: Refusals (`reply_refusals_exit_3`)
- **WHEN** `reply` targets a Submit, sends blank text, or runs from a session that doesn't own the page
- **THEN** each exits 3 with `invalid_data`, `invalid_data` and `not_owner` on stderr

### Requirement: Take Shows a Reply-Back's Thread
A reply-back message SHALL reach the agent through `take` like any message, its line unchanged in shape, with its `data` holding `text` and `thread`, so the agent can tie it to the thread's first message.

#### Scenario: Thread in the take line (`take_prints_reply_back_with_its_thread`)
- **WHEN** a person sends a reply-back in a thread and `take` runs
- **THEN** its line holds exactly `id`, `page`, `version`, `kind`, `data`, `anchor`, `made_ms` and `by_person`, with `kind: "message"` and `data` `{text, thread}`

#### Scenario: Wait ignores replies (`wait_ignores_reply_events`)
- **WHEN** `agent-office wait` is waiting for a session and that session replies on one of its pages
- **THEN** `wait` keeps waiting, and returns only when an answer is held for it
