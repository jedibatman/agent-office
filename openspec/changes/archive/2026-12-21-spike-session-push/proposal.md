# Proposal: Spike Session Push

## Why

An idle Claude Code session wakes today only because the agent itself keeps `agent-office wait` running as a background Bash task ([decision 0001](../../../docs/decisions/0001-wake-idle-session.md)). That costs every session the skill's wait rule, the SessionStart advice, the Stop nudge and a restart after every wake, and the wake quietly stops whenever the wait is killed, the agent forgets, or the app restarts (roadmap item 4). Reconnecting by hand is noisy: a broadcast reaches every session, not just the ones whose pages wait on the owner.

Planning a plugin-monitor spike on 12/21/2026 turned up two facts that change the approach:

- The desktop app's Code tab runs Claude Code through the Agent SDK (`CLAUDE_CODE_ENTRYPOINT=claude-desktop`, `CLAUDE_AGENT_SDK_VERSION` set), and plugin monitors never start in SDK sessions ([#116697](https://github.com/anthropics/claude-code/issues/116697)). Monitors are very likely no answer where the owner works.
- Every session has a private inbox socket that other sessions use to message it (`CLAUDE_CODE_MESSAGING_SOCKET`, with `CLAUDE_CODE_MESSAGING_TOKEN`), and an idle session starts a turn when a message arrives. agent-office's hooks see both, and the desktop app's own id for the session (`CLAUDE_CODE_HOST_SESSION_ID`). A broadcast through the desktop app reached a bypass-mode Code-tab session the same day.

The owner picked a direction on 12/21/2026: **direct push**, where the service messages the owning session's inbox when an answer is held, so no wait is needed; with **surgical reconnect** as the fallback, where the wait stays but a command or button messages only the sessions whose pages wait on the owner with no wait connected. This spike finds out which one can be built.

## What Changes

- A throwaway spike in `spikes/session-push/` tests, in a handful of use cases tried 3 times each, whether a program that isn't a Claude session can wake an idle session through its inbox socket: in the Code tab in default and bypass mode, in the terminal, mid-turn, after `/clear`, after a close and resume, and when the session is closed. It also checks the fallback's other route, the desktop app's own session messaging targeted by desktop id, and confirms in one look that plugin monitors don't start in the Code tab.
- It writes decision record `docs/decisions/0002-wake-by-session-push.md` with the owner's pick between direct push and surgical reconnect, indexes it, and updates the roadmap.
- The spike folder is deleted, and the spike plugin removed from Claude Code, in the same commit as the decision. No product code ships from this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The spike changes no behaviour. The follow-up that builds direct push or surgical reconnect modifies `session-wake`, `claude-code-plugin` and `session-tracking`.

## Impact

- **New files:** `spikes/session-push/` (temporary, deleted at the end) and `docs/decisions/0002-wake-by-session-push.md`.
- **Updated docs:** `docs/decisions/README.md` and `docs/roadmap.md` (this change's row, the follow-up it picks, and the owner's two related items: showing whether a page's session is listening, and opening a page's session in Claude). Architecture docs are unchanged until a follow-up lands.
- **On the machine, for the spike's length only:** a spike plugin and its marketplace installed at local scope in a scratch folder outside the repo, Code-tab and terminal test sessions opened there, and inbox tokens kept only in an ignored state folder. At the end the plugin and marketplace are removed, the test sessions archived and their transcripts removed, the state and scratch folders deleted, and `claude plugin list` and `claude plugin marketplace list` checked against their state before the spike.
- **Unblocks:** the follow-up that builds direct push or surgical reconnect, and part of roadmap item 4.
