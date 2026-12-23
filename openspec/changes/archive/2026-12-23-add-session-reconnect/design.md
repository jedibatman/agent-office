# Design: Add Session Reconnect

## Context

What was found on 12/23/2026, on `main` at `823cfde`:

- **What makes a session quiet.** The service counts connected waits per session in memory ([waiters.rs](../../../../crates/agent-office/src/service/waiters.rs)). `GET /sessions/{id}` reports the count as `waiting` for one session; nothing lists them.
- **What the hooks already cover.** A session that ends a turn while it owns pages and has no wait is told to start one ([hook.rs](../../../../crates/agent-office/src/host/claude_code/hook.rs), `stop_or_fail`). So a quiet session only needs a turn to start; the Stop hook backs the message up.
- **Addresses.** `sessions.host_ref` holds the desktop app's id for a session (schema 10). It is null for terminal sessions and for sessions not heard from since that release. A clear gives a session a new id and keeps the desktop id, so two rows can share one.
- **Messaging.** Desktop session messaging reached sessions in default and bypass mode in every try, sent from a session in bypass mode; other senders weren't tried ([decision 0002](../../../../docs/decisions/0002-wake-by-session-push.md)). Only a Claude session can send one.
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
- Quiet: an open page not of type `work`, or any page with a Held answer; a checks page is open while a step is `pending` or `running`; no connected wait; no open run.
- Two reads, 5 s apart (`RECHECK`; `AGENT_OFFICE_RECHECK_MS` in tests, as `wait` has `AGENT_OFFICE_RECONNECT_MS`).
- Reasons: `no_address`, `moved_on`.
- Address form: `local_` then 1 to 64 of `A-Za-z0-9-` (the existing `is_desktop_id`).
- No migration, no new event, no write.
- No file under either crate's `src/` outside `src/host/` names Claude (`seam.rs`).

## Decisions

### D1: You Start It (Owner, 12/23/2026)

You ask any desktop session. Passed over: the first session to start after a restart (it would spend a turn of a session doing something else, and several could fire at once), and a scheduled task (a turn every time, even with nothing to do).

### D2: Any Open Page or Undelivered Answer (Owner, 12/23/2026)

Reports count while they aren't closed, since you can comment or send a message on them. A checks page can't be closed, so it counts only while one of its steps is pending or running (owner, 12/23/2026, on the plan page); a finished one asks nothing of you. Passed over: counting every checks page until it is deleted. An undelivered answer counts on any page, closed ones included. This widens decision 0002, which said "an open page and no wait". Passed over: only pages waiting on you.

The Work Status board alone never counts. It stays open for good, so its owner would be messaged at every reconnect.

### D3: List What Isn't Running, Don't Start It (Owner, 12/23/2026)

Archived and stopped sessions are named with their pages, and you open the ones you care about. Passed over: messaging them too, which would cost a turn in each, however old.

### D4: The Service Decides Who Is Quiet, the App Who Is Running (Planning, 12/23/2026)

The service knows pages, answers and waits. It doesn't know whether the app still runs a session, and its own `turn` can read busy for 30 minutes after a session was cut off mid-turn, which is exactly when a reconnect is needed. So `turn` is printed but never used to leave a session out; the sending session checks the app's own list.

### D5: A Command With One Job (Planning, 12/23/2026)

`quiet-sessions` has no options and applies the whole rule. A general session list with a filter was considered; nothing needs the unfiltered list.

### D6: Two Reads, 5 s Apart (Planning, 12/23/2026)

A service restart drops every count to zero, and waits retry at most 1 s apart, so the second read keeps them off the list. It is skipped when the first finds nothing. It doesn't cover a session acting on an answer, whose wait stays gone until it starts another: the app shows that session as working, and the sender skips it. The app also shows a session as working when only a background task of its own is running, with no turn left to end. It is skipped too, and the report says the owner should message it.

### D7: A Shared Desktop Id Goes to the Latest Session (Planning, 12/23/2026)

After a clear, the old session's pages stay with an id nobody runs any more, and the desktop session now holds another conversation. Messaging it would spend a turn for nothing. The old session is listed with `moved_on`; the owner asks the new conversation for new ones if they still matter, and deletes the old. Publishing the old ids again was passed over: the new conversation has neither the ids nor the content, and the answers would belong to an older version.

A `claude -p` run inside a desktop session shares its id too. If it was heard from last, its parent reads `moved_on` until the parent's next turn. That errs towards not sending.

### D8: The Command Writes the Message (Planning, 12/23/2026)

The text lives in the Claude Code binding beside the hooks' texts, and the command prints it ready to send. The sender passes it on unchanged, so the wording is tested and has one home. It stands alone, because the receiver may have lost the skill to a clear or a compaction, and it names the session it is for, because of D7. It carries no title or label: text that agents wrote never goes into another session's prompt.

It asks only for what the skill already tells every session to do, so it needs no authority of its own.

The message starts a turn, and the prompt hook hands held answers over in that same turn, already marked taken. So it tells the agent to act on them, whichever conversation it reached; an agent told only to start a wait and stop would drop them (plan review, 12/23/2026). It also says to start a wait even if the transcript shows an earlier one, because the service sees none; the agent skips it only when it can confirm that one it started since a reconnect message is still running.

