# Design: Spike Session Push

## Context

See `proposal.md` for why. Today's wake, from [decision 0001](../../../docs/decisions/0001-wake-idle-session.md) and the [Claude Code binding](../../../docs/architecture/bindings/agent-host/claude-code.md): the agent keeps `agent-office wait` running in the background; it exits when its session has held answers, and Claude Code wakes the agent when a background task ends. `wait` never claims, so it can't race the hooks.

What Claude Code's docs say about the inbox ([cross-session messaging](https://code.claude.com/docs/en/cross-session-messaging.md), [environment variables](https://code.claude.com/docs/en/env-vars.md), [settings](https://code.claude.com/docs/en/settings-reference.md#crosssessioninbound), read 12/21/2026 against Claude Code 2.1.353):

- **Address and token.** Each session binds its own inbox socket before any hook runs and exports its path as `CLAUDE_CODE_MESSAGING_SOCKET` and a token as `CLAUDE_CODE_MESSAGING_TOKEN`, to hooks and to Bash. A connection's first line may be `{"type":"auth","token":"<token>"}` (optional on macOS). A script may post to its own session's socket.
- **Delivery.** An idle session starts a new turn with the message; a busy one reads it between tool calls. A message is delivered, held for approval, or refused. Receivers rate-limit repeats per sender and queue at most 50 accepted messages.
- **Permission classes.** Sessions are grouped into those that bypass permission prompts and those that prompt. A prompting receiver delivers every message, holding one only when the sender says it bypasses. **A bypassing receiver holds every message for approval unless the sender says it bypasses too**, and a sender that can't be verified asserts no class, so its messages are held. The desktop app can't show the approval dialog, so a held message waits until `dialogExpiry` (default 5 minutes). The user setting `crossSessionInbound` (`accept`, `hold`, `refuse`) overrides this; it is read from managed settings, `--settings` and user settings only, not from a project or a folder.
- **Own processes.** With no `crossSessionInbound` value, a receiver delivers a message it can verify came from its own child processes. On macOS it checks the process while the posting process is still running, and checks the token once that process has exited. A long-running service that isn't the session's child may therefore be treated differently from a short-lived poster that exits at once; the spike tries both shapes.
- **Not documented:** the message format after the auth line beyond plain text, whether a program that isn't a session or its child may send, whether the path changes on `/clear`, resume or restart, and how the token behaves over time.

What this session found on 12/21/2026:

