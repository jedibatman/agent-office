## ADDED Requirements

### Requirement: Reply Events
Besides the events in "Change Events After Commit", the service SHALL send `ReplyAdded {reply, page, thread, session}` when a reply is stored, only after its transaction commits, with `session` the session that owns the page. A resend that returns an existing reply, and replies removed with a deleted page, SHALL send none.

#### Scenario: A reply sends one event (`reply_emits_reply_added_after_commit`)
- **WHEN** a session replies to a message, sends the same reply again with its client id, and then a reply is refused
- **THEN** subscribers receive exactly one `ReplyAdded` with the reply's id, page, thread and session, after the commit

### Requirement: Who Listens for Replies
An open page view SHALL read its page again on a `ReplyAdded` for that page. The page list, Waiting on You, notifications, toasts, `wait`, the hooks and the reopen runner SHALL NOT act on it.

#### Scenario: The page reads again (`page_reads_again_on_reply_added`)
- **WHEN** a page view and the page list are open and a `ReplyAdded` for that page arrives with a newer `seq`
- **THEN** the page view reads its page once more, and the page list makes no read
