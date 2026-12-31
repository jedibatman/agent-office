# answers Specification

## Purpose

Carries your answers, typed messages and comments back to the asking session: held until claimed, fenced so each is taken exactly once, refused when stale, and never lost when a claimer dies.

## Requirements

### Requirement: Answer Kinds and Payloads
An answer SHALL have a kind: `Answer`, `Message` or `Comment`. An `Answer` payload SHALL match its page type: options `{answers, other?, note?}`, decisions `{decisions{askId: {choice, note?}}}`, plan `{answers, other?, verdict, note?}`, draft `{answers?, other?, drafts{draftId: {verdict, edited, text?, note?}}}`, blocks `{values, other?, note?}`, or fail with `InvalidData{path}`.

#### Scenario: Payload that does not match the type (`rejects_payload_that_does_not_match_type`)
- **WHEN** an `Answer` is submitted to a decisions page with a payload missing `decisions`
- **THEN** the submit fails with `InvalidData` naming the path and nothing is stored

#### Scenario: Plan and draft verdicts are limited (`rejects_verdict_outside_allowed_values`)
- **WHEN** a plan answer's verdict is not `approve` or `changes`, or a draft's verdict is not `approve`, `change` or `skip`
- **THEN** the submit fails with `InvalidData` naming the path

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

### Requirement: Answer Checks Against the Answered Version
An `Answer` SHALL be checked against the version it answers, failing with `InvalidData{path}`: question, ask and draft ids exist in it; a decision's `choice` is one of the ask's (Choices an Ask Offers); `other` text only where the question's `other` isn't false; a `note` on an options page only where the page's `allowNote` isn't false, else `InvalidData{path:"note"}` (owner decision 12/3/2026); non-optional questions answered unless the page sets `allowPartial`.

#### Scenario: Unknown id (`answer_ids_must_exist_in_current_version`)
- **WHEN** an options answer names a question id or option id that is not in the current version
- **THEN** it fails with `InvalidData` naming the path

#### Scenario: Choice not offered (`decision_choice_must_be_listed`)
- **WHEN** a decisions answer gives a `choice` that is not one of the ask's
- **THEN** it fails with `InvalidData` naming the path

#### Scenario: Other text not allowed (`other_refused_when_question_disallows_it`)
- **WHEN** an answer gives `other` text for a question whose `other` is false
- **THEN** it fails with `InvalidData` naming the path

#### Scenario: Note not allowed (`note_refused_when_page_disallows_it`)
- **WHEN** an options answer carries a `note` and the page sets `allowNote` to false
- **THEN** it fails with `InvalidData{path:"note"}` and nothing is stored, while the same answer without a note is accepted

#### Scenario: Required question left out (`unanswered_required_question_refused_unless_allow_partial`)
- **WHEN** an answer leaves out a question that isn't optional, or an ask, on a page without `allowPartial`
- **THEN** it fails with `InvalidData` naming the path, and the same answer is accepted when the page sets `allowPartial`

### Requirement: Answer Data Size Limit
Answer data SHALL be at most 32 KiB; larger data SHALL be refused with `TooLarge`.

#### Scenario: Answer over 32 KiB (`answer_over_32_kib_rejected`)
- **WHEN** an answer with more than 32 KiB of data is submitted
- **THEN** it fails with `TooLarge` and nothing is stored

### Requirement: Submit Rule Order
Submit SHALL check, in order: (1) client-id dedupe, (2) size limits, (3) version, (4) for an `Answer`, that the page isn't being rewritten, (5) payload shape; then (6) the service sets `made_ms`. The time an answer was made SHALL always be set by the service, never the caller.

#### Scenario: Dedupe is checked before staleness (`resubmit_identical_returns_same_id_even_after_republish`)
- **WHEN** an identical answer with the same client id is resubmitted after the page has moved to a new version
- **THEN** the existing answer id is returned rather than `StaleVersion`