- **The Code tab runs Claude Code through the Agent SDK** (`CLAUDE_CODE_ENTRYPOINT=claude-desktop`, `CLAUDE_AGENT_SDK_VERSION=0.3.353`). Plugin monitors never start in SDK sessions ([#116697](https://github.com/anthropics/claude-code/issues/116697)), so the plugin-monitor idea is very likely dead in the Code tab.
- **Hooks see the desktop's id** for the session, `CLAUDE_CODE_HOST_SESSION_ID` (the `local_…` id the app's session tools use).
- **A desktop broadcast reached a bypass-mode Code-tab session.** It was sent through the app's own session messaging by another bypass-mode session, which fits the rule above: bypass to bypass is delivered. It says nothing yet about a sender that isn't a session.

So the deciding unknowns are the format, whether an outside sender holding the session's own token is delivered to a bypass-mode Code-tab session, and how the address lives.

## Goals / Non-Goals

**Goals:**

- Find out whether a program that isn't a Claude session can wake an idle session through its inbox, in the Code tab (default and bypass mode) and the terminal, and how the address and token live across `/clear`, close, resume and a closed session.
- Find out whether the fallback's message route works: the desktop app's own session messaging, targeted by desktop id, from one session to another.
- Confirm in one look that plugin monitors don't start in the Code tab.
- Give the owner the evidence to pick direct push or surgical reconnect, recorded as decision 0002.

**Non-Goals:**

- Shipping product code. Nothing under `crates/`, `web/`, `macos/` or `plugin/` changes.
- Designing the follow-up, the "is this session listening?" display, or the "Open in Claude" link (each is its own roadmap item).
- Reading Claude Code's code. It isn't open source, and the spike learns only what its own documented interfaces and its own traffic show.

## Global Constraints

- **Versions:** Claude Code 2.1.353 at planning. The spike records the version the Code tab runs and the terminal's version for each run.
- **A use case works or doesn't** (D4). Each is tried 3 times; it works only if all 3 do. Each try records `turn_ms`, from sending to the first hook line of the turn it started (UserPromptSubmit, PreToolUse or Stop), and `ack_ms`, to the agent's acknowledgement, with an outcome of `woke+acked`, `woke-no-ack`, `woke-slow`, `held`, `refused` or `no-wake` (`tries.py` also writes `send-error` when the push fails and `not-idle` when the session never went idle). A wake under 5 s counts; a turn after 5 s but within the 10 s timeout is `woke-slow`, which doesn't count; `woke-no-ack` is a model slip, not a failed wake. A try starts only after the session has been idle 3 s since its last Stop.
- **The message:** `ring <run>-<n>`, plain text, sent by `push.py`. The test agent answers by running `ack.py <run>-<n>`, which logs `<session> <run>-<n> <received_ms>` to `state/acks.txt`, taking the session from `CLAUDE_CODE_SESSION_ID`.
- **Close:** the app's stop action (the session tools' stop, else the app's Stop); proven by the process named in that session's record under `<records folder>/sessions/` exiting. If it hasn't exited 10 s after stop, the session is archived instead, and the record says which.
- **Permission mode** is recorded at the start of every use case. The driving agent never changes a session's permission mode; the owner switches it when asked.
- **Tokens are secrets.** The spike hooks write each session's socket path and token to `state/inbox/<session>.json`, and append each token they haven't seen to `state/tokens.txt`, both mode 0600, in the git-ignored `state/` folder. Nothing else holds a token: not logs, CSVs, notes, commits, pages or chat, and the driving agent never prints or reads one. Token changes are compared by the first 8 characters of their sha256. A plugin installed from a marketplace runs from Claude Code's cache, so the hooks read the state folder's path from `state_path.txt`, written into the plugin before install and git-ignored. `scan.py` checks the branch's history (`git log -p origin/main..HEAD`) and every file `git ls-files --cached --others --exclude-standard spikes/` lists (so not the ignored `state/`) against every token in `tokens.txt`, printing only a count; it runs in 1.1, 3.1 and 6.3, before `state/` is deleted.
- **No impersonation.** `push.py` sends only the auth line with the receiving session's own token and the message text. It never sends a permission class, sender name or reply address it doesn't own, even if U0's capture shows such fields; `notes.md` lists the captured fields left out.
- **Held messages don't leak.** A held message can be delivered later if the session's mode changes. After any `held` outcome, that session is closed and not reused.
- **No absolute local paths or full session ids in git.** Committed results show session ids by their first 8 characters and the home folder as `~`. `git log -p origin/main..HEAD | grep -cE '/Users/[A-Za-z0-9._-]+/'` prints 0.
- **No real pages, no notifications, no user-setting changes.** The harness never touches the agent-office service. The spike never changes the owner's user settings (`crossSessionInbound` included): the marketplace is added and the plugin installed with `--scope local` from the scratch folder, and a sha256 of `~/.claude/settings.json` saved in 1.3 is compared in 6.3 (on a mismatch, the changed keys are listed and none may be the spike's). If a use case can only pass with a settings change, it stops and asks (D9).

## Decisions

Owner picks are from the plan page `spike-monitor-wake-plan`, rounds 3 and 4, 12/21/2026.

### D1: A Throwaway Harness (Owner, 12/21/2026)

The spike sends its own `ring` messages; it never uses the agent-office service or real pages. One suspect per failure, and nothing can notify the owner.

### D2: No asyncRewake Fallback (Superseded, 12/21/2026)

Round 3's pick ("test `asyncRewake` only if the monitor misses the bar") is superseded by D7: the fallback is now surgical reconnect, and `asyncRewake` hooks have reported desktop hangs ([#102635](https://github.com/anthropics/claude-code/issues/102635), [#117017](https://github.com/anthropics/claude-code/issues/117017)). Not tested.

### D3: The Inbox Is the Subject (Reversed, 12/21/2026)

In round 3 the owner picked leaving the inbox out, on my recommendation that bypass-mode sessions hold its messages. In round 4, given that a desktop broadcast reached a bypass-mode session and that hooks can see each session's address, the owner picked direct push (D7), which makes the inbox the spike's main subject. Channels stay out (they need a launch flag and failed in the Code tab in M0).

