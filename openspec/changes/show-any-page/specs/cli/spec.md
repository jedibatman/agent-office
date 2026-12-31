## ADDED Requirements

### Requirement: Show Command
`agent-office show <page>` SHALL print any page as JSON lines, whichever session owns it, and SHALL need no session id: first the page (`id`, `page_type`, `title`, `version`, `state`, `last_submit`, times, and the owning session's `id`, `folder` and `host`), then its data, then each kept answer and each reply in time order. Every line SHALL name its `kind`. `last_submit` SHALL be the id of the newest kept person-made `answer`, or null.

#### Scenario: Another session's page (`show_prints_another_sessions_page`)
- **WHEN** session A's page has a status, a result, a taken Submit, a held comment and a reply to it, and `show` runs with session B's id in the environment, then with none
- **THEN** both print the page line with A's id, folder and host, the state and the Submit's id as `last_submit`, then the data as published, then the Submit, the comment and the reply with their content, and no client id or claim token

#### Scenario: Every status (`show_prints_answers_in_every_status`)
- **WHEN** a page has one answer each Held, Claimed, Taken and SetAside
- **THEN** all four are printed with their status and content

#### Scenario: Never answered (`show_of_an_unanswered_page_has_no_last_submit`)
- **WHEN** `show` runs on a page with only a person's comment and an agent-made `answer`
- **THEN** `last_submit` is null

### Requirement: Show Changes Nothing
`show` SHALL NOT claim, take or move an answer, and SHALL send no event. An answer it printed SHALL still be delivered to the session that owns the page.

#### Scenario: Still delivered (`show_leaves_held_answers_held`)
- **WHEN** session B shows a page of session A that has a held answer, and A then runs `take`
- **THEN** the answer was still Held, no event was sent by the read, and A gets it

### Requirement: Show Command Exit Codes
`show` SHALL exit 2 before any request for a missing page id or one outside `[a-z0-9-]{1,64}`, 3 with `not_found` on stderr for an unknown page, 4 when the service is unreachable, and 1 on a 5xx reply.

#### Scenario: Refusals (`show_exit_codes`)
- **WHEN** `show` runs with no page id, with `Bad Id`, and with an unknown page
- **THEN** the first two exit 2 and send nothing, and the third exits 3 with `not_found`
