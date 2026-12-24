# Design: Add Listening Display

## Context

What was found on 12/23/2026, on `main` at `823cfde`:

- **The count.** Each `GET /events?session=` stream is one connected wait, counted in memory in [waiters.rs](../../../../crates/agent-office/src/service/waiters.rs). A closed stream is noticed at once, or at worst at the next 15 s keep-alive. `GET /sessions/{id}` reports `waiting` from it, and the Stop hook reads that to decide whether to remind the agent.
- **When the count drops though nothing is wrong:**
  - A `wait` exits as soon as an answer is held. The wake then took 1.3 to 3.6 s in the M0 tests ([decision 0001](../../../../docs/decisions/0001-wake-idle-session.md)).
  - A service restart zeroes every count. A `wait` tries again after 100 ms, doubling to at most 1 s between tries ([wait.rs](../../../../crates/agent-office/src/cli/wait.rs)).
  - An agent may start its new wait at the very end of a turn. The Stop hook allows for that by looking twice, 500 ms apart.
- **The browser's clock.** Every indicator reads one shared clock, which also wakes at the exact moment a busy turn goes stale ([indicator.ts](../../../../web/src/agent/indicator.ts)). The browser already compares the service's `last_hook_ms` with its own time; both run on the same Mac.
- **Three reads carry the owner status:** `GET /api/pages`, `GET /api/pages/{id}` and `POST /api/page-previews`. The store builds it and can't see the count.
- **Events come only from committed writes.** `EventBus::send_all` is private to `ao-core`, and `Store::snapshot`'s comment relies on no event landing between its two reads.

## Goals / Non-Goals

**Goals**
- Show an idle session that nothing can wake: on its pages, and in lists for open pages.
- Never show it for a gap that closes by itself.
- Keep it live, with no polling.

**Non-Goals**
- Starting a wait again, or messaging a session (`add-session-reconnect`).
- Telling an open session from a closed one. The service can't say which it is.
- Fixing a session that died mid-turn: it still reads Working for up to 30 minutes.
- Filters, counts or notifications about sessions not listening.

## Global Constraints

- Owner status field: `not_listening_since_ms`, a time in milliseconds, or null while at least one wait is connected.
- Event: `ListeningChanged {session}`, on the wire `{"type": "listening_changed", "session": "<id>"}`.
- Delay: `LISTENING_GRACE_MS = 10_000`, in `web/src/agent/indicator.ts` only.
- Words: "Idle, not listening" beside the icon; "Agent idle, not listening" as the name and tooltip where the icon stands alone.
- With an undelivered answer: "Not listening, answer not delivered" beside the icon, "Agent not listening, answer not delivered" as the name and tooltip.
- Icon: Lucide `Unplug`, named `not-listening` in `web/src/icons/map.ts`, 16 px, `ink`.
- Warning: Lucide `TriangleAlert`, named `undelivered` in the map, 12 px, over the icon's bottom right corner and 4 px past its right and bottom edges, so it covers little of the icon and stays clear of the word 6 px away in the header. Filled `alert` (`#FBBE4E`), drawn in `on-alert` (`#0D1626`), the same in light and dark.
- Undelivered means `held + claimed` above 0, as the cards and the page card count it today.
- `waiting` in `GET /sessions/{id}` keeps its raw meaning.
- No migration. No UI text names an agent host.

## Decisions

### D1: The Agent Icon Changes (Owner, 12/23/2026)

Picked from sketches. The unplugged icon takes the hollow dot's place, so no row gains a column and no line grows. In a list the words show only on pointing or in the page card; the owner saw that drawback before picking. The icon is `ink`; yellow comes only with an undelivered answer (D9).

### D2: Only an Idle Session Can Read Not Listening (Owner, 12/23/2026)

A working session gets answers through its hooks, and an unattended run is started for them, so both keep their own mark whatever the count says. An idle session that is listening keeps the hollow dot and "Idle".

