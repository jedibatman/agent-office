# 0002: Waking a Session by Messaging It

Status: Decided 12/21/2026 (owner's pick)
Date: 12/21/2026
Change: `openspec/changes/archive/2026-12-21-spike-session-push/`

agent-office will support two more ways to reach a session, beside the background `agent-office wait` of [0001](0001-wake-idle-session.md). **Surgical reconnect** comes first: it messages only the sessions whose open pages have no wait running. **Direct push** comes second, as an opt-in that is off by default: the service messages a session's own Claude Code inbox. The spike showed that direct push wakes an idle session in default mode, and that a session in bypass mode holds the message. Each route is its own change, with its own plan.

**Note, 12/23/2026.** Surgical reconnect is built in [`add-session-reconnect`](../../openspec/changes/archive/2026-12-23-add-session-reconnect/design.md). Its D2 (owner) widens the rule used here, "an open page and no wait": an undelivered answer counts too, on any page, closed ones included. It also narrows what counts as open: the Work Status board never does, and a checks page does only while a step is pending or running. Direct push isn't built.

## What Was Tested

Claude Code 2.1.353 on macOS, in the desktop app's Code tab and in an interactive terminal session, on 12/21/2026. Tests ran on Opus 5.5, except the last tries in the Code tab, when the test session had moved to Opus 5.6. "Woke" means a new turn started. Direct push was tried with a sender that exits at once and with one that stays running for 30 s; the two gave the same result wherever both were tried.

| Use Case | Place and Receiver Mode | Result |
|---|---|---|
| U0 Format, documented shape (plain text) | Code tab, default | Sent without an error, no wake (1 try) |
| U0 Format, captured shape | Code tab, default | Learned from a message a session sent to a test socket; used from here on |
| U1 Plugin monitor | Code tab | Never started |
| U1 Plugin monitor | Terminal | Started, and ended with the session |
| U2 Direct push, idle | Code tab, default | 6 of 6 woke, within 28 ms |
| U3 Direct push, idle | Code tab, **bypass** | **0 of 6 woke.** Each was held, then expired |
| U4 Direct push, idle | Terminal, default | 6 of 6 woke, within 35 ms |
| U4 Direct push, idle | Terminal, bypass | Not run |
| U5 Direct push, busy | Code tab, default | 3 of 3 picked up when the running tool finished |
| U6 After a clear | Code tab, default | 6 of 6 woke, but only once the session had a new address (see below) |
| U6 After a clear | Terminal, default | 6 of 6 woke, at the same address |
| U6 After close and resume | Code tab, default | 6 of 6 woke at the new address |
| U6 After close and resume | Terminal, default | 6 of 6 woke at the new address |
| U7 Closed session | Code tab, both sender shapes | 6 of 6 failed at once |
| U7 Closed session | Terminal, sender that exits | 1 of 1 failed at once |
| U8 Desktop messaging, session to session | Code tab, default | 3 of 3 woke |
| U8 Desktop messaging, session to session | Code tab, **bypass** | **3 of 3 woke** |
| U9 What is seen | Code tab | The agent reads "Another Claude session sent a message:" and the text, with no sender label. The owner sees a "Message from another session" card, or a "not delivered" entry for a held one |
| U9 What is seen | Terminal | The same text, shown as a prompt |

Waking is not the same as acting. Agents were asked to run a small script to confirm each message, and some woke without doing so: 6 of 6 in U4, 6 of 6 after the Code-tab clear, and 3 of 6 after the terminal clear. Those agents had no instructions for the message, or had lost them to the clear. One more, after the Code-tab resume, confirmed too late.

U8's sender was itself in bypass mode, so the result holds for bypass-mode senders. After the tests, the owner restarted the desktop app, which stopped every wait. A reconnect done by hand then messaged six of the sessions with open pages, picked from a list made before the restart, and all six had a wait running afterwards. Seven other sessions with open pages weren't running and were left alone.

## The Message Format

The capture showed one JSON line: `msgV` (1), `msg_id` (a UUID), `type` (`user`), `message` (`role` and `content`), `priority`, `from` and `config_dir_id`. The spike sent an auth line with the session's own token, then the same line without the last three fields, so it never claimed a sender it wasn't. **Only the auth line and plain text are documented, and plain text did not wake the session.** A Claude Code update can change the rest.

## The Bypass Hold

A session in bypass mode holds a message when it can't tell whether the sender is in bypass mode too. The desktop app shows it as "not delivered: it expired" and suggests switching to a mode that asks first. Sending the session's own token did not get past it. **The sender sees no difference:** a held message and a delivered one both send without an error.

Claude Code's `crossSessionInbound: accept` setting may let these messages through. The spike changed no settings, so that is not tested. It would apply to every session, and any program running as the user could then type into them.

## How an Address Lives

| Event | Session Id | Token and Address | When the Hooks Report It |
|---|---|---|---|
| Clear, Code tab | New | New; the old address is gone | At the session's next message. Until then **there is nothing to push to** |
| Typed `/clear`, terminal | New | Unchanged | At once |
| Close and resume, Code tab | Same | New | By the session's next message; not checked before it |
| Close and resume, terminal | Same | New | At once |

The Code-tab pushes in U6 followed the app's own clear. After a typed `/clear` there the address was gone too, but the session's mode was also switched right after it, so the cause isn't proven, and no push was tried.

## Decision

**Support both routes, reconnect first.** The owner picked it on 12/21/2026, because agent-office is open source and other people may not run in bypass mode.

- **Surgical reconnect:** its message route worked in default and bypass mode, and needs no settings change. Finding the right sessions is still to be built. It keeps the background wait and makes a lost one cheap to restore. It has to start from a Claude session, because the desktop app's messaging is open to sessions only.
- **Direct push did not meet the spike's own bar,** which required it to work in bypass mode. The owner chose it anyway, as an opt-in, because it could replace the wait for sessions in default mode. It stays off by default because it depends on an undocumented format and on holding session tokens.
- **The background wait stays** wherever a push can't reach.

Plugin monitors are out for the Code tab, because they don't start there.

## What the Follow-Ups Must Guard Against

- **A held push looks like a success.** agent-office must know a session's permission mode, or confirm that a turn started, before it counts a push as delivered.
- **Addresses change.** The hooks must report the address at every SessionStart, and a Code-tab session has none between a clear and its next message. A failed push leaves the answer held, as today.
- **The message must say what to do.** It arrives as "Another Claude session sent a message", with no sender label. Test agents without instructions woke and then did nothing.
- **Tokens are secrets.** Whoever holds one can message that session. Holding them changes the threat model in [`security.md`](../architecture/security.md).
- **Reconnect must stay surgical.** One message per session that has an open page and no wait, and none to the rest.