### Requirement: Client-Id Dedupe
A submit whose `(page, client_id)` already exists with identical kind, version, data and anchor, and who made it (person or agent), SHALL return the existing answer id. If any of those differ, it SHALL fail with `ClientIdReused`.

#### Scenario: Different payload under a used client id (`resubmit_different_payload_is_client_id_reused`)
- **WHEN** a submit reuses a client id for that page with different data
- **THEN** it fails with `ClientIdReused`

#### Scenario: Same client id from the other channel (`same_client_id_from_other_channel_is_client_id_reused`)
- **WHEN** a submit reuses a client id for that page with the same payload, but one is person-made (browser) and the other agent-made (socket)
- **THEN** it fails with `ClientIdReused`, and an identical resubmit from the same channel still returns the existing id

### Requirement: Stale Answers Are Refused
An `Answer` SHALL match the page's current version or fail with `StaleVersion{current}`. A `Message` or `Comment` SHALL be accepted against any version that still exists and keep that version; if that version has been pruned it SHALL fail with `VersionGone`.

#### Scenario: Answer to an old version (`submit_answer_to_old_version_is_stale`)
- **WHEN** an `Answer` names version 1 of a page now at version 2
- **THEN** it fails with `StaleVersion` carrying the current version 2

#### Scenario: Message to an old version (`message_to_old_version_is_accepted`)
- **WHEN** a `Message` names an older version that still exists
- **THEN** it is accepted and keeps that version

#### Scenario: Message to a pruned version (`message_to_pruned_version_is_version_gone`)
- **WHEN** a `Message` or `Comment` names a version that has been pruned
- **THEN** it fails with `VersionGone`

### Requirement: Answer Lifecycle and Transition Table
Answers SHALL move Held → Claimed → Taken, or to SetAside, exactly as in the transition table in `design.md` (D3). Any operation not listed SHALL fail with `BadTransition`. SetAside SHALL be final.

#### Scenario: Every cell of the table (`transition_table`)
- **WHEN** each operation (claim, renew, ack, release, set_aside, lease expiry) is applied to an answer in each status (Held, Claimed with a matching token, Claimed with a different token, Taken, SetAside)
- **THEN** the outcome matches the table cell exactly

#### Scenario: Ack of a taken answer is idempotent (`transition_table`)
- **WHEN** a Taken answer is acked again
- **THEN** nothing changes and the ack succeeds

#### Scenario: Set-aside of a taken answer (`transition_table`)
- **WHEN** a Taken answer is set aside
- **THEN** it fails with `BadTransition`

### Requirement: Claims Are Fenced by Tokens
A claim SHALL move Held answers to Claimed, each with its own 128-bit random lowercase-hex token and a lease of 30 s. Renew, ack and release SHALL succeed only with the matching token; otherwise they SHALL fail with `LeaseLost`.

#### Scenario: Late ack after a reclaim (`late_ack_after_reclaim_is_refused`)
- **WHEN** a claim's lease expires, another claimer claims the answer, and the first claimer then acks with its old token
- **THEN** the late ack fails with `LeaseLost` and the answer stays with the new claimer

#### Scenario: Stale release does not free a new claim (`stale_release_does_not_free_new_claim`)
- **WHEN** an old claimer releases with a token that no longer matches
- **THEN** the release fails with `LeaseLost` and the current claim stays in place

#### Scenario: Renew extends the lease (`renew_extends_lease`)
- **WHEN** the current claimer renews with its token before the lease ends
- **THEN** the lease is extended

### Requirement: Claim Order and Session Scope
A claim SHALL return at most the requested number of Held answers for pages the session owns, in delivery order (`seq`), except when a run is opened (unattended-reopen, "Submits and Asks Are Claimed First").

#### Scenario: Claims come back in delivery order (`claim_orders_by_seq`)
- **WHEN** several answers are held for one session and it claims them
- **THEN** they are returned in the order they were submitted

