# Show Any Page

## Why

The owner's Claude subscription ends on 1/13/2027, with pages still open from Claude Code sessions. A Codex session has to be able to carry them on. Today it can take a page over, by publishing the same id, but it does so blind: no command prints a page. It can't see the question, the threads, what was answered, or what was already done about it.

The need is small. On 12/31/2026 the owner had 18 open pages from 15 sessions. Eight are reports with nothing to answer, so about ten need someone to act.

## What Changes

- **`agent-office show <page>`** prints any page, for any session: its type, title, version, data and live state; the owning session's id, host and folder; every kept answer with its content and status; the agent's replies; and which answer is the owner's last Submit. It changes nothing.
- **The skill says how to pick a page up**, in three points: read it first, don't act on an answer read there, and take the page over by publishing it again.
- **In Codex**, a page too long for what Codex shows is refused with the command that writes it to a file, as `take` does.

Taking over stays as it is. A new version asks the owner afresh, and that is wanted here: the new session has none of the history, so it should have its own yes.

## Capabilities

### Modified Capabilities

- `cli`: the `show` command.
- `agent-socket-api`: the route behind it.
- `session-tracking`: says that reading an answer isn't receiving it.
- `claude-code-plugin`: the skill's part on picking up a page.
- `codex-plugin`: the size limit, and `show` in Codex's part of the skill.

## Impact

- `crates/agent-office`: new `cli/show.rs`, one route in `service/agent_api.rs`. `crates/ao-core`: one small read. No migration, no new dependency, nothing in the browser.
- `plugin/skills/agent-office/SKILL.md`, in the text both hosts share, and, once it exists, `codex/skill-parts.md`.
- Docs: `concepts.md`, `flows.md`, `security.md`, `operations.md`, the architecture `README.md`, and the release's notes.
- It needs neither of the other two Codex changes. `design.md` says what differs if it ships first.