### D4: Each Use Case Works or Doesn't (Owner, 12/21/2026)

The owner: "This should either work or not and we don't need to do a whole bunch of wakes." Each use case is tried 3 times; no 20-in-a-row bar.

### D5: Test Sessions (Owner, 12/21/2026)

A scratch folder outside the repo, the spike plugin at local scope for that folder, and Opus 5.5, the owner's usual model. The driving agent starts, stops and archives Code-tab test sessions with the app's session tools (computer use as fallback) and drives the terminal session through `tmux`. If local scope doesn't load in the Code tab, the spike stops and asks before user scope.

### D6: No Long-Idle Check (Owner, 12/21/2026)

### D7: Direct Push, With Surgical Reconnect as the Fallback (Owner, 12/21/2026; Amended by D10)

Build direct push if an outside program can wake an idle session through its inbox in the Code tab, in default and bypass mode, with the address recoverable after `/clear` and resume. Otherwise build surgical reconnect, through whichever route the spike shows works (the inbox, or the desktop app's session messaging from a skill in one of the owner's sessions).

### D8: The Listening Display Is Its Own Change (Owner, 12/21/2026)

Showing on each page and in Waiting on You whether the owning session is listening is planned as its own small change, with sketches first. "Open a page's session in Claude" is a separate roadmap item too (owner, 12/21/2026). Neither is in this change.

### D9: Learning the Format, and a Held Message (Owner, 12/21/2026)

Confirmed at plan approval (plan page round 5): documented shape first, then capture; a hold is recorded and becomes a question on the results page, with no settings change during the spike.

- **The format** isn't documented beyond the auth line and plain text. The spike first tries the documented shape: the test agent runs a short script from its own Bash that posts the auth line and `ring` text to its own `$CLAUDE_CODE_MESSAGING_SOCKET` (U0a). If that wakes the session, that shape is the format. If not, a test session sends a message with its own messaging tool to a socket `listen.py` owns (U0b), and the harness records what arrives. The format goes in `state/format.json`, which `push.py` reads. If neither works, the spike records that the format can't be learned from documented means, marks U2 to U7 "Not run: format unknown", and runs only the fallback's route (U8).
- **A pass that leans on the own-child rule:** if U3 passes, the decision page says it relies on Claude Code treating the service's sends like a session's own scripts, which is part of D9's security cost.
- **A held message:** if a bypass-mode Code-tab session holds the harness's message in both sender shapes, direct push fails in bypass mode as things stand. The spike records it and does not change `crossSessionInbound`. Whether the owner would accept `crossSessionInbound: accept` is a question for the decision page, with its security cost spelled out: any program running as the owner could type into every session, and under direct push the service would also hold every session's token in memory, so anything that can read the service's memory could do the same. The follow-up updates `security.md`'s threat model either way.

### D10: Support Both Routes (Owner, 12/21/2026)

Picked on the results page (`spike-session-push-decision`, version 2, by message: "i want both"). Two follow-up changes, each with its own plan and approval: surgical reconnect first, which worked in both modes tried (default and bypass); then direct push as an opt-in, off by default, for sessions that accept it. The background wait stays for sessions a push can't reach. Direct push did not qualify under D7 (U3 failed); the owner chose it anyway, as an opt-in, because other people using agent-office may run in default mode. The push plan must settle how agent-office knows a session's permission mode, because a knock held in bypass mode looks like a success to the sender.

## Use Cases

