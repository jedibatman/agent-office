# Design: Add Session Reconnect

## Context

What was found on 12/23/2026, on `main` at `823cfde`:

- **What makes a session quiet.** The service counts connected waits per session in memory ([waiters.rs](../../../crates/agent-office/src/service/waiters.rs)). `GET /sessions/{id}` reports the count as `waiting` for one session; nothing lists them.
- **What the hooks already cover.** A session that ends a turn while it owns pages and has no wait is told to start one ([hook.rs](../../../crates/agent-office/src/host/claude_code/hook.rs), `stop_or_fail`). So a quiet session only needs a turn to start; the Stop hook backs the message up.
- **Addresses.** `sessions.host_ref` holds the desktop app's id for a session (schema 10). It is null for terminal sessions and for sessions not heard from since that release. A clear gives a session a new id and keeps the desktop id, so two rows can share one.
- **Messaging.** Desktop session messaging reached sessions in default and bypass mode in every try ([decision 0002](../../../docs/decisions/0002-wake-by-session-push.md)). Only a Claude session can send one.
- **On the owner's Mac:** 22 sessions owned pages, many only closed ones. 7 had a desktop id.

## Goals / Non-Goals

**Goals**
- One request in any desktop session brings back every quiet session that can be reached.
- No message to a session that doesn't need one.
- The owner hears by name which sessions weren't reached.

**Non-Goals**
- Starting a reconnect without being asked, on a schedule or from the menu bar.
- Starting, unarchiving or reopening a session.
- Reaching terminal sessions.
- Showing quiet sessions in the browser (`add-listening-display`).

## Global Constraints

- Command: `agent-office quiet-sessions`. Route: `GET /quiet-sessions`, on the socket only.
- Quiet: an open page not of type `work`, or any page with a Held answer; no connected wait; no open run.
- Two reads, 5 s apart (`RECHECK`; `AGENT_OFFICE_RECHECK_MS` in tests, as `wait` has `AGENT_OFFICE_RECONNECT_MS`).
- Reasons: `no_address`, `moved_on`.
- Address form: `local_` then 1 to 64 of `A-Za-z0-9-` (the existing `is_desktop_id`).
- No migration, no new event, no write.
- No file under either crate's `src/` outside `src/host/` names Claude (`seam.rs`).

## Decisions

### D1: You Start It (Owner, 12/23/2026)

You ask any desktop session. Passed over: the first session to start after a restart (it would spend a turn of a session doing something else, and several could fire at once), and a scheduled task (a turn every time, even with nothing to do).

### D2: Any Open Page or Undelivered Answer (Owner, 12/23/2026)

Reports and checks pages count while they aren't closed, since you can comment or send a message on them. An undelivered answer counts on any page, closed ones included. This widens decision 0002, which said "an open page and no wait". Passed over: only pages waiting on you.

The Work Status board alone never counts. It stays open for good, so its owner would be messaged at every reconnect.

### D3: List What Isn't Running, Don't Start It (Owner, 12/23/2026)

Archived and stopped sessions are named with their pages, and you open the ones you care about. Passed over: messaging them too, which would cost a turn in each, however old.

### D4: The Service Decides Who Is Quiet, the App Who Is Running (Planning, 12/23/2026)

The service knows pages, answers and waits. It doesn't know whether the app still runs a session, and its own `turn` can read busy for 30 minutes after a session was cut off mid-turn, which is exactly when a reconnect is needed. So `turn` is printed but never used to leave a session out; the sending session checks the app's own list.

### D5: A Command With One Job (Planning, 12/23/2026)

`quiet-sessions` has no options and applies the whole rule. A general session list with a filter was considered; nothing needs the unfiltered list.

### D6: Two Reads, 5 s Apart (Planning, 12/23/2026)

A service restart drops every count to zero, and waits retry at most 1 s apart. A wait also stops for a moment each time it hands over an answer. The second read keeps both off the list. It is skipped when the first finds nothing.

### D7: A Shared Desktop Id Goes to the Latest Session (Planning, 12/23/2026)

