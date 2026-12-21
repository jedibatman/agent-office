# Proposal: Spike Monitor Wake

## Why

An idle Claude Code session wakes today only because the agent itself keeps `agent-office wait` running as a background Bash task ([decision 0001](../../../docs/decisions/0001-wake-idle-session.md)). That costs every session work and context: the skill's wait rule, the SessionStart advice, the Stop nudge, a restart after every wake, and a wake path that dies whenever the agent forgets, the session restarts or the app restarts (roadmap item 4, recovery after an agent-host restart).

Claude Code now offers two ways for the plugin, not the agent, to own the wait:

- **A plugin monitor** (`monitors/monitors.json`): a command Claude Code starts at session start and runs for the whole session; each line it prints reaches the agent as a notification.
- **A background hook with `asyncRewake`**: a hook that runs in the background and wakes the agent when it exits with code 2.

Neither is documented to start a turn in an idle interactive session, and neither is documented for the desktop app's Code tab. This spike tests them against real sessions before any product change depends on them, as M0 did for the background `wait`.

## What Changes

- A throwaway spike in `spikes/monitor-wake/` tests a plugin monitor in the Code tab first, then the terminal, against the bar in `design.md`. The `asyncRewake` hook is tested only if the monitor misses the bar (D2).
- It records what the monitor sees (session id, attended flag, `PATH`) and how it lives: across `/clear`, a session close, a resume with the reopen runner's flags, its own exit, a burst of events, bypass permission mode, and an hour idle.
- It writes decision record `docs/decisions/0002-wake-without-an-agent-wait.md`, indexes it in `docs/decisions/README.md`, and records the outcome on the roadmap.
- The spike folder is deleted, and the spike plugin removed from Claude Code, in the same commit as the decision. No product code ships from this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The spike changes no behaviour. If the owner picks a new wake mechanism, the follow-up change that builds it modifies `session-wake` and `claude-code-plugin`.

## Impact

- **New files:** `spikes/monitor-wake/` (temporary, deleted at the end) and `docs/decisions/0002-wake-without-an-agent-wait.md`.
- **Updated docs:** `docs/decisions/README.md` (the new record) and `docs/roadmap.md` (this change's row, then the follow-up). Architecture docs are unchanged: the Wake capability in the [agent-host contract](../../../docs/architecture/bindings/agent-host/README.md) already allows any means, and the binding changes only when the follow-up lands.
- **On the machine, for the spike's length only:** a spike plugin and its marketplace installed at local scope in a scratch folder outside the repo, and Code-tab and terminal test sessions opened there. At the end the plugin and marketplace are removed, the test sessions archived and their transcripts removed, and `claude plugin list` and `claude plugin marketplace list` are checked against their state before the spike.
- **Unblocks:** a follow-up change that moves the wait from the agent to the plugin, and part of roadmap item 4.
