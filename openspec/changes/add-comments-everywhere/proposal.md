# Proposal: Add Comments Everywhere

## Why

Reading a page, the owner hits a line they don't understand or want changed, and on most pages there is no way to raise it on the spot. Comments work only on reports. On options, decisions, plan, draft and block pages the only outlets are a note sent with the answer and the message box, and both lose the place ([roadmap](../../../docs/roadmap.md#owner-requests-12102026), Owner Requests of 12/10/2026, item 3). [`add-comment-popover`](../archive/2026-12-17-add-comment-popover/) gave reports the new way to comment. This change takes it to every page type.

**Goal:** on any page, the owner can comment on or ask about an item or the exact words in it. The agent is told what the comment is about. An answer to an Ask shows on the page where the owner is waiting, and the comment stays with its words from version to version while they are still there.

The owner split the rest off on 12/23/2026. `add-comment-resolve` follows (Resolve, by the owner or the agent; it needs a migration), then `add-line-comments` (a "+" on code and diff lines, and starting on a line from the keyboard).

## What Changes

- **Comments on every page type.** Select words in a question, option, ask, plan section, draft, block, checks step, result box or summary, and the control from reports appears at the selection's end.
- **Comment on a whole item without selecting.** Two icons, Comment and Ask, sit inside an item's top right corner. They show on hover or keyboard focus, and always on touch. The rest of an option card still picks it, as today.
- **Ask.** A second verb beside Comment. It means "answer me, and change nothing because of this". The agent gets `ask: true` with the comment.
- **The anchor says what the comment is on.** It names the item and the part of it, with the offsets and the quote. On code and diffs it also gives the line. Report comments keep their shape.
- **Comments carry forward.** A comment from an earlier version sits on the version shown while its words are still in the same part of the same item. Otherwise it is Outdated: a dashed marker on the item, and a row in the Comments list. This amends D12 of `add-comment-popover`, which listed every older comment as "On version N".
- **Reply at once.** A comment's card offers Reply before the agent has replied.
- **The bottom pill follows an Ask.** "Waiting for the agent's answer", then "The agent answered" with Show. No toast and no macOS notification.
- **Unattended reopen.** An Ask can start a run. A plain comment rides along while its page is Waiting on You, and can start a run once it isn't.
- **Drafts open as text.** An editable draft shows its text, with Edit Text to change it, so its words can be selected. It opens in the box when it holds an edit you haven't sent.
- **Comments are kept while their page lives.** Today a comment nobody replied to goes after 7 days. This reverses a rule of 12/10/2026, so the owner confirms it at plan approval (design, Open Questions 1).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `answers`: comments on every page type, the anchor's item, part and code line, Ask, replying in a comment's thread before the agent has, and comments kept while their page lives.
- `unattended-reopen`: which comments can start a run, and what a run claims first.
- `browser-ui`: where comments can be started, item icons, Ask, comments carried across versions, Outdated ones, the pill for an Ask, drafts as text.
- `cli`: the comment shape `answer` takes, and `ask` in `thread`.
- `claude-code-plugin`: what the skill says about comments, Asks and older versions.
- `visual-identity`: the new pieces in `DESIGN.md` and their icons.

## Impact

- **Service:** `crates/ao-core/src/shapes.rs` (anchor, Ask), a new `crates/ao-core/src/comment_items.rs` (items and parts of a page version), `answers.rs` (prune, the claim), `replies.rs` (threads on every type, Reply at once), `runs.rs` (what starts a run), `crates/agent-office/src/service/runner.rs` (a run never holds riders alone).
- **Web:** a new `web/src/comment/` folder, holding the comment surface moved out of `web/src/report/ReportView.vue`, `anchor.ts`, `comments.ts`, `layer.ts` and `finish.ts` with their components, plus the item model; `web/src/views/PageView.vue`; the item markup in `web/src/pages/` and `web/src/blocks/`; `web/src/code/DiffView.vue` (a file attribute); `web/src/answer/` (the list, the pill).
- **Plugin and CLI:** `plugin/skills/agent-office/SKILL.md`; help text in `crates/agent-office/src/cli`.
- **No schema change, no new route or event.** `data` and `anchor` are stored as JSON. The database stays at version 11.
- **Docs:** `DESIGN.md`, `docs/guide.md`, `docs/architecture/` (`README.md`, `concepts.md`, `flows.md`, `storage.md`), `docs/roadmap.md`.
- **Overlap:** `fix-narrow-nav` should merge first (design, Ordering and Overlap).