### D3: The Service Gives a Time, the Browser Applies the Delay (Planning, 12/23/2026)

The service reports since when a session has had no wait. The browser shows the icon once that is more than 10 s ago. This is how a stale turn already works, and the shared clock already wakes at such moments, so the service needs no timer, no settled state and no second event when the delay ends.

Passed over: a settled true or false kept by the service, with a timer per dropped wait, a third value after a restart, and a sweep that sends an event for every session once the restart has settled.

### D4: Ten Seconds, Counted From the Later of Two Moments (Planning, 12/23/2026)

The 10 s run from the last wait's end or the session's last hook, whichever is later. The wait's end covers a hand-over (3.6 s at most in the M0 tests). The last hook covers a turn that ends just before its new wait connects, when the previous one ended long ago.

Listening shows again at once: a read with null has no delay.

### D5: After a Restart, the Time Starts at the Service's Start (Planning, 12/23/2026)

A session with no wait since the service started reports the start time, taken when the routes' shared state is built (`AppState` in `service/mod.rs`), after any migration and the orphan cleanup, so a slow start uses up none of the 10 s. A wait is back within about a second, well inside the 10 s, so no separate restart rule is needed. The cost: a session that wasn't listening reads plain "Idle" for the first 10 s after a restart.

### D6: An Event Outside a Commit, for This Alone (Planning, 12/23/2026)

The event goes out when a session's first wait connects and when its last one ends; a second wait sends nothing. It carries only the session, since readers read again.

`SessionChanged` isn't reused: the reopen runner checks a held-back session again on it, and a wait says nothing about whether a run may start.

Nothing is stored, so there is no commit to follow. `EventBus` gets one public method that sends this event and no other. Two orderings keep a reader from missing a change: the count changes before the event is sent, and a reply reads the count after its position. So a reply that missed a change has a lower position than that change's event, and the browser reads again.

### D7: In Lists, a Closed Page Is Marked Only When an Answer Is Stuck (Owner, 12/23/2026)

The owner first asked for "open pages by default, with maybe some option or argument to get all pages if truly needed", then picked from sketches what a closed page with an undelivered answer shows:

- **Rows and cards** of a closed page (`closed` in its summary) keep the plain idle dot, named "Agent idle", while nothing on it is undelivered. Such a page asks nothing, and marking every old page would bury the few that matter. With an undelivered answer it shows the icon and the warning (D9), like an open page.
- **The page header and the page card** say "Idle, not listening" for any page, closed or not, or D9's words when an answer is stuck. So the way to find out needs no new control: in List, point at a closed page's title; in Cards, open it; in either, look at it in the finder's preview.
- **The API** needs no argument: `not_listening_since_ms` is there for every page's session, and leaving the mark out is the browser's choice.

Passed over: a Show Everything switch for the mark, which would be one more control for a question the page card already answers.

### D8: One Component Draws the Mark (Planning, 12/23/2026)

`AgentMark.vue` draws the dot, the icon, or the icon with its warning. `AgentDot.vue` and `CardDetails.vue`, which draws its own dot today, both use it. The wrapper keeps the class `agent-dot`.

### D9: A Yellow Warning Marks a Stuck Answer (Owner, 12/23/2026)

The owner found the bare icon too neutral and asked for a yellow warning attached to it. Picked from sketches: on the icon's corner, not beside it, because that keeps the icons aligned from row to row; and only when an answer is stuck, not on every session that isn't listening, so yellow always means there is something to do.

The rest is planning (12/23/2026):

