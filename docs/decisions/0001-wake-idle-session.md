# 0001: Waking an Idle Open Session

Status: Decided 12/3/2026 (owner's pick)
Date: 12/3/2026
Change: `openspec/changes/archive/2026-12-04-add-wake-spike/` (M0)

## TL;DR

- **Two options pass the bar in the Code tab:** (a) a Claude Code mod and (b) a background `wait` command. Each delivered 20 answers in a row to an idle, open Code-tab session in under 5 s. (b) was faster and steadier (1.3–1.7 s); (a) took 1.7–2.2 s, with one cold-start round at 6.1 s in its first set.
- **(c) channels didn't wake the session in the Code tab.** The app runs the channel server, but the session ignored its pushes; waking needs a flag that only a terminal command line can pass. In the terminal (c) works.
- **Hooks behave the same in the Code tab and the terminal.** All four fire, their injected text reaches the model, and `CLAUDE_CODE_SESSION_ID` is set for hooks and Bash.
- **The session id changes on `/clear`**, in both places. It stays the same across `--resume` in both places, and across compaction in the terminal (not tested in the Code tab).
- **Resuming a session the app has open forks it.** Both clients write to one transcript; the app doesn't see the resumed turn, and its next turn starts a second branch.
- **Decision:** (b), the background `wait` command, chosen by the owner on 12/3/2026.

## Hooks and Session Ids (S0.2)

| Check | Code Tab | Terminal |
|---|---|---|
| SessionStart, PostToolUse, Stop, UserPromptSubmit fire | Yes, all four | Yes, all four |
| Injected `additionalContext` reaches the model | Yes, every marker | Yes, every marker |
| Stop `decision: block` keeps the turn going | Yes | Yes |
| `stop_hook_active` | `false` on the first stop, `true` on the stop right after a block | Same |
| `CLAUDE_CODE_SESSION_ID` set for hooks | Yes, equal to stdin `session_id` | Yes, equal to stdin `session_id` |
| `CLAUDE_CODE_SESSION_ID` set for Bash | Yes | Yes |
| Id across `--resume` | Same id; SessionStart `source` is `resume` | Same id; `source` is `resume` |
| Id across `/clear` | **New id**; SessionStart `source` is `startup` | **New id**; `source` is `clear` |
| Id across compaction | Not tested (no way to trigger it from outside the session) | Same id; `source` is `compact` |

In the terminal, the hook-firing rows used `claude -p`; the `/clear` and compaction rows used an interactive session. `CLAUDE_CODE_SESSION_ID` is not in Claude Code's documentation; the hook's stdin `session_id` is. They matched in every run.

## Wake Options (S0.3–S0.5)

The 20-in-a-row bar applies to the Code tab; terminal rows ran 5 rounds each to save usage. Measured from the moment the answer was held until the agent read it, against an idle session, 3 s after its last turn ended. Claude Code 2.1.334 in the Code tab (the app's own copy) and 2.1.335 in the terminal.

| Option | Place | Works | 20 in a Row Under 5 s | Latency | Notes |
|---|---|---|---|---|---|
| (a) Mod | Code tab | Yes | Yes (second set: 20/20) | 1.7–2.2 s; first set 19/20, round 1 at 6.1 s | Polls a doorbell file every 100 ms, then submits a one-line prompt. Loaded as a development mod with hot reload, with no restart. After `/clear` the mod no longer fired and answers stayed held. |
| (a) Mod | Terminal | Yes | Not run (5 rounds: 5/5) | 2.5–3.2 s | Loaded with `--plugin-dir`. Still fired after `/clear` (2/2), so the Code-tab failure after `/clear` likely comes from the development-mod folder being tied to the old session id, not from mods as such. |
| (b) Background `wait` | Code tab | Yes | Yes (20/20) | 1.3–1.7 s | The agent runs `wait` in the background; when it exits, Claude Code wakes the agent. The wake reaches UserPromptSubmit 55–100 ms after the answer is held. When the session closed first, `wait` died with it and the answer stayed held. |
| (b) Background `wait` | Terminal | Yes | Not run (5 rounds: 5/5) | 2.5–3.6 s | Woke every time; the close-first case was tested in the Code tab only. |
| (c) Channels | Code tab | No | n/a | n/a | The app starts the channel server and it pushes, but the session ignores the push (2 of 2 answers stayed held). Waking needs `--dangerously-load-development-channels`, which a Code-tab session can't be given. |
| (c) Channels | Terminal | Yes | Not run (5 rounds: 4/5) | 2.1–2.9 s; first push 10.5 s | Needs `--dangerously-load-development-channels server:<name>` and a warning answered when the session starts. Claude Code's documentation says channels work in interactive sessions only. |

## Resuming an App Session (S0.6)

| Case | Result |
|---|---|
| `claude --resume <id> --print` while the app has the session open | Runs, keeps the id, and appends its turn to the same transcript. The app's copy never sees that turn; its next turn chains from the earlier parent, so the transcript holds two branches. No lock or warning. |
| Same, after the session's process has stopped | Runs and appends. On its next turn the app reloads from the transcript and sees the resumed turn. |

How to tell a session is live: each running session writes `~/.claude/sessions/<pid>.json` with its `sessionId`, `cwd`, `status` (for example `idle`), `version` and `entrypoint` (`claude-desktop` for the Code tab). A process with that pid alive means the session is open. This file is undocumented, so M4 should also check the transcript's last change, as the design already says. Nothing stops a second client from resuming a live session.

## Decision

**(b) Background `wait`.** The owner picked it on 12/3/2026 from (a) and (b), the two options that met the bar in the Code tab.

- It was the fastest and steadiest in the Code tab. In the terminal all three were close (about 2.1–3.6 s, after (c)'s first push), with (b) slightly behind (a).
- It needs only hooks, the CLI and Claude Code's own background tasks: no mod and no flag.
- Waking when a background task ends is documented only for `-p`. It works in the Code tab and the terminal today, and the hooks still deliver answers if it ever stops working.

(a) stays the alternative if (b) breaks. (c) is out, because the Code tab ignores channel pushes.

## Consequences

- **M3 wake (S3.3):** the skill tells the agent to keep `agent-office wait` running in the background for its session. When it exits, the agent runs `take`, acts on the answers, and starts the wait again before ending its turn. `wait` never takes an answer, so it can't race the hooks.
- **Keeping a wait open:** M3 adds a record of which sessions have a `wait` connected (M1's `wait` keeps none). If a session has none when its turn ends, the Stop hook blocks once and tells the agent to start one.
- **When no wait is running** (for example before the first turn of a new conversation ends), the answer stays held until your next message or the next turn, and the hooks deliver it then.
- **Hooks:** all four (SessionStart, PostToolUse, Stop, UserPromptSubmit) can be relied on in both the Code tab and the terminal.
- **Session id:** `CLAUDE_CODE_SESSION_ID` (and the hook's stdin `session_id`) names the session in both places. `/clear` starts a new id, and in the Code tab nothing marks it as a clear. Answers held for the old id stay held under it. M3's plan must say what happens to them.
- **M4 unattended reopen:** resuming a session that's still open forks its transcript without warning, so M4's guard (no live process, no transcript change in the last 20 s) is required, not optional. `~/.claude/sessions/<pid>.json` shows which sessions are live.
