# Spike Session Push: Notes

Claude Code 2.1.353, desktop app Code tab, Opus 5.5. Session ids shortened to 8 characters.

## Setup

- Spike plugin and marketplace installed with `--scope local` from the scratch folder. In the repo, `claude plugin list` shows the plugin as disabled at local scope (listed, not loaded); in the scratch folder it is enabled.
- `~/.claude/settings.json` sha256 unchanged after the install.

## Monitor (U1)

- Test session A (3a93bdb8, default mode) started; all four hooks fired (SessionStart, UserPromptSubmit, PreToolUse, Stop) and reported a messaging socket and token.
- `bell.py` never started: no `monitor-env.log`, no `bell.py` process. **A plugin monitor with `when: "always"` does not start in a Code-tab session**, matching the SDK report (#116697).

## Format (U0)

- **U0a (documented shape, plain text after the auth line): no wake.** `self_post.py u0-1` posted 2.7 s after the session's Stop, with no error and an empty reply, and no turn started in 40 s.
- **U0b (capture): worked.** Test session A's own SendMessage accepted a `uds:` address and sent one line to `listen.py`, with no auth line. The fields (values masked; the plain ones matched by sha256): `msgV` = 1, `msg_id` (a UUID), `type` = `user`, `message` = `{"role": "user", "content": <text>}`, `priority` = `next`, `from`, `config_dir_id`.
- **Format used:** `{"body": "user-message"}`: the auth line with the receiver's own token, then `{"msgV":1,"msg_id":<new uuid>,"type":"user","message":{"role":"user","content":<text>}}`. **Left out:** `from` and `config_dir_id` (sender identity) and `priority`. Checked with one send to `listen.py` (u0-3).
- Deviation from the plan: `format.json`'s schema gained a third body, `user-message`, because the captured shape is nested; it still carries only structural fields and the text.

## Code Tab (U2)

- Default-mode receiver, harness sender, 6 of 6 `woke+acked`: exiting sender 25–28 ms to a new turn, lingering sender (30 s) 26–28 ms; acks 1.7–2.4 s after the send.

## What Is Seen (U9)

- **Agent side:** each knock arrives as a user turn opening "Another Claude session sent a message:", then the bare text, then the usual note that a peer can't grant escalation. Unlike a desktop-app message, it has no `cross-session-message` wrapper and no `from` or `from-name`, so no sender label.

## Mid-Turn (U5)

- 3 of 3 handled: a knock sent about 3 s into a 20 s `sleep` was taken up when the tool finished, as a new prompt in the same turn (UserPromptSubmit with no Stop between), and acked about 2 s later. Nothing was lost or doubled. The agent reports the mid-turn knock reached it as a system reminder while the tool ran. (One try was redone because the knock landed after the turn had ended.)

## Bypass Mode (U3)

- Test session A switched to bypass by the owner (`permissionMode: bypassPermissions` read back). 6 of 6 knocks (3 exiting, 3 lingering 30 s) connected and sent with no error and started no turn.
- **What the app shows (owner's screenshot):** a dashed entry "not delivered: it expired · Message from another session", with "This session bypasses permissions and can't tell if the sender does. Switch to a mode that asks first to let messages through." Nothing was approved or changed to get past it.
- **All six seen:** the screenshot shows the first knock's entry; the owner then counted 6 such entries in session A.
- So the hold is about the sender's **permission mode**, not its identity: sending the receiver's own token doesn't count, and a lingering sender (still running) doesn't either. **Direct push does not work into a bypass-mode session** as things stand. The way past it (`crossSessionInbound: accept`) is a question for the decision page (D9).
- Session A is not reused after the hold.

## What Is Seen (U9), App Side

- In the Code tab a knock shows as a "Message from another session" card holding the text; the first one in a session also shows the note that a peer can't grant escalation. A held knock shows as the dashed "not delivered" entry above.
- The u5a-2 label was sent twice (the discarded try and the redo), so session A saw `ring u5a-2` twice; that is the harness, not a double delivery.

## Address Life (U6), Code Tab

Test session B, default mode, both sender shapes. `turn_ms` was 23-29 ms in all 12 tries.

| Event | Session Id | Token | Address | Old Address |
|---|---|---|---|---|
| Clear | changed (c44518c4 to 70fc8750) | changed (5bcea54f to d27c4047) | changed (d8df996d to 541f1161) | fails in 0 ms, socket file gone |
| Close and resume | same | changed (d27c4047 to b46f0d66) | changed (541f1161 to f571df01) | fails in 0 ms while closed (U7), socket file still gone after the resume |

- **Clear used the app's `clear_session` tool, not a typed `/clear`.** The tool also stopped the session's process: the old socket went away and no hook fired until the next message started a new process. **Until then the session had no address, so a push could not have reached it.** **A typed `/clear` in the Code tab did the same** (session B, typed by the owner): the address was gone and no hook had fired by the time it was checked. The owner also switched the mode to bypass right after, so the clear is the likely cause rather than a proven one; session A's address had survived its own mode switch. The next desktop message started a new session id, token and address.
- After the clear, 6 of 6 woke but none acked: the agent answered "Received ring" without running `ack.py`. Most likely it no longer had the instructions: the scratch folder's `CLAUDE.md` is not loaded by itself (the terminal agent confirmed it wasn't in its context; why was not looked into), and the clear dropped the first prompt that pointed to it. The wake itself worked.
- After the resume, 6 of 6 woke. Try 1 is `woke-no-ack` because its ack came 226 s after the send, past the 60 s limit: the agent chose to read `ack.py` first, and that call took 221 s, most likely waiting on a permission prompt (default mode).
- The test session's model changed from Opus 5.5 to Opus 5.6 between resume tries 1 and 2.

## Closed Session (U7)

- 6 of 6 knocks on the closed session's last address failed in 0 ms with `FileNotFoundError`. The sender never connected, so nothing was queued.

## Terminal (U4, U6)

Interactive `claude` 2.1.353 in `tmux`, default mode, Opus 5.5, session variables of the driving session removed first.

- **U4:** 6 of 6 woke in 28-35 ms, both sender shapes. No acks, because the agent had no instructions for `ring` (see above).
- **Typed `/clear`:** new session id, **same token and same address**, and SessionStart fired at once with no prompt. 6 of 6 woke in 27-33 ms; the 3 sent after the agent was told what to do were acked. There is no old address to fail.
- **Close and resume (`/exit`, then `--resume`):** same session id, new token and address, and SessionStart fired on resume before any prompt. 6 of 6 `woke+acked` (27-40 ms). A knock while closed failed in 0 ms with `FileNotFoundError`.
- **Monitor:** `bell.py` did start here ("1 monitor" in the status line), unlike in the Code tab, and it ended with the session.

What a follow-up has to handle: a wake only carries the text, so the message (or the plugin's UserPromptSubmit hook) must tell the agent what to do; and the address must be re-read at every SessionStart.

## Desktop Messaging (U8)

- The driving session (bypass mode, read back) messaged test session B by its desktop id with the app's session tools. **Default-mode receiver: 3 of 3 `woke+acked`.** `sent_ms` is the clock read just before each call, so the times are upper bounds.
- The agent sees a `cross-session-message` wrapper with the sender's desktop id and title.
- **Bypass-mode receiver: 3 of 3 `woke+acked`.** The first message also arrived when the session had no address (after the typed `/clear`), and the app started a process for it, which is why it took 1.1 s.
- The result holds for a bypass-mode sender, the recorded mode.

## Outcome Against the Qualify Rules

- **Direct push: does not qualify.** U0, U2 and U7 pass; U3 fails (held in bypass mode, both sender shapes). U6 passes for resume, but after a clear in the Code tab there is no address to push to until the next message.
- **Surgical reconnect: qualifies** through U8 (6 of 6).
- **Not tested:** whether `crossSessionInbound: accept` would let the knocks through (D9: no settings changes in the spike).
