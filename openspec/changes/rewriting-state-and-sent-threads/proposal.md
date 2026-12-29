## Why

Two pieces of owner feedback from daily use (12/28/2026):

- A new comment's box closes on Send and leaves nothing in its place, so the owner has to find and open the thread again to see the reply.
- When feedback sends the agent back to the drawing board, the page still says Waiting and still takes a Submit, with only a line of status text to say it is being rewritten. That text is all an agent has: a page is open or closed, and the skill says not to publish over a page the owner still has to answer.

## What Changes

- **A sent comment shows its thread** where its box was, and the reply arrives there.
- **A reply counts as read only while it is in sight** in its open thread, for every comment. Until now that held only for Asks, and threads will now be open more often.
- **A new page state, Rewriting,** which the agent sets with `rewriting: true` and its next version clears. The page leaves Waiting on You, is tagged Rewriting wherever its state shows, and says so in a banner. Its form is locked, and the service refuses a Submit. Comments, messages and unsent picks are kept.
- **The skill says when to use it:** when a Submit on the page would no longer be any use. Any other feedback still waits for the next round. It also says what to do with a Submit taken meanwhile, and that no turn leaves a page locked.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `answers`: Waiting on You, and what a Submit is refused for.
- `page-store`: the `rewriting` state field, its clearing, and the listing.
- `browser-api`, `agent-socket-api`: the refusal's status, and the field in previews.
- `browser-ui`: the thread after Send, what counts as read, and the locked page and its tag.
- `notifications`: a rewritten page is announced when it is ready.
- `unattended-reopen`: comments on a page being rewritten, and the run's note.
- `claude-code-plugin`: the skill's rules.
- `cli`: `agent-office answers` lists pages being rewritten.
- `visual-identity`: what `DESIGN.md` says of the tag and the banner.

## Impact

- **Code:** `crates/ao-core/src/` (`shapes.rs`, `pages.rs`, `answers.rs`, `model.rs`, `error.rs`), `crates/agent-office/src/service/` (`agent_api.rs`, and the note's text in `runner.rs`), `web/src/` (`comment/`, `answer/replyNotes.ts`, `views/PageView.vue`, `pages/`, `list/`, `find/`, `preview/`, `app.css`), `plugin/skills/agent-office/SKILL.md`.
- **Docs:** `DESIGN.md`, `docs/guide.md`, `docs/architecture/concepts.md`, `docs/architecture/flows.md`, `docs/architecture/README.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No database migration: the state is stored as JSON. No new route or command.
