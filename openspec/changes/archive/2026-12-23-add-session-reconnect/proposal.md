# Proposal: Add Session Reconnect

## Why

An idle session hears about your answer through a background `agent-office wait`. When that wait stops, for example because the desktop app restarted, nothing starts it again until the session next runs. Your answers are kept, but they sit there. On 12/21/2026 this was fixed by hand: the owner had a session message six others, and all six were listening again afterwards ([decision 0002](../../../../docs/decisions/0002-wake-by-session-push.md)).

**Goal:** you ask any desktop session to reconnect your sessions, and it messages only the ones that need it, checks they are listening, and tells you which it couldn't reach.

## What Changes

- **A command that lists quiet sessions.** `agent-office quiet-sessions` prints the sessions with an open page or an undelivered answer and nothing listening, where each can be messaged, and the message to send.
- **You start it** (owner, 12/23/2026). You ask any desktop session, in your own words. Nothing runs by itself.
- **Any open page or undelivered answer counts** (owner, 12/23/2026), reports included. A checks page counts only while a step is pending or running. The Work Status board alone doesn't.
- **Sessions that aren't running are listed, not started** (owner, 12/23/2026), and so are terminal sessions and ones with no desktop id.
- **The skill** tells a session how to do a reconnect, and how to answer the message when it gets one.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-tracking`: which sessions are quiet.
- `agent-socket-api`: `GET /quiet-sessions`.
- `cli`: the `quiet-sessions` command.
- `service-lifecycle`: one more timing override for tests.
- `claude-code-plugin`: the reconnect message, and the skill's two new parts.

## Impact

- **Code:** `crates/ao-core` (one read), `crates/agent-office` (one socket route, one command, the host seam and its Claude Code binding), `plugin/skills/agent-office/SKILL.md`.
- **Database:** no schema change.
- **Security:** a program with the socket token could already read page titles; it can now also read each quiet session's label and desktop reference, in one call. Both were already readable by the same user in the database file.
- **Cost:** each message uses one turn in the session that gets it.
- **Not changed:** the background wait, the hooks, the browser UI, the menu bar app and unattended reopen.
- **Left for later:** showing in the browser which sessions are quiet (`add-listening-display`), and direct push (its own roadmap row).
