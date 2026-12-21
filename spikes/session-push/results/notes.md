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
- So the hold is about the sender's **permission mode**, not its identity: sending the receiver's own token doesn't count, and a lingering sender (still running) doesn't either. **Direct push does not work into a bypass-mode session** as things stand. The way past it (`crossSessionInbound: accept`) is a question for the decision page (D9).
- Session A is not reused after the hold.

## What Is Seen (U9), App Side

- In the Code tab a knock shows as a "Message from another session" card holding the text; the first one in a session also shows the note that a peer can't grant escalation. A held knock shows as the dashed "not delivered" entry above.
- The u5a-2 label was sent twice (the discarded try and the redo), so session A saw `ring u5a-2` twice; that is the harness, not a double delivery.