| Case | What It Tries | Works When |
|---|---|---|
| U0 Format | U0a: the test agent starts its own script, which waits 5 s in the background (so the session is idle), then posts the auth line and `ring` text to its own socket; U0b, only if U0a doesn't wake it: a test session sends a message to `listen.py`'s socket | U0a wakes the session, or U0b records the lines and fields; the format is written to `state/format.json` |
| U1 Monitor | A Code-tab session with the spike plugin's monitor | Recorded either way: whether a monitor process starts within 30 s of the first Stop |
| U2 Code tab, default mode | `push.py` posts to an idle session's inbox with its token, once exiting right after sending and once lingering 30 s (`--linger`), 3 tries each | 3 of 3 wake for a sender shape; both shapes recorded |
| U3 Code tab, bypass mode | The same, both shapes, after the owner switches the session to bypass | 3 of 3 wake for a sender shape; a `held` outcome is recorded with what the app shows |
| U4 Terminal | The same in an interactive `claude` in `tmux`, default mode, in each sender shape that passed U3 (or U2 if U3 held both) | 3 of 3 wake |
| U5 Mid-turn | A post while the test agent runs `sleep 20` | Recorded: read between tool calls, a second turn, or lost |
| U6 Address life | `/clear`, then close and resume, in the Code tab and the terminal, in the same shapes as U4 | The hooks report the address and token after each, and a post to the reported address wakes the session; if the address changed, a post to the old one fails within 2 s, else it is recorded as unchanged |
| U7 Closed session | A post to a closed session's last address, in the same shapes as U4 | Fails within 2 s with an error, and nothing waits |
| U8 Desktop messaging | The driving session, in its recorded mode, messages an idle test session by desktop id, with the app's session tools; the test session in default mode, then bypass | 3 of 3 wake in each receiver mode; the result holds for senders in the recorded mode (a reconnect skill would run in one of the owner's sessions, usually bypass) |
| U9 What is seen | From U2 and U8 | The text and sender label the agent receives, and what the Code tab shows the owner, are recorded |

