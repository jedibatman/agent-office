# Separate Yes-or-No Cards From Real Choices

## Why

A decisions page shows every proposed change with the same three buttons, Approve, Reject and Defer. The owner has been confused by them several times (12/16, 12/21, 12/30 and 12/31/2026), in two ways:

- **The buttons don't say what they do.** On one card the title asked about a timer, the reason argued for waiting, and Reject and Defer did the same thing. The owner asked "am i approving the wait or the change?"
- **The recommendation sits only in prose.** Four of six draft comments argued for skipping them, but nothing on the Skip button said so.

A mark on the button fixes only the second. The owner also pointed out that a card asking for approval should be one the agent recommends approving.

## What Changes

- **Yes-or-no cards** are only for a change the agent recommends. The buttons are Approve, marked Recommended, and Reject. The card must say why the agent recommends approving and what happens if the owner rejects.
- **Choice cards** are for everything else. The buttons are named after what they do, each says what happens, and the agent's pick carries the mark and its reason.
- **Defer is gone** from new yes-or-no cards.
- **Drafts** can mark Approve or Skip as the agent's pick, and must when a page holds several.
- **BREAKING:** `agent-office publish` refuses a decisions or draft page that leaves these out. The refusal says how to write the card.
- A page that only asks the owner to confirm facts ("Looks Right") says so with `confirmOnly` and keeps its plain buttons.

Pages published before the change look and work as they did.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-store`: the two kinds of ask, `confirmOnly`, a draft's `recommend`, and the checks at publish.
- `answers`: what a decision's `choice` may be.
- `agent-socket-api`: the `unclear_choice` error.
- `browser-ui`: the two cards, the mark on the buttons, and comments on the new text.
- `claude-code-plugin`: what the skill says about decisions and drafts.

## Impact

- `crates/ao-core`: `shapes.rs`, `error.rs`, `comment_items.rs`, `pages.rs`. No migration.
- `crates/agent-office`: the error's HTTP status.
- `web/src`: `pages/` (`shapes.ts`, `defaults.ts`, `Decisions.vue`, `Draft.vue`), `answer/`, `comment/items.ts`, `app.css`.
- `plugin/skills/agent-office/`: `SKILL.md`, and the decisions and draft examples.
- Docs: `DESIGN.md`, `docs/guide.md`, `docs/architecture/flows.md`, `docs/roadmap.md`.
