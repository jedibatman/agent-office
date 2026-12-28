## Why

Three pieces of owner feedback from daily use (12/28/2026):

- Two buttons for commenting, Comment and Ask, are less useful than they seemed. One is enough.
- Once a thread is long enough to scroll, its close button scrolls away. It should stay in view, and a click outside the thread should close it.
- A thread is 416 px wide in every window, which is needlessly narrow in a large one.

## What Changes

- **One Comment button** on an item and at a selection's end, in place of Comment and Ask. The agent tells a question from feedback by its words: it answers a question in the thread and changes nothing because of it, and acts on feedback. Asks already made keep their tag, their pill and how they are delivered.
- **A thread's top line stays in view** while the thread scrolls: the quote, Previous and Next, and the close button.
- **A click outside closes an open thread,** and a comment box that is still empty. A half-written reply is kept, and a box with text in it stays open.
- **Wider threads:** 44 rem in windows of 1,440 px and wider, 52 rem from 1,920 px. Below that they stay 26 rem, or the bottom sheet.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: the item icons, the Comment control, the compose box, and how a pinned card closes, scrolls and is sized.
- `visual-identity`: what `DESIGN.md` says of comments.
- `claude-code-plugin`: the skill says how to read a comment that has no `ask`.
- `unattended-reopen`: the run's note says the same.

## Impact

- **Code:** `web/src/comment/`, `web/src/app.css`, `plugin/skills/agent-office/SKILL.md`, `crates/agent-office/src/service/runner.rs` (the note's text).
- **Docs:** `DESIGN.md`, `docs/guide.md`, `docs/architecture/concepts.md`, `docs/architecture/flows.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No schema, API or CLI change. The service still takes and delivers `ask`.