### Requirement: Lease Expiry
A lease sweep SHALL run every 5 s and return Claimed answers whose lease has ended to Held, with the token cleared. Taken and SetAside answers SHALL be unaffected.

#### Scenario: Expired lease returns to Held (`expired_lease_returns_to_held`)
- **WHEN** a claimed answer's 30 s lease passes without renew or ack
- **THEN** the next sweep makes it Held again with no token

### Requirement: Batch Operations Apply Per Item
Renew, ack, release and set-aside SHALL accept a batch and apply each item on its own; one failure SHALL never roll back the others, and the result SHALL report each item's outcome.

#### Scenario: One lost lease in a batch ack (`batch_ack_with_one_lost_lease_acks_the_rest`)
- **WHEN** a batch ack has one item whose lease was lost
- **THEN** that item reports `LeaseLost` and every other item is Taken

### Requirement: Set-Aside
Set-aside SHALL mark Held or Claimed answers as SetAside with a reason and time. They SHALL be marked, not deleted, and never delivered again.

#### Scenario: Held answer set aside (`transition_table`)
- **WHEN** a Held answer is set aside with a reason
- **THEN** it is SetAside with that reason and time, and later claims never return it

### Requirement: Take-Over Repoints Answers
When a page is taken over by another session, its Held answers SHALL belong to the new session at once. Answers the old session has already claimed SHALL stay its claims, and its ack with the claim token SHALL stay valid, until they are acked or their lease expires; an expired one SHALL return to Held under the new session. Every answer is still used once.

#### Scenario: Held answers follow the page (`takeover_repoints_held_answers`)
- **WHEN** session B takes over a page with answers held for session A
- **THEN** B's claim returns them and A's does not

#### Scenario: Claimed answers stay with the old claim (`takeover_repoints_held_answers`)
- **WHEN** session B takes over a page with an answer session A has claimed
- **THEN** B's claim does not return it, A's ack with its token takes it, and if A's lease expires instead, it returns to Held and B's claim returns it

### Requirement: Unattended Run Claim Filter
While the session has an open run (no end time), a claim SHALL return only Held answers that pass the eligibility predicate (the current version requested; made by a person on a version then current and requested; after `on_ms` and the last Stop), whether or not the setting is on now; others SHALL stay Held (owner decision 12/3/2026). Once a Stop has landed on the open run, a claim SHALL return nothing until the run closes. At startup, open runs SHALL be closed with outcome `service-restarted`.

#### Scenario: Open run filters the claim (`open_run_filters_claim_to_confirmed_person_made_answers`)
- **WHEN** a session has an open run and holds a person-made answer on an eligible page made after turn-on, an agent-made answer, a person-made answer on a page whose current version has no request, one made on an older version of the eligible page after it stopped being current, one made before turn-on, and one made before the last Stop
- **THEN** the claim returns only the first, and the rest stay Held (the test keeps its M1 name)

#### Scenario: Setting turned off during the run (`filter_ignores_setting_turned_off_mid_run`)
- **WHEN** the setting is turned off while a run is open and an eligible answer made before that is claimed
- **THEN** the claim returns it

#### Scenario: Stopped run (`stopped_run_claims_nothing_more`)
- **WHEN** a Stop has landed on the session's open run and an eligible answer is made after it
- **THEN** the claim returns nothing and the answer stays Held

#### Scenario: Closing open runs lifts the filter (`close_open_runs_lifts_the_filter`)
- **WHEN** the service closes open runs at startup with outcome `service-restarted`
- **THEN** the next claim for that session is no longer filtered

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

### Requirement: Held Count
The service SHALL report, per session, how many answers are Held (Claimed answers do not count).

#### Scenario: Claimed answers are not counted (`held_count_ignores_claimed`)
- **WHEN** a session has three Held answers and claims one
- **THEN** its held count is two

### Requirement: Held Summary
The service SHALL report, per session, the held count together with the ids of the pages that have Held answers, and the ids of the session's pages whose state has `rewriting: true`, closed or not.

