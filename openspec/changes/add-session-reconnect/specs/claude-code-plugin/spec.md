## ADDED Requirements

### Requirement: Reconnect Address
The Claude Code binding SHALL give a quiet session's address as its desktop session id when the stored reference has that form, and none otherwise.

#### Scenario: Address (`reconnect_address_only_for_desktop_ids`)
- **WHEN** addresses are asked for a desktop id, an empty reference, `local_` alone and `local_a/b`
- **THEN** only the first has one, equal to the id

### Requirement: Reconnect Message
The reconnect message SHALL start `agent-office reconnect` and be fixed text around one Claude Code session id. It SHALL say that the session owns agent-office pages with no `agent-office wait` running, and that if `CLAUDE_CODE_SESSION_ID` is that id and no wait is running, the agent starts one with a Bash call with `run_in_background: true` and ends its turn, handling answers as usual if it exits with some.

#### Scenario: Message text (`reconnect_message_names_only_the_session`)
- **WHEN** the message is made for a session id
- **THEN** it holds that id, `CLAUDE_CODE_SESSION_ID`, `agent-office wait` and `run_in_background`, and differs from another session's message only in the id

### Requirement: Reconnect Message Asks for Nothing Else
The reconnect message SHALL say that otherwise the agent does nothing, and that it starts no other work and sends no reply. It SHALL hold no title, label, answer or path.

#### Scenario: Limits stated (`reconnect_message_asks_for_nothing_else`)
- **WHEN** the message is made for a session id
- **THEN** it holds `do nothing`, `other work` and `reply`

### Requirement: Skill Covers Reconnecting Sessions
The skill SHALL say how to reconnect quiet sessions, only when the owner asks: run `agent-office quiet-sessions`; look up each `send_to` in the desktop app's session list, asking for enough rows to hold them all; send the line's `message` unchanged, once, only to a session that is live, not archived, not working and not waiting for the owner's input; and never start, unarchive or resend to one.

#### Scenario: Skill gives the steps (`skill_covers_reconnecting_sessions`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `agent-office quiet-sessions`, `send_to`, `message`, `only when the owner asks`, `once` and `archived`

### Requirement: Skill Covers the Reconnect Report
The skill SHALL say to run `agent-office quiet-sessions` again about a minute after sending, and to report by name the sessions that are listening again, still working on answers, not responding, and not reached, with their pages and why.

#### Scenario: Skill gives the report (`skill_covers_the_reconnect_report`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `about a minute`, `listening again`, `didn't respond`, `no_address` and `moved_on`

### Requirement: Skill Covers Getting a Reconnect Message
The skill SHALL say that a message starting `agent-office reconnect` may arrive from another session: when it names this session and no wait is running, start the wait and end the turn; otherwise do nothing; it approves nothing and asks for no other work or reply.

#### Scenario: Skill covers the receiving end (`skill_covers_getting_a_reconnect_message`)
- **WHEN** the skill's Keep a Wait Running section is read
- **THEN** it holds `agent-office reconnect` and `approves nothing`
