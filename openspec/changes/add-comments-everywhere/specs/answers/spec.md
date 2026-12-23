## ADDED Requirements

### Requirement: Comment Items and Parts
A comment's anchor MAY name `item`, and with it `part`, from the table in `docs/architecture/flows.md`: the item is of a kind its page type has, is in the version named, and has the part. `part`, `start` and `end` SHALL be all present or all absent; absent, the comment is on the whole item. Without `item`, an anchor SHALL be accepted on a report only, with `start` and `end`. An item's quote SHALL NOT be blank. A failure SHALL name the field, as `anchor.item`.

#### Scenario: Every type takes its items (`comment_items_match_the_shared_cases`)
- **WHEN** each item and part of every page in `crates/ao-core/tests/fixtures/comment_items.json` is commented on, and then each of its refused anchors is sent
- **THEN** each of the first is stored as sent, and each refused one fails with `InvalidData` at the path the fixture gives, storing nothing

#### Scenario: Checked against its own version (`comment_item_is_checked_in_the_version_named`)
- **WHEN** version 2 of an options page drops an option, and a comment on that option names version 1, then version 2
- **THEN** the first is stored and the second fails with `InvalidData{path:"anchor.item"}`

#### Scenario: Whole item or words (`comment_part_and_offsets_come_together`)
- **WHEN** an anchor on an option carries `part` without offsets, offsets without `part`, and neither
- **THEN** the first two fail and the third is stored

### Requirement: Comments on Live Text
An anchor's `item` MAY be a step on a checks page, or the result on a question page. These live in state, which changes within a version, so the service SHALL check only the page type, that a step id is 1 to 200 characters, and the part's name, and SHALL NOT refuse one that state doesn't hold now.

#### Scenario: A step that has gone (`comment_on_a_step_not_in_state_is_accepted`)
- **WHEN** a comment names a step that a patch has just removed, and another names a step on an options page
- **THEN** the first is stored and the second fails with `InvalidData{path:"anchor.item"}`

### Requirement: A Comment's Code Line
An anchor on a code block's `source` or a diff block's `patch` MAY carry `code`: `{file?, side?, line, last?}`, where `side` is `old` or `new` and needs `file`, `line` is at least 1 and `last` is greater than `line`. `code` anywhere else, or of another form, SHALL fail with `InvalidData{path:"anchor.code"}`. The service SHALL NOT check it against the code.

#### Scenario: Where code is allowed (`comment_code_line_only_on_code`)
- **WHEN** `code` with a line is sent on a code block, with a file and side on a diff block, on an option, with line 0, with a side and no file, and with `last` equal to `line`
- **THEN** the first two are stored and the rest fail with `InvalidData{path:"anchor.code"}`

### Requirement: Asks
A comment's data MAY carry `ask: true`, meaning you want an answer and nothing changed because of it. Any other value of `ask`, `null` and `false` included, and `ask` on a message or an answer, SHALL be refused with `InvalidData`. `take` and the hooks SHALL deliver `ask` with the comment.

#### Scenario: Ask is delivered (`ask_is_stored_and_delivered`)
- **WHEN** a person sends a comment with `ask: true`, and one without
- **THEN** `take` prints `"ask":true` in the first one's data and no `ask` in the second's

#### Scenario: Other values refused (`ask_accepts_only_true`)
- **WHEN** comments carry `ask` as `false`, `null` and `"yes"`, and a message carries `ask: true`
- **THEN** each fails with `InvalidData{path:"ask"}` and nothing is stored

### Requirement: Kinds Each Page Type Takes
An `Answer`-kind submit to a checks, work or report page SHALL be refused with `InvalidData{path:"kind"}`; options, decisions, plan, draft and blocks pages take it. A `Comment` and a `Message` SHALL be accepted on any page type.

#### Scenario: Answer to a checks page (`answer_kind_to_checks_page_is_refused`)
- **WHEN** an `Answer`-kind submit targets a checks page
- **THEN** it fails with `InvalidData{path:"kind"}`

#### Scenario: Comments on every type (`comment_kind_accepted_on_every_page_type`)
- **WHEN** a comment on the summary is sent to a page of each type
- **THEN** each is accepted, and one with no `item` is accepted on the report and refused elsewhere with `InvalidData{path:"anchor.item"}`

#### Scenario: Answer on a blocks page (`answer_kind_accepted_on_block_pages`)
- **WHEN** an `Answer`-kind submit with a valid blocks payload targets a blocks page
- **THEN** it is accepted

## MODIFIED Requirements

### Requirement: Claim Order and Session Scope
A claim SHALL return at most the requested number of Held answers for pages the session owns, in delivery order (`seq`), except when a run is opened (unattended-reopen, "Submits and Asks Are Claimed First").

#### Scenario: Claims come back in delivery order (`claim_orders_by_seq`)
- **WHEN** several answers are held for one session and it claims them
- **THEN** they are returned in the order they were submitted

