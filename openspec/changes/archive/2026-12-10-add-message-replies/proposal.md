# Proposal: Add Message Replies

## Why

The owner sends a message from the box at the bottom of a page, or a comment on a report, but the agent can answer only through the page's status, result or a new version, all drawn at the top, or in chat. Finding the answer means scrolling back up and scanning, every time ([roadmap](../../../docs/roadmap.md#owner-requests-12102026), Owner Requests of 12/10/2026, item 1).

**Goal:** an agent replies to one person-made message or report comment, and the reply shows directly under it as a thread. The owner can reply back in that thread from the page's message box. A reply that lands out of view gets a note with a Show button, and the page never scrolls on its own. Item 3 (comments on any line) will reuse the thread; this change leaves room for it without building it.

## What Changes

- **Replies, stored apart.** A new `replies` table holds agent replies, each tied to the message or comment it answers and to its thread (owner decision, 12/10/2026). Threads are one level: the owner's message or comment, then agent replies and the owner's reply-backs in time order.
- **What an agent may reply to.** A person-made `message` on any page type, or a person-made `comment` on a report, on the page the session owns. Never a Submit (`answer` kind): its outcome stays in the result box. A reply aimed at a reply-back joins the same thread.
- **`agent-office reply`.** `agent-office reply <page> --to <answer-id> --text <file|-> [--client-id X] [--session S]` prints `{"id", "thread"}`, through a new socket route `POST /pages/{id}/replies`. Text is 1 to 4,000 characters; a resend with the same client id returns the same reply.
- **`agent-office thread`** (owner pick `read_back`, 12/10/2026). `agent-office thread <page> <answer-id>` prints a thread's entries as JSON lines through `GET /pages/{id}/threads/{answer}`, read-only, so an agent that lost context after a compaction can see what it already said.
- **Reply-backs are messages.** The owner's reply-back is an ordinary `message` answer with one new optional field, `data.thread`, the id of the message or comment that started the thread. It goes through the normal held, claimed, taken path, and `take` and the hooks show it with its thread. The `answers` table doesn't change.
- **Threads are kept while the page lives.** A message or comment that starts a thread, and every reply-back in one, is never pruned; replies go only when their page is deleted (owner decision, 12/10/2026).
- **Live.** A new event, `reply_added`, tells the browser to read the page again. Nothing else reacts to it.
- **The page.** Answers and Messages groups each thread under its first message, with agent replies marked as the agent's, no delivery status, and their text drawn as the same Markdown as summaries, with the existing safe renderer (owner pick `reply_format`, 12/10/2026). Entries are indented under the first one (owner pick `thread_look`, 12/10/2026). A Reply control on a thread sets a Replying To chip above the message box; Send then sends a reply-back. When a reply lands out of view, a pill at the bottom edge says the agent replied, with Show, which scrolls to the thread and moves focus there (owner decisions, 12/10/2026). It is not a toast.
- **The skill.** Agents answer messages and comments in their thread with `agent-office reply`, keep `status` for "working on it", and learn that `agent-office answer --kind message` is not a reply.
- **Docs.** The guide, the as-built architecture pages, the concepts page (a new agent contract) and the roadmap row.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `answers`: a message may name its thread; checks for that; threads kept from pruning; replies and their targets; reading a thread.
- `page-store`: the replies table; delete removes replies.
- `agent-socket-api`: the reply and thread routes, their checks and errors.
- `cli`: the `reply` and `thread` commands; `take` shows a reply-back's thread.
- `browser-api`: the page read lists replies; a person-made reply-back.
- `browser-ui`: threads, the Replying To chip, the reply pill, their accessibility.
- `live-updates`: the `reply_added` event.
- `claude-code-plugin`: delivery shows a reply-back's thread; the skill covers replies.
- `visual-identity`: `DESIGN.md` covers threads, the chip and the pill.
- `service-lifecycle`: opening creates schema 8 with `replies`; the replies migration.

## Impact

- **Schema:** one plain migration adding `replies` (`0008_replies.sql`, schema 8: `add-agent-host-seam` merged first with `0007_records_dir.sql`, so this change renumbered; see design, Ordering and Overlap). No table rebuild, no backup, no change to `answers`.
- **Rust:** `crates/ao-core/src/{replies,answers,shapes,pages,events,model,db,lib}.rs` and the new migration; `crates/agent-office/src/service/{agent_api,browser_api,runner}.rs`; `crates/agent-office/src/cli/{mod,reply,thread}.rs`. No change to the delivery text code: the thread rides in the message's `data`.
- **Web:** `web/src/types.ts`, `web/src/live.ts`, `web/src/answer/{AnswerList,MessageBox}.vue`, new `web/src/answer/{threads,replyNotes}.ts` and `ReplyPill.vue`, `web/src/views/PageView.vue`, `web/src/app.css`, `DESIGN.md`, `web/src/theme.css` if a token is added.
- **Plugin:** `plugin/skills/agent-office/SKILL.md`.
- **Tests:** new `crates/ao-core/tests/replies.rs` and `web/e2e/replies.spec.ts`; additions in `crates/ao-core/tests/{db,answers,pages,events}.rs`, `crates/agent-office/tests/{service,cli,hooks,browser_api,plugin_files}.rs`, `web/src/answer/*.test.ts`, `web/src/live.test.ts`, `web/src/design/tokens.test.ts`, `web/e2e/{a11y.spec,harness}.ts`.
- **Docs:** `docs/guide.md`, `docs/operations.md` (command list), `docs/architecture/{concepts,storage,flows,runtime,README}.md`, `docs/architecture/bindings/agent-host/claude-code.md` (commands that take `--session`), `docs/roadmap.md`.
- **Growth:** threads on a page that is never deleted, such as the Work Status board, are kept forever (accepted, design D3; listed in Known Gaps).
- **Owner questions on the plan page:** `thread_look`, `reply_format`, `read_back` and `pill_order` (design D11, D16, D17, D18). The plan is written for each recommended answer.
