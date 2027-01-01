# Add Codex Answers and Waking

## Why

The owner's Claude subscription ends on 1/13/2027 and the work moves to Codex. Today a Codex session can't use agent-office properly: nothing gives it answers, and the one thing that wakes an idle Claude Code session, a background `agent-office wait` that exits, doesn't wake Codex.

A spike on 12/31/2026 showed what does. Codex has the four hooks we use in Claude Code and reads the same output, so answers can reach a working session the way they do today. For an idle one, the stable command `codex queue` puts a message in the session from outside and starts a turn. The owner watched it work in the desktop app, with replies after 3 and 7 seconds.

After this change a Codex session can publish a page, get the answer during its turn, and be woken by the answer when it is idle.

## What Changes

- **A Codex binding** beside Claude Code's: its session id, its records folder, its hooks, and a check for whether a session is open.
- **Hooks in Codex** deliver held answers with a prompt, after a tool call and at the end of a turn. They never mention a background wait. An interrupted turn is recorded as over.
- **Keep Questions on Pages in Codex.** While the setting is on, Codex's own question tools are refused and the agent is sent to a page, as in Claude Code. Permission requests are never touched.
- **Waking by the service.** When an answer is held for a session that is idle and open, and its host is one the service can wake, the service runs the host's command once. For Codex that is `codex queue` with a fixed message. Claude Code sessions go on waking themselves with a background `wait`. The message never holds an answer. The turn it starts gets the answers from the hooks.
- **Two Codex plugins**, written to `<home>/codex-plugins/`: `agent-office-hooks`, whose files never change, so the owner trusts it once; and `agent-office`, the skill. They are added to Codex by hand in this change.
- **A skill written for Codex**, from the same source as Claude Code's: the few parts that differ are marked and filled in for each host. Claude Code's text doesn't change.
- **The CLI knows its host.** When one app was started from the other, a command sees both session ids. The hooks have recorded which session is inside, and the service answers from that. It asks for `--host` only when it can't tell.
- **`publish` says when the hooks aren't running**, which is what an agent sees while the owner hasn't trusted them.
- **One place says whether a session can be reached**, and it asks the session's host. A connected `wait` is Claude Code's answer, no longer everyone's.
- **The page tells the truth.** A Codex session that is open reads "Idle". One that is closed, whose hooks were never heard, or that has an answer nothing will deliver, reads "Idle, not listening", with today's warning when an answer is stuck.
- **`take` in Codex never prints more than Codex shows**, so a long answer can't be marked taken while the agent saw only part of it.

Claude Code sessions work as before. The one difference is a Claude Code session started from inside a Codex session: its commands ask the service which session they belong to, and need `--host` unless both sessions' hooks have run.

Not here: connecting Codex with one click and refreshing its skill after an update, Open in Codex, live open and closed status, and unattended reopen. Each has a row in the [roadmap](../../../docs/roadmap.md#in-progress-and-planned).

## Capabilities

### New Capabilities

- `codex-plugin`: how Codex's hooks, plugins and skill work with agent-office.

### Modified Capabilities

- `session-wake`: waking by the service, as one of two ways.
- `cli`: which host a command runs under, `wait`, `take` and `--request-unattended` in Codex, and the note about hooks.
- `agent-socket-api`: the quiet sessions route leaves out hosts that need no wait.
- `browser-api`: each host's own answer to whether a session can be reached.
- `session-tracking`: the wake's record, and interrupted turns.
- `live-updates`: `SessionChanged` also when a signal changes only the stored turn or the interrupted mark, and `ListeningChanged` also from the wake loop.
- `unattended-reopen`: sessions of a host that can't be reopened yet, and consent that covers only the hosts it was given for.
- `service-lifecycle`: the wake's test hooks, and its timer.
- `claude-code-plugin`: a hook that names no host is Claude Code's, and the skill's source marks the parts that are its own.
- `release-delivery`: a push that changes only `codex/` builds.

## Impact

- `crates/agent-office`: new `host/codex/`, `host/hooks.rs`, `host/plugin_files.rs`, `host/skill.rs`, `service/waker.rs` and `service/reach.rs`; changes in `host/claude_code/`, `cli/`, `service/`.
- `crates/ao-core`: wake reads and writes in `sessions.rs`. No migration: `answers.woken_ms`, the wake that covered an answer, came with [`add-answer-wake-column`](../archive/2027-01-01-add-answer-wake-column/), and the three columns on `sessions` with `serve-several-agent-hosts`. Both are in 0.4.0, so an update from there that doesn't start can go back by itself.
- New repo folder `codex/`: the hooks plugin and Codex's parts of the skill. `plugin/skills/agent-office/SKILL.md` gains markers, and no other word of it changes.
- `.github/workflows/release.yml`: a push that changes only `codex/` starts a build, as one to `plugin/` does.
- Docs: a decision record, a Codex binding page, `concepts.md`, `flows.md`, `runtime.md`, `security.md`, `operations.md`, `guide.md`, `development.md`, `AGENTS.md`, and the release's notes.
- The service runs one new outside program, `codex`, found in one of three fixed folders. No new dependency.