It never restarts work. Most receivers are idle, and one whose transcript ends mid-task was stopped by the owner or cut off by a restart. So the agent carries on only with a turn the message arrived in the middle of, and otherwise ends its turn (code review, 12/23/2026).

### D9: No Lock Between Two Reconnects (Planning, 12/23/2026)

If two sessions reconnect at once, a session may get two messages. The second finds a wait running and does nothing, at the cost of one short turn.

### D10: Success Is a Session That Left the List (Planning, 12/23/2026)

"Delivered" only means a turn started, and an error means the session wasn't reached. The sender runs the command again after about a minute. A session no longer printed is listening, or has nothing left to wait for (its only claim was an answer it has now taken). One printed as busy counts as working only when its `last_hook_ms` is later than in the first run, since a turn cut off by a restart reads busy too. Any other didn't respond. One now printed as `moved_on` wasn't reached: a clear shows in `host_ref` only when the new conversation first runs, and the message was what ran it. None is messaged again, "unconfirmed" ones included.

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
- The receiving agent can't read the message as approval for anything, and never drops answers delivered in the same turn.

## Risks / Trade-offs

- **A checks page left with a running step keeps its session on the list** until the step is settled or the page deleted. The skill already tells agents to do both.
- **Which sessions the app reports as running just after it restarts isn't known.** On 12/21/2026 six were and seven weren't. If most aren't, a reconnect right after a restart reaches few, and the report says so. The hands-on check records it.
- **The app's session tools are undocumented** and may be renamed. The skill names them and what they do. The command doesn't depend on them.
- **Coverage starts low.** A session gets an address at its next turn, so older ones read `no_address` until you use them.
- **A session may pick up more than its wait.** The message asks for no work beyond its wait and any answers delivered in that turn, and an agent can still ignore it.
- **A dead wait can count for up to 15 s,** until the event stream's keep-alive finds it gone. Reconnecting right after a crash may miss that session; asking again finds it.

## Ordering and Overlap

On 12/23/2026 there were no open PRs. `origin/main` was `823cfde`, then `1a95c0cb` when `add-issue-parity` merged; it is merged here and shares only `docs/roadmap.md`. Three other changes are in progress in their own worktrees:

- `fix-narrow-nav` shares only `docs/roadmap.md` with this one.
- `add-listening-display` reads the same wait count and adds a delay to it for the browser. This change reads the raw count, as the Stop hook does, so either can land first.
- `add-comments-everywhere` may change which answers and pages exist, and edits `SKILL.md`. Whichever lands second merges `main` first.

## Baseline

On 12/23/2026, on `1a95c0cb` plus this plan: `cargo fmt --check` and `cargo clippy` clean; `cargo test` 929 passed, 3 ignored; web typecheck and build clean, 463 unit tests passed; e2e 384 passed. No existing failure.

## Acceptance

On 12/23/2026, at `7ffc348e`: `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean; `cargo test` 956 passed, 3 ignored; web typecheck and build clean, 463 unit tests passed; e2e 384 passed, run in two halves; docs links and strict validation pass. An earlier run at `cfc96a22`, with the machine overloaded, missed one web speed test by 0.17 s (2.17 s against 2 s); it passed in this run, and nothing in `web/` changed.

## Hands-On Check

After the merge, on the installed release: ask a session to reconnect after the desktop app restarts, and record which sessions the app shows as running, which were messaged, and which were listening a minute later. Include an idle session with a background task and no wait, and count the quiet sessions skipped because a question in the app waits for the owner. Restarting the app ends every running turn, so the owner picks the moment.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 (12/23/2026) | Fresh plan reviewer, `864adad` | 4: the message could make a session drop answers handed over in the same turn; the TCP scenario expected a 404 the app shell never gives; the help-text test wasn't named; success could be misreported | All fixed, with 10 minor: checks pages, the `service-lifecycle` delta, a recipe for the two-read tests, the caller, the app's tool names, a skill pointer, stale waits, `moved_on` wording, D6's reason, `runtime.md` |
| 2 (12/23/2026) | Same reviewer, `864adad..a350c22c` | None: "No further material findings" | 3 minor applied: when to skip starting a wait, failed and unconfirmed sends in the skill, one risk line |
| Groups 1 to 3 (12/23/2026) | One fresh reviewer per group | Store: none. Skill: 1, the report couldn't tell sessions of one repo apart. Route, command and message: 1, the message could restart work that had been stopped | All fixed, with 12 minor, and confirmed by the same reviewers |
| Branch 1 (12/23/2026, `cfc96a22`) | Four fresh reviewers, tier T2 | 4, all in the guide: "it is working, leave it" can strand a session with only a background task (4 of 4); publishing a cleared session's pages again can't be followed (4 of 4) and makes their answers stale (1); a closed terminal had no way out (4 of 4). No defect in the code | All fixed, with the minor ones: a send that finds a cleared session, asking just after an update, the evidence limit on messaging, longer test pauses, wording |
| Branch 2 (12/23/2026, `cfc96a22..375d2588`) | Fresh confirmation reviewer | None: "No further material findings" | 2 minor wording points in the guide applied |
