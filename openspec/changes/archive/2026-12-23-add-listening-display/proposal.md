# Proposal: Add Listening Display

## Why

An idle session hears about your answer only through a background `agent-office wait`. When that wait has stopped, your answer is kept but nothing wakes the session, and nothing on screen says so: the page reads "Idle" either way. On 12/21/2026 six sessions were in that state, and it took a hunt to find them ([decision 0002](../../../../docs/decisions/0002-wake-by-session-push.md)).

**Goal:** you can tell from a page, a row or a card whether an answer will reach its session now or sit until the session next runs, and a list shows at a glance which pages hold an answer that sits.

## What Changes

- **A different agent icon** (owner, 12/23/2026). For an idle session with nothing listening, an unplugged icon takes the idle dot's place in rows and cards. Its tooltip says "Agent idle, not listening".
- **Words on the page** (owner, 12/23/2026). The made-by line reads "By web-shop · Idle, not listening · changed 5 min ago", with the same icon.
- **A yellow warning when an answer is stuck** (owner, 12/23/2026). When the page holds an answer or message the session hasn't received, a small warning triangle sits on the icon's corner. The icon itself doesn't move, so it stays in line across rows.
- **Lists leave out closed pages with nothing stuck** (owner, 12/23/2026). Such a page keeps the plain dot in rows and cards; its header and page card still say "Idle, not listening".
- **Working and unattended sessions never show it** (owner, 12/23/2026). They pick up answers as they go.
- **No flicker.** A wait stops for a moment each time it hands over an answer, and all of them drop when the service restarts. The icon changes only after 10 seconds with nothing listening, and changes back at once.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-tracking`: the service remembers since when a session has had no connected wait.
- `live-updates`: a new event, `ListeningChanged`.
- `browser-api`: `not_listening_since_ms` in the owner status, in all three reads that carry one.
- `browser-ui`: two more states of the agent indicator, not listening and undelivered.

## Impact

- **Code:** `crates/ao-core` (`events.rs`, `model.rs`, `sessions.rs`, a comment in `store.rs`), `crates/agent-office` (`waiters.rs`, `agent_api.rs`, `browser_api.rs`, `runner.rs`, `mod.rs`), `web/src` (indicator, agent dot, page card details, live reads, icon map, styles, two colour tokens).
- **Database:** none. The schema stays at 11.
- **Security:** a paired browser learns when a session's last wait ended. No folder, reference or new route.
- **Not changed:** `GET /sessions/{id}` and its `waiting`, which the Stop hook uses, the skill, the hooks, `wait`, notifications and the menu.
- **Left for later:** starting a stopped wait again (`add-session-reconnect`), a filter or count of sessions not listening, and telling an open session from a closed one.
