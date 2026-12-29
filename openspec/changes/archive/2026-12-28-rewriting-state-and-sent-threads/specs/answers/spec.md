## ADDED Requirements

### Requirement: No Submit While a Page Is Rewritten
While a page's state has `rewriting: true`, an `Answer`, person-made or not, SHALL fail with `PageRewriting` and store nothing. The check SHALL come after the client-id dedupe, the size limits and the version. A `Message` or `Comment` SHALL be accepted as on any page.

#### Scenario: In order (`submit_while_rewriting_is_refused_in_order`)
- **WHEN** a page being rewritten gets a new Submit, an identical resend of one stored before, and one for an older version
- **THEN** the first fails with `PageRewriting`, the second returns the stored id, and the third fails with `StaleVersion`

#### Scenario: Still talking (`comments_and_messages_pass_while_rewriting`)
- **WHEN** a person sends a comment and a message on a page being rewritten
- **THEN** both are stored

## MODIFIED Requirements

### Requirement: Held Summary
The service SHALL report, per session, the held count together with the ids of the pages that have Held answers, and the ids of the session's pages whose state has `rewriting: true`, closed or not.

#### Scenario: Pages with held answers (`held_summary_lists_pages_with_held_answers`)
- **WHEN** a session has Held answers on two pages and only Taken answers on a third
- **THEN** the summary's count covers the Held answers and its pages are the first two

#### Scenario: Pages being rewritten (`held_summary_lists_pages_being_rewritten`)
- **WHEN** a session has pages being rewritten and no Held answers, and one is then dropped and one published again
- **THEN** all are listed, by id, and then only those still being rewritten, and never another session's

### Requirement: Waiting on You
Waiting on You SHALL list pages of type options, decisions, plan, draft or blocks whose state is neither closed nor `rewriting` and whose current version has no person-made `Answer`-kind answer that is Held, Claimed or Taken. Messages, comments, agent-made answers and set-aside answers SHALL NOT count (set-aside: owner decision 12/3/2026).

#### Scenario: What counts (`waiting_on_you_ignores_messages_closed_pages_and_nonquestion_types`)
- **WHEN** pages exist that are closed, are checks, work or report, have only messages, or have only agent-made answers
- **THEN** closed pages and non-question types are not listed, and pages with only messages or agent-made answers are still listed

#### Scenario: Set-aside answers don't count (`set_aside_answer_keeps_page_waiting`)
- **WHEN** a page's only person-made `Answer` has been set aside
- **THEN** the page is still listed, while a Held, Claimed or Taken person-made answer takes it off

#### Scenario: Block pages wait (`waiting_on_you_lists_block_pages`)
- **WHEN** an open blocks page has no answer, and then gets a person-made answer
- **THEN** it is listed, and then it is not

#### Scenario: Being rewritten (`page_being_rewritten_is_not_waiting`)
- **WHEN** the agent sets `rewriting: true` on a waiting page, then sets it to `null`; and sets it again, then publishes the next version
- **THEN** the page leaves the list and comes back each time

### Requirement: Submit Rule Order
Submit SHALL check, in order: (1) client-id dedupe, (2) size limits, (3) version, (4) for an `Answer`, that the page isn't being rewritten, (5) payload shape; then (6) the service sets `made_ms`. The time an answer was made SHALL always be set by the service, never the caller.

#### Scenario: Dedupe is checked before staleness (`resubmit_identical_returns_same_id_even_after_republish`)
- **WHEN** an identical answer with the same client id is resubmitted after the page has moved to a new version
- **THEN** the existing answer id is returned rather than `StaleVersion`
