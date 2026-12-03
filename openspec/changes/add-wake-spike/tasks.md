# Tasks: Add Wake Spike (M0)

Review tier: T1 throughout (throwaway spike plus a decision record; no product code).

## 1. Harness

- [x] 1.1 S0.1: build a tiny answer source in `spikes/m0-wake/` (any language) that writes a JSON answer to a file or FIFO on demand and logs when it was sent and when it was received; verify by sending one answer and seeing both timestamps in the log (Python script `answer.py`: send, wait, take and log; one round trip logged at 70 ms)

## 2. Hooks and Session Ids

- [ ] 2.1 S0.2: in a Code-tab session and in a terminal session, install a throwaway plugin from `spikes/m0-wake/` with SessionStart, PostToolUse, Stop (`decision: block`) and UserPromptSubmit hooks that inject `additionalContext`; verify by recording, in both places, whether each hook fires and whether the injected text reaches the model
- [ ] 2.2 S0.2: record whether `CLAUDE_CODE_SESSION_ID` is set for hooks and for Bash, in both places
- [ ] 2.3 S0.2: record whether the session id stays the same across `--resume`, `/clear` and compaction, in both places
- [ ] 2.4 S0.2: record how `stop_hook_active` behaves

## 3. Wake Options

- [ ] 3.1 S0.3 option (a): use the `plugin-authoring` skill to build a mod that submits a one-line prompt into an idle session; record whether it works in the Code tab, which Claude Code version it needs, and whether sessions opened earlier need a reload
- [ ] 3.2 S0.4 option (b): have the agent start a background command that exits when an answer is held, with the harness then waking the agent; record whether the wake happens, the latency, and what happens if the session closes first (the answer must still be held)
- [ ] 3.3 S0.5 option (c): build a minimal MCP server with the channel capability that pushes a notification; record whether it works in the Code tab and in the terminal, and which flag it needs

## 4. Resuming an App Session

- [ ] 4.1 S0.6: run `claude --resume <id> --print` on a session the app owns, once with the app open and once with it closed; record whether the app's view stays consistent, and which process and session files show that the session is live

## 5. Decide

- [ ] 5.1 S0.7: pick the option that delivered to an idle open Code-tab session in under 5 s, 20 times in a row; if none qualifies, record the fallback (the answer waits for your next message or the next turn)
- [ ] 5.2 Write `docs/decisions/0001-wake-idle-session.md` with a results table for each option and each place it was tried; verify every option (a), (b), (c) has a row for the Code tab and the terminal
- [ ] 5.3 Update M3 in `docs/roadmap.md` and the "Delivery to Claude Code" section of `docs/specs/2026-12-03-agent-office-design.md` to match the decision; verify both name the chosen option or the fallback
- [ ] 5.4 Delete `spikes/m0-wake/` in the same commit as the decision record; verify `spikes/m0-wake/` is absent at that commit
- [ ] 5.5 Before archive, delete the requirement for the branch not chosen in `specs/session-wake/spec.md` (keep "Wake an Idle Open Session When a Mechanism Is Chosen" or "Honest Fallback When the Decision Names the Fallback", not both); verify `openspec validate add-wake-spike --strict` still passes

## Workflow Follow-Up

- Write the M3 task plan (`add-claude-code-plugin`) from the decision.
- Archive this change together with `add-claude-code-plugin` (M3), not on its own: M3 implements the `session-wake` requirements this change de-risks.