- It shows wherever the not-listening icon shows: rows, cards, the page card and the header. A person who follows a yellow row finds the same mark on the page, where the answer's own entry says Held or Delivering.
- It is laid over the icon and takes no room, so the icon sits at the same point with and without it.
- It has words too ("answer not delivered"), so colour and shape are never the only sign. "Answer" covers messages and comments, as "answers not yet delivered" on the cards does.
- A working or unattended session never shows it: its hooks deliver the answer.
- It has its own colours, `alert` and `on-alert`. `waiting` is a brown-orange in light and would read as "waiting on you" there, and `caution` belongs to the warning callout. The dark outline sets it off on light grounds and the yellow does on dark ones. In dark `alert` is the same yellow as `waiting`, so there the triangle and the words tell them apart.
- Its name is the longest tooltip in the lists (about 262 px against 158 px for "Agent idle, not listening"), too long for a card in a narrow window. Below 48 rem a card's agent tooltip wraps at 160 px; the shorter names stay on one line.

Passed over: the warning beside the icon (twice the width, two things to read) and on every not-listening icon (after the Claude app restarts, most of a list would turn yellow at once).

## Interfaces

**Group 1 produces** (`ao-core`, `agent-office`)
- `Event::ListeningChanged { session: SessionId }` and `EventBus::listening_changed(&self, session: SessionId)`
- `OwnerStatus.not_listening_since_ms: Option<i64>`. The store always leaves it `None`, and its doc comment says the service fills it in
- `Waiters::new(started_ms: i64)`, `Waiters::join(&self, session: &SessionId, bus: &EventBus) -> WaitGuard`, `Waiters::count` as today, `Waiters::not_listening_since(&self, session: &str) -> Option<i64>`, and `Waiters::fill(&self, session: &SessionId, owner: &mut OwnerStatus)`, the only place that sets the field
- `not_listening_since_ms` in the owner status of the three reads

**Group 2 consumes** the field and the event, and **produces** (`web/src`)
- `Indicator` gains `'not-listening'` and `'undelivered'`, in `INDICATOR_WORDS` and `INDICATOR_NAMES`. `indicatorState` doesn't know about pages and never returns `'undelivered'`
- `pageIndicator(state: Indicator, page: { undelivered: number; closed?: boolean }): Indicator` in `agent/indicator.ts`, the only place that applies D7 and D9: anything but `'not-listening'` comes back as it is; otherwise `'undelivered'` when `undelivered` is above 0, else `'idle'` when `closed`, else `'not-listening'`
- `agent/AgentMark.vue`, prop `state: Indicator`: the dot, the icon, or the icon with the warning
- `agent/AgentDot.vue` gains the props `undelivered: number` and `closed?: boolean`, given to `pageIndicator`. `list/PageRow.vue` and `list/PageTile.vue` pass both; `pages/PageHeader.vue` passes only `undelivered`, counted from its answers' statuses. `preview/CardDetails.vue` calls `pageIndicator` itself, without `closed`
- Colour tokens `alert` and `on-alert`, the same in both modes
- `listen(svc, session?)` in `web/e2e/harness.ts`: opens a wait stream on the socket and returns a function that closes it

## Review Focus

- The order in D6, in the code: count, then event; position, then count. All three replies call `Waiters::fill` after their store call.
- No reply skips it. Null means listening, so a missed fill hides the state without an error.
- The event is sent without holding the wait map's lock.
- The runner, the notifier and `wait` do nothing on the event.
- `nextChangeAt` wakes the clock when the 10 s end, so the icon never waits for the next minute tick.
- `closed` and `undelivered` change only the not-listening mark: Working and Running Unattended show as before on any page. The header and `CardDetails.vue` never leave the mark out.
- The warning goes as soon as the answer is delivered and comes as soon as one is held, from the reads these views already make on answer events.
- Focus, column places and row height are the same with the dot, the icon and the icon with its warning, and the icon doesn't move when the warning comes or goes.

## Risks / Trade-offs

