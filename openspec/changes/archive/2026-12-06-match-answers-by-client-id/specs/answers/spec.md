## MODIFIED Requirements

### Requirement: Answers for a Page
The store SHALL list every answer of a page with its kind, version, data, anchor, time made, whether a person made it, its client id, and its status (and set-aside reason), never its claim token.

#### Scenario: Every status shown (`answers_for_page_lists_every_status`)
- **WHEN** a page has Held, Claimed, Taken and SetAside answers, each submitted with its own client id
- **THEN** all four are listed with their statuses and client ids, and no claim token