#### Scenario: Pages with held answers (`held_summary_lists_pages_with_held_answers`)
- **WHEN** a session has Held answers on two pages and only Taken answers on a third
- **THEN** the summary's count covers the Held answers and its pages are the first two

#### Scenario: Pages being rewritten (`held_summary_lists_pages_being_rewritten`)
- **WHEN** a session has pages being rewritten and no Held answers, and one is then dropped and one published again
- **THEN** all are listed, by id, and then only those still being rewritten, and never another session's

### Requirement: Answers for a Page
The store SHALL list every answer of a page with its kind, version, data, anchor, time made, whether a person made it, its client id, the page type of the version it was made on, and its status (and set-aside reason), never its claim token.

#### Scenario: Every status shown (`answers_for_page_lists_every_status`)
- **WHEN** a page has Held, Claimed, Taken and SetAside answers, each submitted with its own client id
- **THEN** all four are listed with their statuses and client ids, and no claim token

#### Scenario: Types kept (`answers_keep_the_type_they_were_made_on`)
- **WHEN** an options page with an answer becomes a plan, and 11 more versions follow
- **THEN** the answer is still listed as made on an options page

### Requirement: Retention
Except for comments and threads ("Threads Kept While the Page Lives"), Taken and SetAside answers SHALL be kept for 7 days, then pruned; pruning SHALL run hourly and never remove Held or Claimed answers. Pruning old page versions SHALL never delete answers. A Taken, person-made `Answer` to its page's current version SHALL be kept past 7 days, because it keeps the page off Waiting on You; it SHALL be pruned once a newer version is published (decided 12/3/2026).

#### Scenario: Only old finished answers go (`prune_removes_only_old_taken_and_set_aside`)
- **WHEN** prune runs with Taken and SetAside unthreaded messages older and newer than 7 days, plus Held and Claimed answers
- **THEN** only the Taken and SetAside messages older than 7 days are removed

#### Scenario: The answer Waiting on You needs is kept (`prune_keeps_answer_that_keeps_page_off_waiting_on_you`)
- **WHEN** prune runs and the only person-made `Answer` to a page's current version is Taken and older than 7 days
- **THEN** it is kept and the page stays off Waiting on You; after a newer version is published, the next prune removes it

### Requirement: Claimed Answers Block Every Delete
While any answer of a page, of any kind, is Claimed, a delete of that page by anyone SHALL fail with `AnswersPending{held, claimed}`, giving both counts, and change nothing; the claimer's renew, ack and release SHALL work as before.

#### Scenario: Claimed answer blocks every delete (`delete_refused_while_answer_claimed`)
- **WHEN** a page has a Claimed answer, and its owning session deletes it, and a person showing the right Held count deletes it
- **THEN** both fail with `AnswersPending` naming one claimed answer, and the claimer's ack still succeeds

### Requirement: Sessions Never Discard Held Answers
A delete by a session SHALL fail with `AnswersPending{held, claimed}` while any answer of the page is Held; the session takes them first. No socket route or CLI command SHALL discard a Held answer (owner decision, 12/4/2026).

#### Scenario: Session delete with a held answer (`session_delete_refused_while_answer_held`)
- **WHEN** the owning session deletes a page with one Held answer, then takes it and deletes again
- **THEN** the first delete fails with `AnswersPending{held: 1, claimed: 0}` and changes nothing, and the second succeeds

### Requirement: A Person Discards Held Answers Only at the Count Shown
A delete by a person SHALL carry the number of Held answers the person was shown. It SHALL succeed only when that number equals the page's Held count, and then discard the page's Held answers with it and report how many; otherwise it SHALL fail with `AnswersPending{held, claimed}` and discard nothing (owner decision, 12/4/2026).

#### Scenario: Person confirms the held answers (`person_delete_discards_exactly_the_held_answers_shown`)
- **WHEN** a page has two Held answers and a person deletes it showing 2
- **THEN** the page and both answers are gone, and the reply says two were discarded

