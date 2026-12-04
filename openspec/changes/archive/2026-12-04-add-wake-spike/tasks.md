# Tasks: Add Wake Spike (M0)

Review tier: T1 throughout (throwaway spike plus a decision record; no product code).

## 1. Harness

- [x] 1.1 S0.1: build a tiny answer source in `spikes/m0-wake/` (any language) that writes a JSON answer to a file or FIFO on demand and logs when it was sent and when it was received; verify by sending one answer and seeing both timestamps in the log (Python script `answer.py`: send, wait, take and log; one round trip logged at 70 ms)

## 2. Hooks and Session Ids

- [x] 2.1 S0.2: in a Code-tab session and in a terminal session, install a throwaway plugin from `spikes/m0-wake/` with SessionStart, PostToolUse, Stop (`decision: block`) and UserPromptSubmit hooks that inject `additionalContext`; verify by recording, in both places, whether each hook fires and whether the injected text reaches the model (all four fire and reach the model in both; terminal checked with `claude -p`; see decision 0001)
- [x] 2.2 S0.2: record whether `CLAUDE_CODE_SESSION_ID` is set for hooks and for Bash, in both places (set in both, equal to stdin `session_id`; undocumented)
- [x] 2.3 S0.2: record whether the session id stays the same across `--resume`, `/clear` and compaction, in both places (same across `--resume` and compaction, new on `/clear`; compaction not testable from outside a Code-tab session)
- [x] 2.4 S0.2: record how `stop_hook_active` behaves (`false` on a first stop, `true` on the stop right after a block)

## 3. Wake Options

- [x] 3.1 S0.3 option (a): use the `plugin-authoring` skill to build a mod that submits a one-line prompt into an idle session; record whether it works in the Code tab, which Claude Code version it needs, and whether sessions opened earlier need a reload (works: 20/20 under 5 s on the second set; Claude Code 2.1.334 in the app; hot-loaded with no reload; the development mod stopped after `/clear`)
- [x] 3.2 S0.4 option (b): have the agent start a background command that exits when an answer is held, with the harness then waking the agent; record whether the wake happens, the latency, and what happens if the session closes first (the answer must still be held) (20/20 at 1.3–1.7 s; the answer stayed held when the session closed first)
- [x] 3.3 S0.5 option (c): build a minimal MCP server with the channel capability that pushes a notification; record whether it works in the Code tab and in the terminal, and which flag it needs (terminal only, with `--dangerously-load-development-channels`; the Code tab ignores the pushes)

## 4. Resuming an App Session

- [x] 4.1 S0.6: run `claude --resume <id> --print` on a session the app owns, once with the app open and once with it closed; record whether the app's view stays consistent, and which process and session files show that the session is live (open: the transcript forks; stopped: the app picks up the turn; live sessions are listed in `~/.claude/sessions/<pid>.json`)

## 5. Decide

- [x] 5.1 S0.7: pick the option that delivered to an idle open Code-tab session in under 5 s, 20 times in a row; if none qualifies, record the fallback (the answer waits for your next message or the next turn) ((a) and (b) qualified; the owner picked (b) on 12/3/2026)
- [x] 5.2 Write `docs/decisions/0001-wake-idle-session.md` with a results table for each option and each place it was tried; verify every option (a), (b), (c) has a row for the Code tab and the terminal
- [x] 5.3 Update M3 in `docs/roadmap.md` and the "Delivery to Claude Code" section of `docs/specs/2026-12-03-agent-office-design.md` to match the decision; verify both name the chosen option or the fallback
- [x] 5.4 Delete `spikes/m0-wake/` in the same commit as the decision record; verify `spikes/m0-wake/` is absent at that commit
- [x] 5.5 Before archive, delete the requirement for the branch not chosen in `specs/session-wake/spec.md` (keep "Wake an Idle Open Session When a Mechanism Is Chosen" or "Honest Fallback When the Decision Names the Fallback", not both); verify `openspec validate add-wake-spike --strict` still passes (done on the M3 plan branch: fallback removed and "Hook Delivery Points" updated to M3's design)

## Workflow Follow-Up

- Write the M3 task plan (`add-claude-code-plugin`) from the decision.
- Archive this change together with `add-claude-code-plugin` (M3), not on its own: M3 implements the `session-wake` requirements this change de-risks.
