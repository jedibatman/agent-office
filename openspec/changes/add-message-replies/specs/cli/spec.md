## ADDED Requirements

### Requirement: Reply Command
`agent-office reply <page> --to <answer-id> --text <file|-> [--client-id X] [--session S]` SHALL send the session's reply and print `{"id", "thread"}`. The session comes from Context Discovery. `--text` is plain UTF-8 text read from a file or stdin; every `\n` and `\r` at its end is removed, and nothing else (leading text, inner line breaks and trailing spaces before them are kept). `--client-id` SHALL default to a generated ULID; repeating it repeats the reply.

#### Scenario: Reply prints its id and thread (`reply_prints_id_and_thread`)
- **WHEN** the owning session runs `agent-office reply` with a message's id and `"line one\nline two \r\n\n"` on stdin, then runs it again with the same `--client-id`
- **THEN** both print the same `{"id", "thread"}` with the message's id as `thread`, and one reply is stored with the text `"line one\nline two "`

### Requirement: Reply Command Exit Codes
`reply` SHALL exit 2 before any request for a page id outside `[a-z0-9-]{1,64}`, a missing `--to` or `--text`, a `--text` file that can't be read, non-UTF-8 text, or no session id; 3 with `{code, detail}` on stderr when the service refuses (`not_found`, `not_owner`, `invalid_data`, `too_large`, `client_id_reused`); 4 when the service is unreachable; and 1 on a 5xx reply.

#### Scenario: Usage errors (`reply_usage_errors_exit_2`)
- **WHEN** `reply` runs with the page id `Bad Id`, without `--to`, without `--text`, with a `--text` file that doesn't exist, with a `--text` file holding invalid UTF-8, and with no session id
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

### Requirement: Thread Command
`agent-office thread <page> <answer-id> [--session S]` SHALL print the thread one JSON line per entry, in thread order: `{"id", "kind", "by_person", "made_ms", "text"}`, plus `to` on a reply and `anchor` on a comment. It SHALL change nothing. It SHALL exit 2 before any request for a page id outside `[a-z0-9-]{1,64}`, a missing answer id, or no session id; a refusal exits 3 with `{code, detail}` on stderr, an unreachable service 4, a 5xx 1.

#### Scenario: Read a thread back (`thread_prints_entries_in_order`)
- **WHEN** a message has a reply, a held reply-back and a second reply, and the owning session runs `agent-office thread` with the reply-back's id
- **THEN** it prints four lines in order (the message, the reply, the reply-back, the reply), each in that shape, and the reply-back is still Held

#### Scenario: A message with no replies yet (`thread_of_unreplied_message_prints_it_alone`)
- **WHEN** the owning session runs `agent-office thread` on a person-made message nobody has replied to
- **THEN** it prints that message as the only line

#### Scenario: Usage errors (`thread_usage_errors_exit_2`)
- **WHEN** `thread` runs with the page id `Bad Id`, without an answer id, and with no session id
- **THEN** each exits 2 and sends nothing

#### Scenario: Refusals (`thread_refusals_exit_3`)
- **WHEN** `thread` names a Submit, runs from a session that doesn't own the page, or names an unknown page
- **THEN** each exits 3 with `invalid_data`, `not_owner` and `not_found` on stderr
