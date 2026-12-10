## MODIFIED Requirements

### Requirement: Messages and Comments
A `Message` SHALL carry `{text, thread?}` of at most 4,000 characters. A `Comment` SHALL carry `{text}` of at most 4,000 characters and an anchor `{start, end, quote}`. `quote` is the exact text you selected, at most 500 characters, and is the anchor the agent relies on. `start` and `end` are offsets in UTF-16 code units into the report's text as the UI draws it; they are hints, and the service checks only that `start <= end` (M2 decisions page, 12/3/2026).

#### Scenario: Message over 4,000 characters (`message_over_4000_chars_rejected`)
- **WHEN** a message longer than 4,000 characters is submitted
- **THEN** it is refused and nothing is stored

#### Scenario: Comment quote over 500 characters (`comment_quote_over_500_chars_rejected`)
- **WHEN** a comment's anchor quote is longer than 500 characters
- **THEN** it is refused and nothing is stored

#### Scenario: Offsets are not checked against the report (`comment_offsets_beyond_report_are_accepted`)
- **WHEN** a comment's anchor has `start <= end` but offsets past the end of the report's text
- **THEN** it is accepted, while one with `start > end` is refused

#### Scenario: A comment names no thread (`comment_with_thread_is_refused`)
- **WHEN** a comment's data carries `thread`
- **THEN** it fails with `InvalidData{path:"thread"}` and nothing is stored

### Requirement: Retention
Taken and SetAside answers SHALL be kept for 7 days, then pruned; pruning SHALL run hourly and never remove Held or Claimed answers. Pruning old page versions SHALL never delete answers. A Taken, person-made `Answer` to its page's current version SHALL be kept past 7 days, because it keeps the page off Waiting on You; it SHALL be pruned once a newer version is published (decided 12/3/2026, to preserve the Waiting on You rule). Threads follow "Threads Kept While the Page Lives".

#### Scenario: Only old finished answers go (`prune_removes_only_old_taken_and_set_aside`)
- **WHEN** prune runs with Taken and SetAside answers older and newer than 7 days, plus Held and Claimed answers
- **THEN** only the Taken and SetAside answers older than 7 days are removed

#### Scenario: The answer Waiting on You needs is kept (`prune_keeps_answer_that_keeps_page_off_waiting_on_you`)
- **WHEN** prune runs and the only person-made `Answer` to a page's current version is Taken and older than 7 days
- **THEN** it is kept and the page stays off Waiting on You; after a newer version is published, the next prune removes it

## ADDED Requirements

### Requirement: Threads Kept While the Page Lives
A message or comment that starts a thread (has at least one reply), and a message that names a thread, SHALL never be pruned, whatever their status or age; with the replies, they go only when their page is deleted (owner decision, 12/10/2026). Messages and comments outside any thread keep the 7-day rule.

#### Scenario: Threads outlive the 7 days (`prune_keeps_threads_until_page_delete`)
- **WHEN** prune runs 8 days after a thread's first message, its reply-back and an unthreaded message on the same page were all Taken, and a SetAside comment that starts a thread on a report is as old
- **THEN** the unthreaded message is removed, and the first message, the reply-back, the comment and every reply are kept until their pages are deleted

### Requirement: Reply-Back Messages Name Their Thread
A person-made `Message` MAY carry `thread`: the id of a thread's first entry, in the form the service returns it (upper case), of an answer on the same page that is a person-made message or comment, names no thread itself, and has at least one reply. Any other `thread` value, a `thread` on an agent-made message, or an explicit `null`, SHALL fail with `InvalidData{path:"thread"}` and store nothing. The check runs with the payload shape (submit rule 4).

#### Scenario: Reply-back stored with its thread (`reply_back_message_names_its_thread`)
- **WHEN** a person sends a message whose `thread` names a message on the same page that has an agent reply
- **THEN** it is stored Held, and `take` returns its data with that `thread`

#### Scenario: Bad thread refused (`reply_back_refused_for_a_bad_thread`)
- **WHEN** a person-made message's `thread` names an unknown id, a lower-case id, an answer on another page, a message with no reply yet, an `answer`-kind answer, an agent-made message, a reply-back message, or is `null`
- **THEN** each fails with `InvalidData{path:"thread"}` and nothing is stored

#### Scenario: Agents can't send reply-backs (`agent_message_cannot_name_a_thread`)
- **WHEN** an agent-made message carries a `thread` that would be valid from a person
- **THEN** it fails with `InvalidData{path:"thread"}` and nothing is stored