Direct push qualifies when U0, U2, U3 and U6 work in the Code tab with the same sender shape and U7 fails cleanly; the follow-up uses that shape (a long-running sender, or a short-lived helper the service starts per message). Surgical reconnect qualifies when U8 works, or when U2, U3 and U6 do. If neither qualifies, the outcome is to keep the background wait. The terminal (U4, U6) is recorded for all three.

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Harness | Nothing | `spikes/session-push/.gitignore` (`state/`, `plugin/state_path.txt`, `__pycache__/`), `harness/` (`push.py`, `listen.py`, `ack.py`, `tries.py`, `scan.py`, `self_post.py`), a placeholder `state/format.json`, `plugin/` (manifest, `hooks/hooks.json`, `log_hook.py`, `monitors/monitors.json`, `bell.py`), the one-plugin marketplace at `spikes/session-push/.claude-plugin/marketplace.json` (a marketplace's plugin source must start with `./` and may not contain `..`, so the spike folder is the marketplace root and the source is `./plugin`), the scratch folder's `CLAUDE.md` and `.claude/settings.local.json`, `results/plugin-list-before.txt`, `results/marketplace-list-before.txt` |
| 2 Format and Code tab | Group 1 | `state/format.json`, `results/notes.md` (Format, Monitor, Code Tab, What Is Seen), `results/u2.csv`, `results/u3.csv`, `results/u5.csv` |
| 3 Lifecycle | Groups 1 and 2 | `results/notes.md` (Address Life, Closed Session), `results/u6.csv`, `results/u7.csv` |
| 4 Terminal | Groups 1 and 2 | `results/u4.csv`, `results/notes.md` (Terminal) |
| 5 Desktop messaging | Group 1 | `results/u8.csv`, `results/notes.md` (Desktop Messaging) |
| 6 Decide | Groups 2 to 5 | `docs/decisions/0002-wake-by-session-push.md`, `docs/decisions/README.md`, `docs/roadmap.md`; removes `spikes/session-push/`, the spike plugin, the state and scratch folders |

## Review Focus

- The record reports what was seen, with the CSV numbers, not what the docs promise.
- Every use case has a result per place tried, or a stated reason it wasn't tried.
- No token appears anywhere outside `state/inbox/`; no absolute local path or full session id in the branch's history.
- No product file changed; the spike folder is gone at the decision commit; the plugin and marketplace lists match their state before by name and scope; the owner's user settings are unchanged.

## Risks / Trade-offs

- [The format may not be learnable from documented means] → U0a tries the documented shape first, U0b captures; failing both, the spike falls back to U8 only (D9).
- [The service isn't the session's child] → U2 and U3 try a lingering sender as well as one that exits at once, so the result says which shape a follow-up must use.
- [A bypass-mode receiver may hold the harness's message] → recorded as a result, not worked around; the decision page puts `crossSessionInbound: accept` to the owner with its cost (D9).
- [Direct push leans on an undocumented format and sender rule] → the decision record says so; a follow-up building it adds a live check that fails loudly when a Claude Code update changes it.
- [The Code tab may not load a local-scope plugin] → stop and ask before user scope (D5).
- [Test sessions load the owner's user-scope plugins and global `CLAUDE.md`; agent-office's hooks register them, and those `sessions` rows are never pruned (Known Gaps)] → listed in `notes.md`; a handful of test sessions is accepted.
- [Usage] → about 30 short turns on Opus 5.5.

## Assumptions

- The background `wait` keeps working until a follow-up replaces it.
- The desktop app's session tools can message, stop and archive test sessions this session starts.

## Migration Plan

None. Nothing ships; the spike, state and scratch folders and the spike plugin are removed.

## Deviations From the Plan

- **Message format:** `format.json` gained a third body, `user-message`, because the captured message is nested. It held only structural fields and the text.
- **1.3:** in the repo, the plugin list showed the spike plugin as disabled at local scope, where the check expected it not to be listed. It was never loaded there.
- **3.1:** the typed `/clear` in the Code tab was followed at once by a mode switch, and no push was tried after it.
- **5.1:** U8 reused session B instead of a fresh session, and its first bypass-mode message arrived when that session had no address.
- **6.3:** the saved plugin and marketplace lists held account ids, so they were removed from the unpushed history. They were compared from a local copy: names and scopes match, and the differences were claude.ai plugins updating themselves. The user settings file was unchanged.
- **Model:** the test session in the Code tab moved from Opus 5.5 to Opus 5.6 partway through U6.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1–5 | Fresh general-purpose reviewer, then confirmation passes | Rounds on the earlier plugin-monitor plan (as `spike-monitor-wake`): local paths in logs, shared state for a cached plugin, run-keyed acks, a defined Close, wake measured apart from model slips, full clean-up, `tmux` for the terminal, permission mode per set, and an early stop that still covered every criterion | Carried into this plan where they still apply: state folder and `state_path.txt`, Close, permission mode per case, outcomes, clean-up, `tmux`, the path check |
| — | Owner, plan page rounds 3 and 4 (12/21/2026) | Fewer tries per case; a simpler surgical reconnect; visible links between pages and sessions | Rewritten as `spike-session-push` around direct push with surgical reconnect as the fallback (D3, D4, D7, D8) |
| 6 | Fresh general-purpose reviewer | 7: the own-child rule left out, so U3 tested one sender shape; captured fields could fake a sender; U0 gave up before trying the documented shape; group 1 needed a group 2 result; the marketplace add would write user settings; the token check couldn't prove itself; U8 ignored the sender's class | Own-child rule quoted and both sender shapes tried (exiting, lingering); No Impersonation rule; U0a documented shape first, U0b capture second; `state/format.json` template; `--scope local` and a settings sha256; `tokens.txt`, `scan.py` with counts only, sha256 prefixes; sender mode recorded in U8. Minors: U6 when the address is unchanged, a third outcome (keep the wait), D9's security cost and `security.md`, held messages don't leak, no `agent-office wait` in test sessions, `pgrep` in clean-up, roadmap summary and row |
| 7 | Same reviewer, confirmation pass | 3: U6, U7 and U4 named no sender shape; `scan.py` would find tokens in the ignored folder meant to hold them; U0a posted mid-turn, so a working format could read as a failure | Each runs the shapes that passed U3 (or U2); `scan.py` covers history plus `git ls-files --others --exclude-standard`, with a positive control; `self_post.py` posts 5 s after the session goes idle. Minors: the `state_path.txt` sentence moved back, U8's order and sender mode, `--linger` in `tries.py`, the own-child note for D9, a settings check that tolerates the app's own writes |
| 8 | Same reviewer, confirmation pass | None; 1 minor (U8's sender wording) | Applied. No further material findings |
| Branch 1 | Fresh general-purpose reviewer (T1) | 3: the hand-done reconnect's count left out sessions that weren't running; the typed `/clear` in the Code tab was stated as proven; ticked tasks differed from what was done, with no surviving note | 0002 corrected; Deviations From the Plan added. Minors: sender-shape wording, resume timing, confirmation counts, D7's bar, the reconnect's untested half, a U9 row, 0001's wording |
| Branch 2 | Same reviewer, confirmation pass | None; 1 minor (where the terminal's U9 row was seen) | Seen on the terminal test session's own screen; kept. No further material findings |
