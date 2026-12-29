## MODIFIED Requirements

### Requirement: Answers Command
`agent-office answers` SHALL print `{"count", "pages", "rewriting"}` for the session: the held count, the ids of the pages with held answers, and the ids of its pages being rewritten.

#### Scenario: Held answers listed (`answers_lists_held_pages`)
- **WHEN** a session has held answers on two pages
- **THEN** `answers` prints the held count and both page ids

#### Scenario: A page being rewritten (`answers_lists_pages_being_rewritten`)
- **WHEN** a session has a page with `rewriting: true` and no held answers
- **THEN** `answers` prints a count of 0 and lists that page under `rewriting`
