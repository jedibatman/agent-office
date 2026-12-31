# Let a Page Change Its Type

## Why

A page keeps the type it was first published with. When the next round needs another kind of page (an options page whose answer leads to a plan, a draft that turns into a set of approvals), the agent has to publish a new address and leave a "Moved To A New Page" stub on the old one. The owner's open tab, link, comments and earlier answers stay behind. The owner met such a stub on 12/31/2026 and called it "another limitation that should be addressed".

The rule dates from the first version (`add-core-service`), with no reason recorded.

## What Changes

- **The next version can be another type.** Options, decisions, plan, draft, report and blocks pages can change to any other of these under the same id. Checks and work pages keep theirs, and nothing changes to one: their rows are live state, not versions, so a switch would erase them.
- **Only the session that owns the page can change its type.** A publish from another session with another type is still refused, which keeps today's protection against two sessions using one id by accident. The refusal says what the page's type is and what to do.
- **Every version and answer keeps the type it was made on,** so earlier answers and comments still read correctly.
- **Nothing you picked carries to another type.** The new form starts empty. What you had typed is shown above it to copy, and is never sent by itself.
- **An open tab says the page changed type,** and Submit waits until you have done something on the new page, so a click meant for the old page can't submit one you haven't read.
- `publish` prints the type a page changed from, so an agent notices a change it didn't mean.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-store`: a page's type can change; each version has its type; what happens to live state.
- `answers`: an answer is checked against, and keeps, its version's type.
- `agent-socket-api`: the `type_change_refused` error.
- `browser-api`: the type of an earlier version and of each answer.
- `cli`: `publish` prints `changed_type_from`.
- `browser-ui`: starting empty, keeping what you typed, the notice, holding Submit, and reading earlier answers.
- `claude-code-plugin`: what the skill says about the next round.

## Impact

- **Store:** `crates/ao-core` (`pages.rs`, `answers.rs`, `model.rs`, `error.rs`, `db.rs`) and migration `0013`. Schema 13.
- **Service and CLI:** `crates/agent-office` (`service/agent_api.rs`, `service/browser_api.rs`, `cli/publish.rs`).
- **Browser UI:** `web/src` (`views/PageView.vue`, `answer/`, `api.ts`, `types.ts`, `app.css`).
- **Plugin and docs:** `SKILL.md`, `docs/guide.md`, `docs/architecture/`, `DESIGN.md`, `docs/roadmap.md`.
- **Release:** if the build that carries this fails after it has moved the database to schema 13, the start guard can't put the previous build back by itself. If the migration itself fails, nothing changes and it can.