#### Scenario: A new answer arrived after the confirm (`person_delete_with_stale_held_count_is_refused`)
- **WHEN** a page has two Held answers and a person deletes it showing 1
- **THEN** it fails with `AnswersPending{held: 2, claimed: 0}` and nothing is discarded

### Requirement: Block Page Answers
An `Answer` on a blocks page SHALL carry `{values, other?, note?}`. `values` maps input ids to values typed by their input: an option id (`choice`), distinct option ids (`multi`), a string (`field`), a number, a calendar date `YYYY-MM-DD`, a boolean (`toggle`), or for `rows` an object keyed by row id of `{choice, note?}`, notes 1–4,000 characters. `other` maps a `choice` with `other` on to 1–4,000 characters. A blank value (`""`, `[]`, `{}`) SHALL be refused at its key; a blank input has no key.

#### Scenario: Every input type answers (`accepts_block_answer_for_every_input_type`)
- **WHEN** a blocks page with one input of each type is answered with a value for each, and a choice with Other text instead of a value
- **THEN** the answer is stored and `take` returns its data as sent

#### Scenario: Blank values refused (`rejects_blank_block_values`)
- **WHEN** an answer sends `""` for a field, `[]` for a multi, `{}` for a rows block, or a rows note of `""`
- **THEN** it fails with `InvalidData` at that key, such as `values["tags"]`

### Requirement: Block Answer Checks
A blocks answer SHALL be checked against the version it answers, each failure `InvalidData` naming its path, in this order: (1) the payload shape; (2) every key of `values` and `other` is an input on that version, `other` only for a `choice` with `other` on, a key in both maps failing at `other["x"]`; (3) each value has its input's type and bounds (`min`, `max`, step, `maxLength` in code points, the `multi` count, calendar dates, known ids), numbers compared as 64-bit floats.

#### Scenario: Unknown and doubled keys (`rejects_unknown_or_doubled_block_keys`)
- **WHEN** an answer has a value for an input the version lacks, Other text for a choice without `other`, or the same choice in both `values` and `other`
- **THEN** each fails with `InvalidData` at `values["x"]`, `other["x"]` or `other["x"]`

#### Scenario: Values out of bounds (`rejects_block_values_out_of_bounds`)
- **WHEN** an answer gives a number above `max`, a number off its step, a field over `maxLength` code points, a multi with fewer than `min` picks or a repeated pick, a date `2026-02-31`, a rows choice that isn't listed, or a rows value for an unknown row
- **THEN** each fails with `InvalidData` naming the path, such as `values["checkpoints"]["s1000"].choice`

#### Scenario: Hidden inputs refused, required ones needed (`block_answer_respects_show_if`)
- **WHEN** an input shown only if a toggle is true gets a value while the toggle is false; and separately the toggle is true and that required input is left out
- **THEN** the first fails at that input's key and the second at `values["<id>"]`, while the toggle true with the input answered is accepted

#### Scenario: Types before visibility (`block_answer_checks_types_before_visibility`)
- **WHEN** an answer gives a string for a toggle that a later input's `showIf` reads, and that later input has a value
- **THEN** it fails at the toggle's key, not the later input's

### Requirement: Block Answer Visibility
After the type checks, a blocks answer SHALL be checked, in order: (4) visibility is worked out from the submitted values, and a hidden input with a value or Other text fails at its key; (5) every visible required input has a value, or Other text for a `choice` with `other`, else it fails at `values["<id>"]`; (6) `note` is present only when `allowNote` is on.

#### Scenario: Note refused when the page disallows it (`block_note_refused_when_page_disallows_it`)
- **WHEN** a blocks answer carries a `note` and the page sets `allowNote` to false
- **THEN** it fails with `InvalidData{path:"note"}`, while the same answer without a note is accepted

