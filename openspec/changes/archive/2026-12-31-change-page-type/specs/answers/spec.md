# answers Delta

## MODIFIED Requirements

### Requirement: Answers for a Page
The store SHALL list every answer of a page with its kind, version, data, anchor, time made, whether a person made it, its client id, the page type of the version it was made on, and its status (and set-aside reason), never its claim token.

#### Scenario: Every status shown (`answers_for_page_lists_every_status`)
- **WHEN** a page has Held, Claimed, Taken and SetAside answers, each submitted with its own client id
- **THEN** all four are listed with their statuses and client ids, and no claim token

#### Scenario: Types kept (`answers_keep_the_type_they_were_made_on`)
- **WHEN** an options page with an answer becomes a plan, and 11 more versions follow
- **THEN** the answer is still listed as made on an options page

## ADDED Requirements

### Requirement: Answers Are Read as Their Version's Type
An answer, message or comment SHALL be checked as the type of the version it names, not the page's current type.

#### Scenario: Comment sent across a change (`comment_on_the_version_before_a_type_change_is_accepted`)
- **WHEN** a comment on an ask of version 1, a decisions page, arrives after version 2 made it a report
- **THEN** it is stored, on version 1

#### Scenario: Submit sent across a change (`submit_on_the_version_before_a_type_change_is_stale`)
- **WHEN** an `Answer` for version 1 arrives after version 2 changed the page's type
- **THEN** it fails with `StaleVersion{current: 2}` and nothing is stored
