## ADDED Requirements

### Requirement: Page Read Lists Replies
`GET /api/pages/{id}` SHALL also return `replies`: every reply on the page in the order stored, each `{id, to, thread, text, made_ms}`, read in the same store call as the page and its answers. A reply SHALL never carry its client id or the replying session's id.

#### Scenario: Replies listed (`api_page_lists_replies`)
- **WHEN** a page has a message with two agent replies, sent with client ids `r1` and `r2`
- **THEN** `replies` lists both in order with their `id`, `to`, `thread`, `text` and `made_ms`, the reply holds neither `r1` nor `r2` nor the replying session's id, and a page with no replies has `replies: []`

### Requirement: Browser Reply-Backs
A message the browser sends with `data.thread` SHALL be stored as a person-made reply-back under the `answers` rules, through the same `POST /api/pages/{id}/answers` route, with no new route.

#### Scenario: Reply-back from the browser (`api_reply_back_message_is_person_made`)
- **WHEN** the browser sends a message whose `thread` names a message with an agent reply, and then one naming a message with none
- **THEN** the first is stored Held and person-made and `take` prints it with its `thread`, and the second gets 422 with detail `invalid_data: thread`