- **A crashed wait takes up to 25 s to show:** up to 15 s for the keep-alive to notice, then 10 s.
- **A wake slower than 10 s shows the icon briefly.** The hands-on check measures real ones. The delay is one constant.
- **A short blink back to the dot.** A start signal on an idle session moves `last_hook_ms` but sends no event unless the host reference changed. If something else makes a view read within the next 10 s, the icon turns to the dot until they are up. The session has just started, so it may be about to start its wait.
- **A very long step looks like not listening.** A turn with no hook for 30 minutes reads idle, a rule older than this change. A session on one such step with no wait shows as not listening, with the warning if an answer is held, until its next hook.
- **The warning before an unattended run.** On a page Unattended Reopen will answer, the warning shows until the run starts: about 5 s, or up to 5 minutes after the session's last run. The guide says to leave it if the session is closed. A plain comment on a page still waiting on the owner starts no run, so there the warning stays until a Submit or an Ask; the guide says so too. Hiding it there would be a new rule, for the owner to choose.
- **More reads.** Each answer handed over adds two events, and each makes the open views and the menu read again, as a turn change does.
- **After a clear,** the old session id may still have a wait running, so its pages could read as listening until the next answer ends it. The hands-on check looks at this.
- **A closed session may still be reached** by Unattended Reopen, though its pages say not listening. The guide says so.
- **The wait map keeps an entry per session** that had a wait since the service started, a few dozen bytes each.

## Ordering and Overlap

`origin/main` was `c4a57520` on 12/23/2026 and is merged here. No issue started this change, so there is none to link, and its pull request drops the template's Closes line. What landed since the plan was written, and what is still in progress:

- **`fix-narrow-nav`** (merged) uses the same Lucide picture, `Unplug`, for the top bar's "Reconnecting…" status, under the name `reconnecting`. The owner was asked and keeps both (12/23/2026): they mean different things in different places and each has its own words. Separate names in the map let either change alone. List rows now stack below 48 rem and the agent's tooltip starts at its cell's left edge. Both new names are longer than any it measured, so task 2.6 checks them in narrow windows and D9 lets the longest wrap on cards.
- **`add-session-reconnect`** (merged) reads the raw count through `Waiters::count`, in `quiet_sessions` of `agent_api.rs`, which stays. Its "quiet" session is a narrower idea (an open page or an undelivered answer, and no wait), so this change never uses that word. The guide's Reconnecting Your Sessions is what the owner can do about the icon.
- **`fix-deleted-page-still-listed`** (merged) also edits `web/src/live.ts` and its tests: a page deleted from its header leaves the list at once. It touches none of the lines this change adds; only the tests conflicted, and both sets stay.
- **`add-issue-parity`** (merged) brought issue forms, a pull request template and conventions, with no code this change touches.
- **`add-comments-everywhere`** (planned at `2b178bd6`) also edits `app.css`, `map.ts`, `DESIGN.md`, the `browser-ui` spec and `crates/agent-office/tests/browser_api.rs`. Its tasks name none of the event, live-read or indicator files.

## Baseline

On 12/23/2026, at `b30a5b71` (plan only, `origin/main` `ec545267` merged in): fmt, clippy, web typecheck and both builds clean; `cargo test` 956 passed, 3 ignored; 463 web unit tests passed; e2e 392 passed, 1 failed; docs links and strict validation pass.

The failure was `page_load_p95_under_200ms` in `web/e2e/perf.spec.ts` (252 ms against 200 ms), with other work on the machine. Run alone it failed 2 of 3 times, and half an hour later passed 5 of 5 (p95 139 to 168 ms) though the load average was higher. No code differs from `main` here, so it is an unsteady test and not a regression. Judge it by repeated runs alone.

## Acceptance

On 12/23/2026, with `origin/main` `c4a57520` merged in. Rust at `ec4d36c9` (only `web/` changed after it), the rest at `85c5d962`:

- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`: clean. `cargo test`: 966 passed, 3 ignored
- `pnpm --dir web typecheck`, `build`, then `cargo build`: clean. `pnpm --dir web test`: 474 passed
- `pnpm --dir web e2e`: 400 passed, `page_load_p95_under_200ms` included. `pnpm --dir web design:lint`: 0 errors
- `sh scripts/docs/check-links.sh` and `openspec validate --all --strict`: pass
- Screenshots of rows, cards, the page card and the header in light and dark, and the tooltips at 320 px, compared with the owner's sketch: they match

Again at `1068daed`, with `origin/main` `df53d6be` (`add-comments-everywhere`) merged in: the same commands, all clean. `cargo test`: 994 passed, 3 ignored; `pnpm --dir web test`: 509 passed; `pnpm --dir web e2e`: 499 passed. Only a test and the guide changed after it

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| Plan 1 (12/23/2026, `83dcb57d`) | Fresh plan reviewer | 4: a test that allows no other SVG would meet the new icon on a slow run; the live test's fast-forward put the browser ahead of the service's clock; no delta for the previews route; the Agent Indicator delta contradicted the new state | All fixed, with 9 minor: the sibling opening for the new event, a sharper read-after-event test, the right test files, the second feed test, one fill helper, the blink in Risks, when the start time is taken, the menu, and the comments and Wake row to update. The live test checks at 5 s, not the 9 s suggested, for room on a slow run |
| Plan 2 (12/23/2026, `1c2e9532`) | Same reviewer | None: "No further material findings" | 2 minor applied: the stale-turn wording, and the feed tests skip the new event by type |
| Plan 3 (12/23/2026, `b30a5b71`) | Fresh reviewer, for the owner's answer on closed pages | 1: D7 said a closed page's row already shows an undelivered answer, and it doesn't | Reason corrected and the choice put to the owner. 3 minor applied: how to find out in Cards, leftovers of "every page", and the narrow tooltip on cards |
| Plan 4 (12/23/2026, `49370bf8`) | Fresh reviewer, for the yellow warning | 1: the warning's tooltip runs out of the window on cards below 48 rem | It wraps there. 6 minor applied: the warning's offset, contrast checks per mode, overlap checks that see the new mark, the colour shared with `waiting` in dark, planning choices told apart from the owner's, and leftovers of the old rule |
| Plan 5 (12/23/2026, `8a16ef1a`) | Same reviewer | None: "No further material findings" | 1 minor applied: the wrap's exact width rule, and a check that shorter names stay on one line |
| Group 1 (12/23/2026, `763aad7d`, `304343b7`) | Fresh reviewer, T2 | 1: no test guarded reading the count after the position | Test added for all three reads, and one that `wait` skips the event. Confirmed clean |
| Group 2 (12/23/2026, `802e42a5`) | Fresh reviewer, T1 | None: "No further material findings" | 1 minor applied: the test pins the icon's point in both directions and all four places, which found and fixed a 1 px shift in the page card (`85c5d962`) |
| Group 3 (12/23/2026, `6dd49c31`) | Fresh reviewer, T1 | None: "No further material findings" | 3 minor applied: what a reconnect skips, when the warning goes, and the event in the topology diagram |
| Branch (12/23/2026, `f5de84a0`) | Four fresh reviewers, T2 | None from any: "No further material findings" | 6 minor applied, words only: the long step and the unattended run in the guide and Risks, the force of the Agent Indicator requirement, and three comments and a `DESIGN.md` line about where the mark sits |
| Confirmation (12/23/2026, `cc8b4331`, archive included) | Fresh reviewer | 1: the guide said to do nothing before an unattended run, which is wrong while the session is still open | Guide and Risks corrected; 1 minor applied, the header's SHALL |
| Merge of `main` (12/23/2026, `1068daed`) | Fresh reviewer | 2: `item_markers_cover_nothing_and_move_nothing` measured the header while the mark could change; the guide's advice for closed sessions was wrong for a plain comment | `item-comments.spec.ts` keeps a wait connected (with the test slowed past 10 s it failed before and passes after); the guide and Risks name the exception |