After a clear, the old session's pages stay with an id nobody runs any more, and the desktop session now holds another conversation. Messaging it would spend a turn for nothing. The old session is listed with `moved_on`; its pages need publishing again from a live session, or deleting.

A `claude -p` run inside a desktop session shares its id too. If it was heard from last, its parent reads `moved_on` until the parent's next turn. That errs towards not sending.

### D8: The Command Writes the Message (Planning, 12/23/2026)

The text lives in the Claude Code binding beside the hooks' texts, and the command prints it ready to send. The sender passes it on unchanged, so the wording is tested and has one home. It stands alone, because the receiver may have lost the skill to a clear or a compaction, and it names the session it is for, because of D7. It carries no title or label: text that agents wrote never goes into another session's prompt.

It asks only for what the skill already tells every session to do, so it needs no authority of its own.

### D9: No Lock Between Two Reconnects (Planning, 12/23/2026)

If two sessions reconnect at once, a session may get two messages. The second finds a wait running and does nothing, at the cost of one short turn.

### D10: Success Is a Session That Left the List (Planning, 12/23/2026)

"Delivered" only means a turn started. The sender runs the command again after about a minute: a session no longer printed is listening; one still printed as busy is working on its answers; any other didn't respond. It isn't messaged again.

## Interfaces

**Group 1 produces** (`ao-core`)
- `model::QuietSession { id, label, turn, last_hook_ms, held, host_ref, pages: Vec<QuietPage>, ref_moved_on }` and `QuietPage { id, title }`
- `Store::quiet_candidates(&self, now_ms: i64) -> Result<Vec<QuietSession>, Error>`

**Group 2 consumes** those and **produces** (`agent-office`)
- `GET /quiet-sessions` → `{"sessions": [QuietSession]}`
- `host::message_address(host_ref: &str) -> Option<String>` and `host::reconnect_message(session: &str) -> String`, plain functions like the CLI's others
- `cli/quiet.rs`: the `quiet-sessions` command

**Group 3 consumes** the command's output fields and reasons, in the skill

## Review Focus

- The rule matches D2 exactly, a closed page with a Held answer and the work board included.
- No title, label or reference in a log line, and none in the message.
- The route takes the wait count after the store read, so a wait that connects in between leaves the session out.
- The skill never has an agent start, unarchive or message a session twice, and never runs a reconnect unasked.
- The receiving agent can't read the message as approval for anything.

## Risks / Trade-offs

- **Which sessions the app reports as running just after it restarts isn't known.** On 12/21/2026 six were and seven weren't. If most aren't, a reconnect right after a restart reaches few, and the report says so. The hands-on check records it.
- **The app's session tools are undocumented** and may be renamed. The skill names them and what they do. The command doesn't depend on them.
- **Coverage starts low.** A session gets an address at its next turn, so older ones read `no_address` until you use them.
- **A session may pick up more than its wait.** The message says to do nothing else, and an agent can still ignore it.
- **A dead wait can count for up to 15 s,** until the event stream's keep-alive finds it gone. Reconnecting right after a crash may miss that session; asking again finds it.

## Ordering and Overlap

On 12/23/2026 there were no open PRs and `origin/main` was `823cfde`. Four other changes are in progress in their own worktrees:

- `fix-narrow-nav` and `add-issue-parity` share only `docs/roadmap.md` with this one, and `docs/development.md` if its list of commands changes.
- `add-listening-display` reads the same wait count and adds a delay to it for the browser. This change reads the raw count, as the Stop hook does, so either can land first.
- `add-comments-everywhere` may change which answers and pages exist, and edits `SKILL.md`. Whichever lands second merges `main` first.

## Baseline

Filled in by task 0.1.

## Acceptance

Filled in by task 5.1.

## Hands-On Check

After the merge, on the installed release: ask a session to reconnect after the desktop app restarts, and record which sessions the app shows as running, which were messaged, and which were listening a minute later. Restarting the app ends every running turn, so the owner picks the moment.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