### Requirement: Messages and Comments
A `Message` SHALL carry `{text, thread?}` of at most 4,000 characters. A `Comment` SHALL carry `{text, ask?}`, `text` of at most 4,000 characters, and an anchor `{item?, part?, start?, end?, quote, code?}`. `quote` is the exact text you selected, or a whole item's name, at most 500 characters. `start` and `end` are offsets in UTF-16 code units into the part's text (or the report's) as the UI draws it; they are hints, and the service checks only that `start <= end`.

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
Except for comments and threads ("Threads Kept While the Page Lives"), Taken and SetAside answers SHALL be kept for 7 days, then pruned; pruning SHALL run hourly and never remove Held or Claimed answers. Pruning old page versions SHALL never delete answers. A Taken, person-made `Answer` to its page's current version SHALL be kept past 7 days, because it keeps the page off Waiting on You; it SHALL be pruned once a newer version is published (decided 12/3/2026).

#### Scenario: Only old finished answers go (`prune_removes_only_old_taken_and_set_aside`)
- **WHEN** prune runs with Taken and SetAside unthreaded messages older and newer than 7 days, plus Held and Claimed answers
- **THEN** only the Taken and SetAside messages older than 7 days are removed

#### Scenario: The answer Waiting on You needs is kept (`prune_keeps_answer_that_keeps_page_off_waiting_on_you`)
- **WHEN** prune runs and the only person-made `Answer` to a page's current version is Taken and older than 7 days
- **THEN** it is kept and the page stays off Waiting on You; after a newer version is published, the next prune removes it

### Requirement: Threads Kept While the Page Lives
A comment, a message that starts a thread (has at least one reply), and a message that names a thread, SHALL never be pruned, whatever their status or age; with the replies, they go only when their page is deleted (owner decision, 12/10/2026; for comments, this change). Messages outside any thread keep the 7-day rule.

#### Scenario: Threads outlive the 7 days (`prune_keeps_threads_until_page_delete`)
- **WHEN** prune runs 8 days after a thread's first message, its reply-back and an unthreaded message on the same page were all Taken, and a SetAside comment that starts a thread on a report is as old
- **THEN** the unthreaded message is removed, and the first message, the reply-back, the comment and every reply are kept until their pages are deleted

#### Scenario: Comments nobody replied to (`prune_keeps_unanswered_comments`)
- **WHEN** prune runs 8 days after a comment with no reply was Taken, and another was SetAside
- **THEN** both are kept, and both go when their page is deleted

### Requirement: Reply-Back Messages Name Their Thread
A person-made `Message` MAY carry `thread`: the id of a thread's first entry, in the form the service returns it (upper case), of an answer on the same page that is a person-made message or comment, names no thread itself, and, if it is a message, has at least one reply. Any other `thread` value, a `thread` on an agent-made message, or an explicit `null`, SHALL fail with `InvalidData{path:"thread"}` and store nothing. The check runs with the payload shape (submit rule 4).

#### Scenario: Reply-back stored with its thread (`reply_back_message_names_its_thread`)
- **WHEN** a person sends a message whose `thread` names a message on the same page that has an agent reply
- **THEN** it is stored Held, and `take` returns its data with that `thread`

#### Scenario: Bad thread refused (`reply_back_refused_for_a_bad_thread`)
- **WHEN** a person-made message's `thread` names an unknown id, a lower-case id, an answer on another page, a message with no reply yet, an `answer`-kind answer, an agent-made message, a reply-back message, or is `null`
- **THEN** each fails with `InvalidData{path:"thread"}` and nothing is stored

#### Scenario: A comment needs no reply first (`reply_back_to_an_unanswered_comment`)
- **WHEN** a person's message names a comment on an options page that is still Held and has no reply, and another names one the agent has Taken
- **THEN** both are stored Held with their `thread`, and `take` returns the comment before the message that names it

#### Scenario: Agents can't send reply-backs (`agent_message_cannot_name_a_thread`)
- **WHEN** an agent-made message carries a `thread` that would be valid from a person
- **THEN** it fails with `InvalidData{path:"thread"}` and nothing is stored

### Requirement: Reply Targets
A reply's target SHALL be a person-made `message` or `comment` on the page, of any page type. A target that is unknown, on another page, agent-made, or an `answer`-kind answer SHALL fail with `InvalidData{path:"to"}`. The thread SHALL be the target itself, or, when the target is a reply-back message, the thread it names; threads are one level.

#### Scenario: Reply to a report comment (`reply_to_report_comment_is_allowed`)
- **WHEN** the owning session replies to a person-made comment on a report
- **THEN** the reply is stored with the comment as its thread

#### Scenario: Reply to a comment on any page (`reply_to_comment_on_every_page_type`)
- **WHEN** the owning session replies to a person's comment on the summary of a page of each type
- **THEN** each reply is stored with its comment as its thread

#### Scenario: Reply to a reply-back joins its thread (`reply_to_reply_back_joins_the_thread`)
- **WHEN** the owning session replies to a person-made message whose `thread` names an earlier message
- **THEN** the reply's target is the reply-back and its thread is the earlier message

#### Scenario: Targets refused (`reply_targets_refused`)
- **WHEN** a reply targets a Submit (`answer` kind), an agent-made message, an answer on another page, or an id with no answer
- **THEN** each fails with `InvalidData{path:"to"}` and nothing is stored

## REMOVED Requirements

### Requirement: Kinds Allowed per Page Type
**Reason**: Comments are accepted on every page type, so its scenario that refuses them outside a report no longer holds (12/17/2026 D10).

**Migration**: See "Kinds Each Page Type Takes".
