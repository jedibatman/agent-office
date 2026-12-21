# Proposal: Add Open in Claude

## Why

A page tells you which repo its agent works in, but not which session made it. With a dozen sessions open, getting from a page to its conversation means hunting through the desktop app's sidebar. The owner called a direct link high value on 12/21/2026 ([roadmap](../../../docs/roadmap.md)).

**Goal:** from a page or a list row, one click brings up the Claude desktop session that owns the page.

## What Changes

- **Open in Claude on a page** (owner, 12/21/2026): a small control on the line under the title, after the agent's state and the page's age.
- **An icon in every list row** (owner, 12/21/2026): in the page list and Waiting on You, before Pin, and in the card layout's footer. Its place stays empty when there is nothing to open.
- **Agent Office opens the session** (owner, 12/21/2026): the click asks the service, which hands the session's link to macOS. It doesn't depend on how the browser treats app links, and it can say when opening fails.
- **The hooks report the desktop app's id for the session.** The service stores it with the session. The browser never sees the id or the link, only whether there is one and what to call it.
- **Terminal sessions show nothing** (owner, 12/21/2026).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: the control on the page header, in rows and in cards, and what it says when opening fails.
- `browser-api`: a route that opens a page's session; `open_label` in the owner status.
- `session-tracking`: the host reference a signal may carry, how long it is kept, and the owner status.
- `agent-socket-api`: the new optional signal field.
- `live-updates`: a changed host reference sends `SessionChanged`.
- `service-lifecycle`: schema 10 and its migration.
- `claude-code-plugin`: where the hook finds the desktop app's id, and which values it sends.

## Impact

- **Code:** `crates/ao-core` (migration 10, `sessions.rs`, `store.rs`, `model.rs`), `crates/agent-office` (the host seam and its Claude Code binding, `hook.rs`, `agent_api.rs`, `browser_api.rs`, the launcher moved out of `cli/open.rs`), `web/src` (header, row, tile, list head, skeletons, styles).
- **Database:** schema 9 to 10, one added column. As with any schema change, a build that fails to start isn't put back automatically by the start guard.
- **Security:** a paired browser can make the service open one kind of link: the one the binding builds for the page's own session.
- **Not changed:** the skill, the plugin's hook list, notifications, the menu bar app and the CSP.
- **Left for later:** showing whether a session is listening (its own roadmap row; the header line leaves room for it), and jumping to a place inside a session, which the desktop app's link can't do today.
