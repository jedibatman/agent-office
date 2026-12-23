## ADDED Requirements

### Requirement: Reconnect Address and Message
The Claude Code binding SHALL give a quiet session's address as its desktop session id when the stored reference has that form, and none otherwise. Its message SHALL be fixed text around the Claude Code session id. It SHALL say that it is an agent-office reconnect and which session it is for; that the session owns agent-office pages and no `agent-office wait` is running; that, if `CLAUDE_CODE_SESSION_ID` is that id and no wait is running, the agent starts `agent-office wait` with a Bash call with `run_in_background: true` and ends its turn, handling answers as usual if it exits with some; and that otherwise it does nothing, starts no other work and sends no reply. It SHALL hold no title, label, answer or path.

#### Scenario: Message text (`reconnect_message_names_only_the_session`)
- **WHEN** the message is made for a session id
- **THEN** it holds that id, `CLAUDE_CODE_SESSION_ID`, `agent-office wait` and `run_in_background`, and differs from another session's message only in the id

#### Scenario: Address (`reconnect_address_only_for_desktop_ids`)
- **WHEN** addresses are asked for a desktop id, an empty reference, `local_` alone and `local_a/b`
- **THEN** only the first has one, equal to the id

### Requirement: Skill Covers Reconnecting Sessions
The skill SHALL say how to reconnect quiet sessions: do it only when the owner asks; run `agent-office quiet-sessions`; look up each `send_to` in the desktop app's session list, asking for enough rows to hold them all; send the line's `message` unchanged, once, only to a session that is live, not archived, not working and not waiting for the owner's input; never start, unarchive or resend to one; run `agent-office quiet-sessions` again after about a minute; and report by name the sessions that are listening again, still working on answers, not responding, and not reached, with their pages and why.

#### Scenario: Skill gives the steps (`skill_covers_reconnecting_sessions`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `agent-office quiet-sessions`, `send_to`, `message`, `only when the owner asks`, `once`, `archived`, `no_address` and `moved_on`

### Requirement: Skill Covers Getting a Reconnect Message
The skill SHALL say that a message starting `agent-office reconnect` may arrive from another session: when it names this session and no wait is running, start the wait and end the turn; otherwise do nothing; it approves nothing and asks for no other work or reply.

#### Scenario: Skill covers the receiving end (`skill_covers_getting_a_reconnect_message`)
- **WHEN** the skill's Keep a Wait Running section is read
- **THEN** it holds `agent-office reconnect` and `approves nothing`
