## MODIFIED Requirements

### Requirement: Comments That Ride Along
A plain comment (one without `ask`), and a message whose thread is a plain comment, SHALL start no run while their page is Waiting on You, and MAY start one once it isn't (owner decision, 12/23/2026). An Ask, a reply-back in an Ask's thread, and any other message MAY start a run whatever the page waits on. Every one of them SHALL still pass the eligibility predicate, and a run or its hooks MAY claim any that do.

#### Scenario: Reading a question page (`plain_comment_rides_until_the_page_stops_waiting`)
- **WHEN** a person makes a plain comment on an eligible options page that is Waiting on You, and then submits it
- **THEN** no run is a candidate after the comment, and after the Submit one run claims both

#### Scenario: An Ask starts one (`ask_starts_a_run_while_the_page_waits`)
- **WHEN** a person makes an Ask on that waiting page, and in another session a person replies back in a plain comment's thread and then in an Ask's thread
- **THEN** the Ask makes its session a candidate, the reply-back in the plain thread doesn't, and the one in the Ask's thread does

#### Scenario: Pages that never wait (`plain_comment_starts_a_run_on_a_report_or_closed_page`)
- **WHEN** a plain comment is held on an eligible report, and another on an eligible plan page the agent then closes
- **THEN** each session is a candidate, the second from the moment its page closes

#### Scenario: A page being rewritten (`plain_comment_starts_a_run_while_the_page_is_rewritten`)
- **WHEN** a plain comment is held on an eligible options page nobody has answered, and the page's state gains `rewriting: true`
- **THEN** its session is a candidate from that moment, since no Submit can come to carry the comment
