# Proposal: Add Comment Popover

## Why

Commenting on a report works, but it fights the reader. The Comment button flickers in below the report while you are still dragging, the comment form opens there too, far from the words you picked, and the agent's answer lands in Answers and Messages, mixed with messages and hard to map back to its line ([roadmap](../../../docs/roadmap.md#owner-requests-12102026), Owner Requests of 12/10/2026, item 3, points a to c). Item 3 as a whole asks for comments on any line of any page type. The owner split it in two on 12/17/2026: this change gives reports the new way to comment, in the browser alone; `add-comments-everywhere` then takes it to every page type, with the service work that needs.

**Goal:** on a report, a comment starts where the selection ends, is written in place, and its thread lives behind its highlight, opened by hover, click or key, with a compact Comments index above the messages. Nothing the agent does opens anything or moves the screen.

## What Changes

- **A Comment control at the selection's end** (owner decision, 12/17/2026). Once a selection in the report is finished (pointer up or key up, never mid-drag), a small floating Comment control appears just after where it ends, on Elevation 3. It replaces the comment bar below the report.
- **The control opens into a compact box in place:** the quote on one truncated line, a text box, Cancel and Send, the counter, and the hint "Enter to send, Shift with Enter for a new line". Enter sends, as in the message box.
- **Only the Comment verb ships.** Ask needs a service flag and arrives with `add-comments-everywhere`; the control is laid out as a group so Ask can join it without moving anything.
- **Threads live behind their highlight.** Hovering a highlight shows its thread in a floating card (quote line, entries, Reply, pin). Clicking the highlight, or pressing Enter on its marker, pins the card open, docked at the column's right edge level with the highlight, until it is closed. Reply writes a reply-back inside the card once the agent has replied (owner, 12/17/2026).
- **Highlight markers:** amber highlight; a ring on hover; an underline while pinned; a clock while a reply is awaited; an accent dot for a reply you haven't opened. The markers are focusable buttons, drawn in a layer beside the report, so the report's own DOM and comment offsets are untouched.
- **A Comments index replaces comment threads in Answers and Messages.** Each row shows the quote, the comment, its state and Show (scroll to the highlight and pin its thread). Comments on older versions are listed there only. Messages stay below, as today.
- **Delivery states:** Not Delivered until the agent takes the comment, then Taken, then Replied, from what the browser already knows. A thread stops waiting once the agent replies.
- **The reply pill** counts a comment thread as seen when its index row comes into view or its card opens, and its Show opens that thread at its highlight.
- **Narrow windows and keyboard.** Below 56 rem a pinned thread opens as a bottom sheet; below 40 rem tapping a highlight opens it there, and the compose box opens there too; the OS selection menu is left alone. Keyboard users reach every thread through focusable markers and the index, and start a comment from a selection made with the browser's caret browsing (owner, 12/17/2026; a finer keyboard path comes in `add-comments-everywhere`).
- **Design and docs:** `DESIGN.md` gains the comment control, compose box, thread card, markers, Comments index and bottom sheet; the guide's report and thread text is rewritten; the roadmap splits item 3 into this change and `add-comments-everywhere` (planned).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: how a report comment is started, written and shown; highlights and their markers; the thread card; the Comments index; comment threads leaving the message list; the pill's rule for comment threads; narrow windows and keyboard use; the axe and keyboard checks over all of it.
- `visual-identity`: the new components in `DESIGN.md` and one more contrast pair (the hover ring on the highlight).

## Impact

- **Web:** new `web/src/report/comments.ts` (thread view models and states), `web/src/report/layer.ts` (geometry and hit testing), `web/src/report/finish.ts` (when a selection is finished), `web/src/report/CommentLayer.vue`, `CommentControl.vue`, `CommentBox.vue`, `ThreadCard.vue`, `CommentSheet.vue`, `CommentStatus.vue` and `web/src/answer/CommentIndex.vue`; `web/src/report/anchor.ts` (its text-node walker exported, behaviour unchanged), `web/src/report/ReportBody.vue` (a `charted` event after a live chart redraw); `web/src/report/ReportView.vue` (selection, painting, the layer; the bar, form and outbox list go), `web/src/report/report.css` (a pinned highlight), `web/src/answer/AnswerList.vue` and `threads.ts` (comment threads leave the rows), `web/src/views/PageView.vue` and `web/src/answer/replyNotes.ts` (the pill's rule, Show for comment threads), `web/src/icons/map.ts`, `web/src/app.css`.
- **No service, schema, route, event or CLI change.** Comments, replies and reply-backs keep their shapes; the agent sees exactly what it sees today.
- **Tests:** new `web/src/report/{comments,layer}.test.ts`, `web/src/answer/CommentIndex.test.ts` and `web/e2e/comments.spec.ts`; changes in `web/src/answer/{threads,replyNotes}.test.ts`, `web/src/design/tokens.test.ts`, and `web/e2e/{report,chart,code,layout,replies,a11y}.spec.ts` where they drive the old bar and form or find comment threads in the message list.
- **Docs:** `DESIGN.md`, `docs/guide.md`, `docs/architecture/README.md` (the Web UI paragraph and a Known Gap), `docs/roadmap.md`. `docs/architecture/concepts.md`, the binding pages, `flows.md` and `storage.md` don't change: no role, contract, route or stored shape changes.
- **Overlap:** none open at planning; `main` is `1df155b`. `add-comments-everywhere` follows this change and inherits D4, D6, D7, D10 to D12 and D14 (design, Decisions Carried to add-comments-everywhere).