### Requirement: Show-If Cases Shared With the UI
Visibility SHALL be worked out by one function, `visible_inputs`: a block is visible when every group around it is visible and its own `showIf` holds. A condition on an absent or hidden input sees no value, so `equals`, `in` and `includes` are false and `answered: false` is true; a `choice` answered with Other text matches no option but is answered; numbers compare as 64-bit floats. The cases in `crates/ao-core/tests/fixtures/show_if_cases.json` SHALL pass in Rust and in Vitest.

#### Scenario: Shared cases pass (`show_if_cases_match_fixture`)
- **WHEN** every case in the fixture (each form against each input it fits; absent, blank and Other values; `10` against `10.0` and `0` against `-0`; a condition on an input inside a hidden group; a default that triggers a condition) is evaluated
- **THEN** the visible inputs equal the case's expected set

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

### Requirement: Agent Replies
The store SHALL let a session reply to one answer on a page it owns with text of 1 to 4,000 characters that is not only white space. A reply SHALL record its page, its target, its thread, the session that wrote it and the time the service stored it, and SHALL be returned with its id and thread. A reply is never an answer: it is never held, claimed or delivered, and never counts for Waiting on You or unattended reopen.

#### Scenario: Reply to a message (`reply_to_message_is_stored_with_its_thread`)
- **WHEN** the owning session replies to a person-made message
- **THEN** the reply is stored with that message as both its target and its thread, and the page's held count and Waiting on You are unchanged

#### Scenario: Text limits (`reply_text_must_be_1_to_4000_chars`)
- **WHEN** a reply has 4,000 characters, 4,001 characters, no characters, or only spaces and line breaks
- **THEN** the first is stored, the second fails with `TooLarge{what:"chars"}`, and the last two fail with `InvalidData{path:"text"}`, storing nothing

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

### Requirement: No Submit While a Page Is Rewritten
While a page's state has `rewriting: true`, an `Answer`, person-made or not, SHALL fail with `PageRewriting` and store nothing. The check SHALL come after the client-id dedupe, the size limits and the version. A `Message` or `Comment` SHALL be accepted as on any page.

#### Scenario: In order (`submit_while_rewriting_is_refused_in_order`)
- **WHEN** a page being rewritten gets a new Submit, an identical resend of one stored before, and one for an older version
- **THEN** the first fails with `PageRewriting`, the second returns the stored id, and the third fails with `StaleVersion`

#### Scenario: Still talking (`comments_and_messages_pass_while_rewriting`)
- **WHEN** a person sends a comment and a message on a page being rewritten
- **THEN** both are stored

### Requirement: Choices an Ask Offers
A decision's `choice` SHALL be the text of one of the ask's buttons: a string in `choices`, or the `name` of an object in it. Without `choices` it SHALL be Approve or Reject, and Defer too when the ask has no `ifRejected`, as in a version published before that field.

#### Scenario: Each kind of ask (`each_kind_of_ask_takes_its_own_choices`)
- **WHEN** Approve, Reject, Defer, a named choice's `name` and its `effect` are each submitted to a yes-or-no ask, to a stored ask from before `ifRejected`, and to an ask with named choices
- **THEN** the first takes Approve and Reject, the second Defer as well, and the third only the `name`; every other is refused with `InvalidData` naming the path

### Requirement: Answers Are Read as Their Version's Type
An answer, message or comment SHALL be checked as the type of the version it names, not the page's current type.

#### Scenario: Comment sent across a change (`comment_on_the_version_before_a_type_change_is_accepted`)
- **WHEN** a comment on an ask of version 1, a decisions page, arrives after version 2 made it a report
- **THEN** it is stored, on version 1

#### Scenario: Submit sent across a change (`submit_on_the_version_before_a_type_change_is_stale`)
- **WHEN** an `Answer` for version 1 arrives after version 2 changed the page's type
- **THEN** it fails with `StaleVersion{current: 2}` and nothing is stored
