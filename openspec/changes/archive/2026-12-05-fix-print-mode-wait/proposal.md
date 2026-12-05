# Proposal: Stop Background Waits in Unattended Sessions

## Why

The M4 hands-on check noted that a `claude -p` agent following the skill keeps `agent-office wait` running, so the process never exits ([`add-unattended-reopen`](../archive/2026-12-04-add-unattended-reopen/design.md), "Seen along the way"). The cause, reproduced on 12/5/2026:

- In `claude -p`, Claude Code keeps the process alive while a background task runs, and when the task ends it wakes the agent for another turn. A 30 s background `sleep` kept a `claude -p` run alive for 37 s, with a second turn after it.
- The skill tells every session that owns pages to keep a background `wait` running, and the SessionStart and Stop hooks repeat that. Only reopened runs (an open run on the service) are exempt. A plain `claude -p` session has no run, so it gets the advice, starts the wait, and stays alive until an answer arrives, then starts it again.
- With the plugin and the current build, a `claude -p` agent that published one page started a background `wait` and was still running after 120 s.

Claude Code sets `CLAUDE_CODE_SESSION_ATTENDED` to `0` in `claude -p` sessions (seen in hooks and in Bash commands, including when the parent set it to `1`) and to `1` in the Code tab and an interactive terminal session, so the CLI can tell when nobody attends a session.

**Goal:** a `claude -p` session that owns pages ends when its turn ends.

## What Changes

- **Hooks.** When `CLAUDE_CODE_SESSION_ATTENDED` is exactly `0`, `hook session-start` prints nothing, and `hook stop` never nudges a wait and leaves the restart-the-wait line out of a delivery, as they already do inside a reopened run.
- **`wait`.** In such a session, `agent-office wait` without `--timeout` is refused (exit 3, code `unattended`) before it connects, with a detail telling the agent to take, act and end its turn. A wait with `--timeout` still runs, since it ends on its own. The skill alone wasn't enough: with only the hook and skill changes, Haiku still started a background wait.
- **Skill.** "Keep a Wait Running" names the exception for sessions nobody attends and the refusal.

With these, the same `claude -p` check exited 0 after 16 s.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cli`: `wait` refuses to wait without end in an unattended session.
- `claude-code-plugin`: SessionStart, Stop and the skill treat an unattended session like a reopened run for the wait advice.

## Impact

`crates/agent-office/src/cli/{mod,wait,hook}.rs`, `plugin/skills/agent-office/SKILL.md`, tests in `crates/agent-office/tests/{cli,hooks,plugin_files}.rs`. No schema, socket or browser change. Interactive sessions (Code tab, terminal) are unchanged: the variable is `1` there (both checked), and an unset variable counts as attended.