### Requirement: Agent Replies
The store SHALL let a session reply to one answer on a page it owns with text of 1 to 4,000 characters that is not only white space. A reply SHALL record its page, its target, its thread, the session that wrote it and the time the service stored it, and SHALL be returned with its id and thread. A reply is never an answer: it is never held, claimed or delivered, and never counts for Waiting on You or unattended reopen.

#### Scenario: Reply to a message (`reply_to_message_is_stored_with_its_thread`)
- **WHEN** the owning session replies to a person-made message
- **THEN** the reply is stored with that message as both its target and its thread, and the page's held count and Waiting on You are unchanged

#### Scenario: Text limits (`reply_text_must_be_1_to_4000_chars`)
- **WHEN** a reply has 4,000 characters, 4,001 characters, no characters, or only spaces and line breaks
- **THEN** the first is stored, the second fails with `TooLarge{what:"chars"}`, and the last two fail with `InvalidData{path:"text"}`, storing nothing

### Requirement: Reply Targets
A reply's target SHALL be a person-made `message` on the page, of any page type, or a person-made `comment` on a report page. A target that is unknown, on another page, agent-made, or an `answer`-kind answer SHALL fail with `InvalidData{path:"to"}`. The thread SHALL be the target itself, or, when the target is a reply-back message, the thread it names; threads are one level.

#### Scenario: Reply to a report comment (`reply_to_report_comment_is_allowed`)
- **WHEN** the owning session replies to a person-made comment on a report
- **THEN** the reply is stored with the comment as its thread

#### Scenario: Reply to a reply-back joins its thread (`reply_to_reply_back_joins_the_thread`)
- **WHEN** the owning session replies to a person-made message whose `thread` names an earlier message
- **THEN** the reply's target is the reply-back and its thread is the earlier message

#### Scenario: Targets refused (`reply_targets_refused`)
- **WHEN** a reply targets a Submit (`answer` kind), an agent-made message, an answer on another page, or an id with no answer
- **THEN** each fails with `InvalidData{path:"to"}` and nothing is stored

### Requirement: Who May Reply
A reply to a page with no such id SHALL fail with `NotFound`, and a reply from a session that doesn't own the page SHALL fail with `NotOwner`, each storing nothing. These are checked before the text and the target.

#### Scenario: Another session's page (`reply_by_other_session_is_not_owner`)
- **WHEN** session B replies to a message on a page that session A owns, and a session replies on a page id that doesn't exist
- **THEN** the first fails with `NotOwner` and the second with `NotFound`, and nothing is stored

### Requirement: Reply Dedupe
A reply SHALL carry a client id of 1 to 128 bytes, unique per page among replies. A reply whose `(page, client_id)` already exists with the same session, target and text SHALL return the existing reply's id and thread, before any other check; if any of those differ it SHALL fail with `ClientIdReused`.

#### Scenario: Resend returns the same reply (`reply_resend_returns_same_id`)
- **WHEN** the same reply is sent twice with one client id, and then with that client id and other text
- **THEN** the first two return the same id and thread and one reply is stored, and the third fails with `ClientIdReused`

### Requirement: Replies for a Page
The store SHALL list every reply of a page in the order they were stored, each with its id, target, thread, text and time made, and never its client id.

#### Scenario: Replies listed in order (`replies_for_page_lists_in_order`)
- **WHEN** a page has two threads with replies, one reply aimed at a reply-back
- **THEN** all replies are listed in the order stored, each with its target and thread, and none carries a client id

### Requirement: Reading a Thread
The store SHALL return, for an answer on a page the session owns, the thread it starts or belongs to: the first entry, then replies and reply-backs in thread order, in the cli "Thread Command" line shape, never with a client id or status. An answer that could start a thread but has none returns itself alone; any other id, an answer on another page included, fails with `InvalidData{path:"answer"}`. Reading changes nothing.

#### Scenario: Thread read in order (`read_thread_returns_entries_in_order`)
- **WHEN** a thread has a first message, two replies and a reply-back, and the owner reads it by the first message's id and by the reply-back's id
- **THEN** both return the same four entries in thread order, and no answer's status changes

#### Scenario: Ids that have no thread (`read_thread_refuses_other_ids`)
- **WHEN** a thread is read by a Submit's id, an agent-made message's id, an id with no answer, or the id of a person-made message on another page
- **THEN** each fails with `InvalidData{path:"answer"}`
