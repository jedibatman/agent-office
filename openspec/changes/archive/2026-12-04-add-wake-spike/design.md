# Design: Add Wake Spike (M0)

## Context

See `proposal.md` for why. The design doc's "Delivery to Claude Code" section names three candidates and the fallback:

- **(a) a Claude Code mod.** Needs mods to be enabled and depends on the Claude Code version.
- **(b) hooks plus a background `wait` command.** The agent runs `wait` in the background, and Claude Code wakes the agent when the command exits. `wait` may mark an answer taken only after the agent has actually read it, and it must not compete with the hooks for the same answer.
- **(c) Claude Code channels.** An MCP server pushes the answer into the running session. A research preview that needs a development flag.
- **Fallback:** the answer waits for your next message or the next turn, and the page says so.

Most sessions run in the Code tab of the Claude desktop app, with the terminal CLI second, so every option is tested in the Code tab first.

## Goals / Non-Goals

**Goals:**

- Choose how a held answer reaches an idle Claude Code session that is still open.
- Record, per option and per place, whether it works and the evidence.
- Confirm hooks and session ids behave the same in the app and the terminal.

**Non-Goals:**

- Shipping product code. The spike is throwaway.
- Building the M3 plugin. M3 gets its task list after this decision.

## Decisions

### Where Things Live

- Spike code: `spikes/m0-wake/`. Deleted once the decision is made, in the same commit as the decision record.
- Decision record: `docs/decisions/0001-wake-idle-session.md`.
- Test sessions are started from the desktop app and driven from the coordinating session.

### Spike Steps and What Each Proves

| Step | What It Does | What It Proves or Records |
|---|---|---|
| S0.1 Harness | A tiny answer source that writes a JSON answer to a file or FIFO on demand and logs when it was sent and when it was received. Any language. | Gives every later step a measurable send and receive time. |
| S0.2 Hooks in both places | In a Code-tab session and in a terminal session, install a throwaway plugin with SessionStart, PostToolUse, Stop (`decision: block`) and UserPromptSubmit hooks that inject `additionalContext`. | Records whether each hook fires and whether the injected text reaches the model; whether `CLAUDE_CODE_SESSION_ID` is set for hooks and for Bash; whether the session id stays the same across `--resume`, `/clear` and compaction, in both places; how `stop_hook_active` behaves. |
| S0.3 Option (a): a mod | Use the `plugin-authoring` skill to build a mod that submits a one-line prompt into an idle session. | Records whether it works in the Code tab, which Claude Code version it needs, and whether sessions opened earlier need a reload. |
| S0.4 Option (b): a background wait | The agent starts a background command that exits when an answer is held, and the harness then wakes the agent. | Records whether the wake happens, the latency, and what happens if the session closes first. The answer must still be held. |
| S0.5 Option (c): channels | A minimal MCP server with the channel capability pushes a notification. | Records whether it works in the Code tab and in the terminal, and which flag it needs. |
| S0.6 Resuming an app session | Run `claude --resume <id> --print` on a session the app owns, once with the app open and once with it closed. | Records whether the app's view stays consistent, and which process and session files show that the session is live. (M4's reopen runner depends on this.) |
| S0.7 Decide | Pick the option that delivered to an idle open Code-tab session in under 5 s, 20 times in a row. If none qualifies, record the fallback: the answer waits for your next message or the next turn. | Writes the decision record, then updates M3 and the design doc's "Delivery to Claude Code" section. |

### Decision Rule

- **Qualifies:** delivers to an idle open Code-tab session in under 5 s, 20 times in a row.
- **None qualifies:** the fallback is recorded and accepted (design doc, M0 "done when").

### Acceptance

- The decision record has a results table for each option and each place it was tried.
- The spike folder is deleted in the same commit.

## Risks / Trade-offs

- [Option (a) depends on the Claude Code version and on mods being enabled] → S0.3 records the version and whether earlier sessions need a reload.
- [Option (c) is a research preview behind a flag] → S0.5 records the flag; the decision record weighs it.
- [Session ids might change across `--resume`, `/clear` or compaction] → S0.2 records it in both places; M3's session tracking follows what it finds.
- [Resuming an app-owned session might clash with the app] → S0.6 records it before M4 relies on `claude --resume`.

## Migration Plan

None. Nothing ships; the spike folder is deleted.

## Open Questions

None beyond what the spike records. Its findings feed M3 and, for S0.6, M4.

## Review Record

M0 was reviewed as part of the whole build plan (rounds 1–4; round 1 added the M0 session-id stability checks). The full table, including rounds 5–8 (the OpenSpec conversion and the branch reviews), is in `openspec/changes/archive/2026-12-03-add-core-service/design.md` under Review Record.
