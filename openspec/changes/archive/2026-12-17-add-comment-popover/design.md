# Design: Add Comment Popover

## Context

See the proposal for why. What the code does today, read on `main` at `1df155b`:

- **Selection.** `web/src/report/ReportView.vue` listens to `selectionchange` on the document (`onMounted`, :140), reads the selection with `getComposedRanges({ shadowRoots: [root] })` into `ReportBody`'s open shadow root (:98), and keeps `selected` (an `Anchor`) or `tooLong`. It fires on every change, mid-drag included, which is the flicker the owner saw.
- **The old comment UI.** A sticky `.comment-bar` under the report shows Comment or the 500-character note (:164); pressing Comment opens `.comment-form` (`role="form"`, "Comment on the Report") with a quote, a three-row textarea, a counter, Cancel and Send Comment (:168); `.comment-outbox` lists this page's comments still in the outbox (:180). Enter in that textarea adds a line; it does not send.
- **Anchors.** `web/src/report/anchor.ts`: `anchorOf`, `rangeOf`, `locate` and `readAnchor`, UTF-16 offsets over the shadow root's text nodes, skipping `[data-ao-chart]` and `[data-ao-ui]` subtrees; `QUOTE_LIMIT` is 500. `locate` takes the offsets when the text there equals the quote, else the nearest occurrence, else null.
- **Highlights.** One CSS Custom Highlight, `ao-comment`, holding a `Range` per comment on the version shown (`paint`, :56). After painting on `filled` and `recoloured`, `unfoldTouched` (`web/src/code/unfold.ts`) opens folds a range covers. `report.css` styles `::highlight(ao-comment)` (`highlight` wash, `ink` text) and makes it transparent inside chart hosts and `[data-ao-ui]`. `ReportBody.vue` fills the root with `root.replaceChildren(fragment)` and emits `filled` and `recoloured`.
- **Sending.** `web/src/answer/outbox.ts`: in memory, one per tab, posts at once, retries network errors and 5xx with the same client id, ends on success or a 4xx (`state` `sending`, `waiting`, `failed` with `code`). The service accepts a comment for any version still kept (answers "Stale Answers Are Refused").
- **Threads.** `web/src/answer/threads.ts` `groupThreads` makes rows of answers and threads (a person-made message or comment with replies and reply-backs); `threadDomId` gives `thread-<first id>`. `AnswerList.vue` draws all of them, comments included, and its Reply emits to `MessageBox.replyTo`, which sets the Replying To chip. A reply-back is a message whose `data.thread` names the thread, and the service accepts it only when the thread already has a reply (`docs/architecture/concepts.md`, Person-made answers).
- **States the browser has.** `AnswerView.status` is `held`, `claimed`, `taken` or `set_aside` (with `set_aside_reason`); `statusWord` (`web/src/answer/status.ts`) says Held, Delivering, Taken, Set Aside; tags draw upper case, hence the TAKEN the owner saw. `outboxWord` says Sending…, Not sent yet, Not sent (code). `AnswerEntry.vue` already says "on version N" for a comment on another version.
- **The pill.** `PageView.vue` (:774–878) watches every `[data-reply-id]` row with one `IntersectionObserver`; `replyNotes.ts` (`readReplies`, `settle`, `markSeen`, `waitingThreads`, `nextThread`, `inViewEntry`) decides what waits. Show scrolls the oldest waiting reply's row into view and focuses its thread by `threadDomId`.
- **Popover precedent.** `web/src/preview/PageCard.vue` is a `popover="manual"` element in the top layer, placed from its anchor's box through Vue's style binding (CSSOM; the CSP allows it), placed again on resize. `web/src/icons/Tip.vue` shows on a rest that starts with a real pointer move (`web/src/ui/pointer.ts` `realMove`) and keeps itself open while the pointer is on it (WCAG 1.4.13). DESIGN.md's Page Card and Tooltips sections hold the timings (500 ms rest and 250 ms grace for the card, 150 ms for tooltips).
- **CSP.** `style-src 'self'`: no inline `<style>` or style attributes from markup; CSSOM writes are fine. Trusted Types on, with the `dompurify` and `vue` policies.
- **Tests that drive the old UI.** `web/e2e/report.spec.ts` `comment_on_selected_report_text`; `chart.spec.ts` (three tests use the Comment button and Send Comment); `code.spec.ts` (`late_colour_keeps_a_selection_in_progress` and `selection_in_code_controls_offers_no_comment` look for the Comment button); `layout.spec.ts` `boxes_span_the_column` measures `.comment-bar`, `.comment-form` and `.comment-outbox`; `replies.spec.ts` `reply_on_report_comment_shows_under_it` finds the thread in Answers and Messages. `harness.ts` `selectInReport` drags across text in 8 steps.

Where the code differs from what the plan request assumed:

- **Reply needs an agent reply first.** Mock-up 5's card holds Reply from the start. The service refuses a reply-back to a thread with no reply yet, so in a browser-only change the card can offer Reply only once the agent has replied (D21). The owner took this at plan approval; `add-comments-everywhere` relaxes the rule.
- **Highlights can't draw a ring.** `::highlight()` takes only colour, background, text decoration and text shadow, so the hover ring is drawn in a layer beside the report, as the markers are (D17, D20). The pinned underline is a text decoration, so it stays a highlight; `text-underline-offset` inside `::highlight()` wasn't verified in Chromium, so it isn't used.
- **`Range.getClientRects()` is too coarse for rings.** A range that wholly contains an element (a chart host, a code view's line numbers, a paragraph) returns that element's whole box, and a selection ending at offset 0 of the next block adds an empty box there. A `StaticRange` from `getComposedRanges` has no `getClientRects` at all. So rings and the control's place are measured per text node (D17).
- **The message box hint differs from the owner's wording.** `MessageBox.vue` says "Enter to send, Shift or Cmd with Enter for a new line"; the owner picked "Enter to send, Shift with Enter for a new line" for the compose box. Both take any modifier with Enter as a new line (`messageKeys.ts`); the compose box and card reply box use the owner's wording (D3).
- **"Taken" already exists; "Not Delivered" doesn't.** Held and claimed (Delivering) both become Not Delivered for comments (D9). Messages keep their words.
- **Reports have no Submit.** D13 changes nothing in this change; it binds `add-comments-everywhere`.
- **`style` attributes.** `PageCard` places itself through `:style`, which leaves a `style` attribute; `blocks.spec.ts` forbids those only inside `.blocks-page`. The comment layer sits outside any page body, so the same placement is safe here and on block pages later (D19).
- **`highlightsFromPoint`.** Nothing in the repo uses it, and support across Chromium and Safari wasn't checked at planning (no browser docs were fetched). The plan doesn't rely on it (D18).

## Goals / Non-Goals

**Goals**
- A comment starts at the end of a finished selection and is written in place.
- A thread is read behind its highlight, by hover, click or key, and the message list holds messages only.
- Every comment surface follows "Nothing an Agent Does Moves the Screen".
- The report's DOM and text, and so every anchor, are untouched.
- Narrow windows have a full path, reading and writing; the keyboard reads every thread, and starts a comment through caret browsing (D16).
- Room left for Ask, Resolve and Outdated without re-laying anything out.

**Non-Goals**
- Comments on any page type other than reports, the anchor model, Ask, Resolve, carrying comments across versions, Outdated highlights, and any service, schema, route, event or CLI change: all in `add-comments-everywhere`.
- Editing or deleting a sent comment.
- Unseen-reply state that lasts across reloads or tabs.
- Overlapping comments in separate colours: two comments on the same text share the wash; the hover card lists both and their markers sit side by side (D7, D18).
- Touch gestures beyond a tap and the system's own selection (D2, D15).

## Decisions

D1 to D15 are the owner's picks on the decisions page of 12/17/2026, in the order asked. D16 onward were drafted by planning; the owner took D16, D21 and D25 at plan approval (Resolved at Plan Approval), and the rest stand as planning's. Decisions that belong to `add-comments-everywhere` are listed again under Decisions Carried to add-comments-everywhere.

### D1. Two Changes, Reports First (Owner, 12/17/2026)

Item 3 ships as two changes. This one is the new comment interaction on reports only, in the browser, with no service, schema or CLI change. `add-comments-everywhere` follows with the anchor model, comments on every page type, Ask and Resolve, carrying comments across versions and the unattended-reopen rule.

Why: the interaction is the part the owner felt daily, and it can be built and tried on reports, where comments already exist, before the service work. Splitting keeps each review small and lets the owner adjust the feel before it spreads.

### D2. The Comment Control Appears Once the Selection Is Finished (Owner, 12/17/2026)

A selection is finished on a mouse or pen `pointerup`, or on a `keyup` that leaves a non-collapsed selection in the report. `selectionchange` only records the current anchor; it never shows anything. While a pointer is down (`pointerdown` seen, no `pointerup` yet) nothing shows. Touch is different: a long press ends in `pointercancel`, and dragging a selection handle sends no pointer events at all, so a selection whose last pointer was touch (or, with no pointer seen, on a `(pointer: coarse)` device) finishes once `selectionchange` has been quiet for 400 ms. When the control appears, a polite status says "Comment available" (D29). The control is a small floating button, Comment, on Elevation 3, placed just after the end of the selection's last line box: the last client rect of the selection's range, whichever direction the selection was made. It flips to the left of that point when it would leave the window, and then sits below the line, so it covers none of the selected text (group 3). It replaces the comment bar.

Why: the owner's point (a): the control should come only when the selection is done, and sit where the eye already is.

Passed over: a delay after `selectionchange` (still shows mid-drag on a slow drag); placing at the pointer (wrong for keyboard and backwards selections).

### D3. The Control Opens Into a Compact Box in Place (Owner, 12/17/2026)

Pressing Comment turns the control into a compose box anchored under the selection's end: the quote on one line, cut with "…" (CSS `text-overflow`, the full quote as the line's `title` and in the box's accessible description), a three-row textarea named "Comment", the counter "n / 4,000", Cancel and Send, and the hint "Enter to send, Shift with Enter for a new line". Keys follow `messageKey` (`web/src/answer/messageKeys.ts`): Enter sends, any modifier adds a line, input-method Enter is left alone. The box is about 26 rem wide, the page card's width, and kept inside the window.

The selection is kept while the box opens (the control's `pointerdown` is prevented, as the old button's `mousedown` was), then left to the browser: typing in the box clears it as usual. The anchor and version are taken when Comment is pressed and kept until Send, and the box keeps its place across new versions (D19).

Sending hands the comment to the outbox, closes the box and says "Comment sent" in the polite status (D29).

Comment pressed on a newer selection while the box is open (owner, at the branch review, 12/17/2026): the box starts again on the new quote, anchor and version, and keeps its text when that isn't blank, so selecting again to widen or narrow the quote keeps what you typed. It opens with focus in its text box, the caret after the text. Under 40 rem the box takes the sheet from a pinned thread, which closes; a half-written reply there is kept, because a card's reply box is kept per thread (by its client id) while it holds text, and comes back, without taking focus, when the thread is next pinned. Keying it by thread was the simpler of the two ways the review offered: the other, not closing the thread while its reply holds text, would have kept a hidden thread pinned behind the box. The same keeping covers a click on the highlight that closes the card and the first click of a double-click (D5).

Cancel and Escape give focus back to where it was before Comment was pressed. From the keyboard that was the control's own button, which goes when the box opens, and focus would fall to the page's body with the selection lost. So in that case, while focus is still in the box and nothing newer is selected in the report, Cancel and Escape put the selection back (`setBaseAndExtent`) and bring the control back, with focus on Comment, when the box's version is the one shown and the quote is still at its offsets; a further Escape then closes the control (D28). Sending, or a quote that has moved or gone, leaves a collapsed selection at the quote's end where it is still in the report, so caret browsing goes on from there. A newer selection, its control and focus are left alone.

Why: the owner's point (c), with the message box's Enter rule (`enter-sends-message`) so both text boxes behave alike.

### D4. Comment Now, Room for Ask (Owner, 12/17/2026; Layout by Planning)

Only Comment ships. Ask (a comment that asks for an answer, flagged so the agent treats it as a question) needs a service flag and ships in `add-comments-everywhere`.

The layout leaves room for it: the control is a `role="group"` named "Comment on the selection" holding one button now, laid out as a row that grows to the right from its left edge, and the compose box's heading line names its verb ("Comment"). Adding Ask is a second button in the group and a second heading word, with no change to placement, flipping or tests of position.

Why room now: mock-up 12 (two verbs) was shown, and the owner kept two verbs as the direction. Building the control as a one-button group costs nothing today and keeps the next change from re-testing placement.

### D5. Threads Live Behind Their Highlight (Owner, 12/17/2026)

Hovering a highlight shows its thread in a floating preview card: the quote line ("On" and the quote), your comment, the agent's replies (Agent tag, Markdown as in summaries) and your reply-backs, Reply (D21) and a pin button. Where highlights overlap, the preview lists every thread under the pointer, each with its own pin button. Clicking the highlight (a `click` with `detail === 1`, its pointer down and up within 4 px, leaving a collapsed selection, and no `a` or `button` in its composed path, so double-clicks select words and links work; the first click of a double-click is an ordinary single click and pins, so the double-click's second press takes that pin back, and the card shows for that moment), pressing the pin, or Enter or Space on its marker, pins the card (where several overlap, the click pins the shortest quote), docked at the report column's right edge (the right edge of `.report-host`'s box, less `md`), with its top level with the highlight's first line box; if docked there it would cover the highlight (a highlight reaching under the card), it docks below the highlight's last line instead. A pinned card stays until closed: its close button, a second click on the highlight, Enter on the marker, Escape (D28), or pinning another thread. Closing it returns focus to the marker when focus was inside it; if a new version has left its quote unfound, the marker is gone and focus goes to the comment's index row instead. One hover card and one pinned card at most; hovering the pinned thread's highlight adds nothing. Under 56 rem the pinned thread opens in the bottom sheet instead (D15).

Nothing opens on its own: no event, reply or version opens, closes or moves a card (spec "Agents Open No Comment Surface").

Why: the owner's point (b): threads hide behind their highlight, show on hover, and can be kept open over the content.

### D6. A Thread Stops Waiting When the Agent Replies (Owner, 12/17/2026; Reply-Back Rule by Planning)

A thread ends with a reply or with Resolve. Resolve needs stored state and is carried. In this change a thread awaits the agent until an agent reply is its newest entry. Planning adds: a reply-back from you after that reply makes the thread await the agent again, with the reply-back's delivery state, because your reply-back is a new question to the agent and the clock should say so.

Why: the owner's rule, applied to each round of the thread.

### D7. Highlight Markers (Owner, 12/17/2026; Mechanism by Planning)

- **Idle:** the amber `highlight` wash, `ink` text (`ao-comment`).
- **Hover:** a 2 px `waiting` ring around each line box of the highlight, drawn in the comment layer (D17), `aria-hidden`.
- **Pinned:** the ring stays and the text is underlined, 2 px `ink`, through a second highlight, `ao-comment-pinned` (no `text-underline-offset`: unverified inside `::highlight()`). Ring alone versus ring and underline keeps hover and pinned apart at a glance; the open card is the second cue.
- **Awaiting a reply:** a clock icon (Lucide `Clock3`) in `waiting`, 12 px, at the highlight's end.
- **Unseen reply:** an 8 px `primary` dot at the highlight's end.
- **Outdated** (dashed underline, muted): carried. Reports can't tell it cheaply: telling it means checking an older comment's quote against the new version, which is the carry-forward rule of D12, so it lands with that rule. Here a comment on another version has no highlight and is listed in the index (D25).

A marker exists for every highlight, also when idle: it is the highlight's keyboard handle (D15). An idle marker draws nothing until it has focus or its highlight has the pointer, when it shows a 12 px speech-bubble icon (Lucide `MessageSquare`). Markers sit at the top right of the highlight's last line box, raised like a footnote mark, so they cover at most the top of the next character. Markers whose places fall within 12 px of each other are set side by side, in document order of their quotes' starts, so none covers another. A marker whose highlight ends inside a code view scrolled so that end is out of sight is hidden (D17).

### D8. A Comments Index Replaces Comment Threads in the Message List (Owner, 12/17/2026)

Comments and their threads leave the message rows. When a page has comments, Answers and Messages starts with "Comments (N)", a compact list, then "Messages" over the message rows as today. A row: a 3 px `highlight` left edge, the quote (one line, ellipsed), the comment (one line, ellipsed), the state with its icon, and Show. Show scrolls the highlight into view (`block: 'center'`) and pins its card with focus inside (D25 for rows with no highlight). Order: comments on the version shown in the order of their `start` offsets once located (so report order), then the rest by version, newest first, oldest first within one. Comments still in the outbox are rows too, with Dismiss when refused, which replaces `.comment-outbox` (removed in group 5, not before, so a refused comment is always visible somewhere).

Why: the owner's point (b) and the mock-up: the index keeps every comment findable, older ones included, without mixing them into the conversation.

### D9. Delivery States From What the Browser Already Knows (Owner, 12/17/2026; Mapping by Planning)

The browser already knows `status` (held, claimed, taken, set aside) and the outbox state, so no service change is needed:

| Source | State |
|---|---|
| Outbox `sending` or `waiting`; `held`; `claimed` | Not Delivered |
| `taken` | Taken |
| `set_aside` | Set Aside, with its reason |
| Outbox `failed` | Not Sent (code), with Dismiss |
| An agent reply is the thread's newest entry | Replied |

A thread awaits the agent (clock) while Not Delivered or Taken. Messages keep Held, Delivering, Taken and Set Aside.

Why: the owner's three words; the mapping folds the two words the owner didn't want to see (Held, Delivering) into Not Delivered.

### D10. Reach: Every Page Type, Agent-Written Text Only (Owner, 12/17/2026; Carried)

See Decisions Carried. In this change only reports.

### D11. Anchor: Item, Part, Offsets, Quote and Code Location (Owner, 12/17/2026; Carried)

See Decisions Carried. Reports keep `{start, end, quote}` here.

### D12. Versions: Carry Forward or Mark Outdated (Owner, 12/17/2026; Carried)

See Decisions Carried. Here, a comment on another version is listed in the index only (D25).

### D13. Comments Never Block Submit (Owner, 12/17/2026)

Comments never block Submit, and Waiting on You is unchanged. Reports have no Submit and a comment doesn't make a report wait, so this change has nothing to build for it; it binds `add-comments-everywhere` on question pages.

### D14. Unattended Reopen (Owner, 12/17/2026; Carried)

See Decisions Carried. Reports keep today's rule: a comment or message can reopen a session that asked for it. Nothing changes here.

### D15. Narrow Windows and Keyboard (Owner, 12/17/2026)

- **Below 56 rem (planning):** pinning opens the thread in a bottom sheet instead of a docked card: full width, `surface`, `lg` top corners, Elevation 3, at most 70% of the window's height, scrolling inside, a grab bar drawn for looks only, a close button, Escape closes. Hover cards still show from 40 rem up. Why 56 rem: a pinned card stays open while you read, and docked beside a column narrower than a 26 rem card plus a 30 rem line of text it would cover most of the text; a hover card goes by itself, so it can stay. Capping the card's width against the column was passed over: a card under about 20 rem wraps every reply into a ribbon.
- **Below 40 rem:** no hover cards. Tapping a highlight (a pointer up within 4 px of its down, on the highlight) opens the sheet too. Comment opens the compose box in the same sheet (planning: a box under a selection on a phone sits under the keyboard). The page never prevents `contextmenu` or `selectstart`, so the system's own selection menu works; the Comment control sits below the selection's last line, where that menu isn't.
- **Keyboard:** each highlight's marker is a focusable button, named "Comment: " with its quote (cut to 80 characters) and its state, in document order in the comment layer, after the report's own content, the Comment control and the compose box in the tab order (branch review). Focus on a marker shows the hover card; Enter or Space pins it. The index lists every thread.
- **Starting a comment from the keyboard:** caret browsing (D16).

### D16. Starting a Comment From the Keyboard: Caret Browsing (Owner, 12/17/2026)

The owner picked (c) at plan approval: nothing to build in this change. A comment starts from a selection, and a keyboard user makes one with the browser's caret browsing; that selection finishes on `keyup` as a mouse one does (D2). Without caret browsing the keyboard can read every thread (markers, Enter to pin, the index) but can't start one.

Why: the owner's reason on the decisions page was "Nothing to build", accepting that the keyboard can read threads but not start one without caret browsing. The finer path is carried to `add-comments-everywhere`, built on its item anchors (D11).

Passed over: a "Comment on section" button per heading (planning's recommendation: coarse quotes, and a stopgap the next change would replace); a comment mode that makes paragraphs and code lines focusable (dozens of tab stops, and long paragraphs need cutting rules, better built once on item anchors).

### D17. The Comment Layer: Beside the Report, Never in It (Planning, 12/17/2026)

Everything comments add is drawn outside the shadow root:

- `ReportView` holds `.report-host` and, after it, a `CommentLayer`: a `position: absolute` box over the host, placed from a zero-height `position: relative` anchor just after it (`.report` itself stays unpositioned: positioning it made Chromium paint a chart under a comment highlight differently, and `comment_across_chart_leaves_chart_unhighlighted` failed every run), `overflow: clip`, `pointer-events: none` except on its buttons. It draws rings and markers from `lineBoxes` (Interfaces, Group 2), less the host's box, so they scroll with the page for free.
- `lineBoxes` measures per text node, never the whole range: it walks the text nodes the anchor walker counts (`anchor.ts` `textNodes`, now exported, which skips `[data-ao-chart]` and `[data-ao-ui]`), takes each node's part of the range as a live `Range` (a `StaticRange` from `getComposedRanges` is turned into one first), drops zero-width rects (a range ending at offset 0 of the next block), merges per line, and clips each box to its text node's nearest scrolling ancestor inside the root (a code view that scrolls sideways). `end` is undefined when the last box's end is clipped away, and the marker is hidden.
- It places again, batched in one animation frame, on `filled`, `recoloured`, a new `charted` event from `ReportBody` (emitted after `drawCharts` redraws from a state patch, which emits nothing today and needn't change the host's size), a `ResizeObserver` on the host, `ao-unfold` and `toggle` events and clicks on `[data-ao-ui]` controls inside the root (folds, Split), `scroll` events captured on the root (a code view scrolled sideways), and font loading (`document.fonts.ready`, then each `loadingdone`). It never scrolls or moves focus.
- Inserting markers into the report (as `data-ao-ui` elements) was passed over: it splits text nodes, mutates agent markup on every paint, reflows the text the person is reading, and breaks the spec's "without changing its DOM".

### D18. Hover by Range Rectangles (Planning, 12/17/2026)

Highlights can't be hovered or focused. `pointermove` on the report host (one listener, its work batched per animation frame) tests the pointer against each painted range's line boxes (`lineBoxes`, so clipped and chart-free), inflated by 2 px; every hit is hovered, in document order, and the preview lists them all (D5). A rest counts only after a real move (`realMove`), so text rewrapping under a still pointer opens nothing. `CSS.highlights.highlightsFromPoint` was passed over: it returns highlights, not which comment's range, needs our own mapping anyway, and its support in Safari wasn't checked; the rect test is the same everywhere and unit-testable (`layer.ts`).

### D19. Placement: Top-Layer Popovers in Page Coordinates (Planning, 12/17/2026)

The Comment control, the compose box and the hover and pinned cards are `popover="manual"` elements (no light dismiss; we decide when they close), so they float above sticky bars and stacking contexts, with `position: absolute` and page coordinates (client rect plus `scrollX`/`scrollY`), so they scroll with the text they belong to. Their place is set through Vue's style binding, as `PageCard`'s is (CSSOM; outside any `.blocks-page`, so the block pages' no-`style` test isn't touched). Each is placed when it opens and, measured again from its text's line boxes, when the window is resized (the compose box only while its version is the one shown), and never because of anything the agent does: a pinned card or open compose box keeps its place across a new version even if its text moved (spec "Agents Open No Comment Surface"). The bottom sheet is `position: fixed` across the window's bottom edge, a top-layer popover too. Unlike the other surfaces it would hide what is fixed there and what you scroll or Tab to near the window's foot, so while it shows it publishes its height as `--ao-sheet-inset` on the root element (through the CSSOM, followed by a `ResizeObserver` it disconnects when it goes): the reply pill and the toasts sit that much higher, and the page keeps it as bottom padding and as `scroll-padding-bottom`, so a focused or scrolled-to control, Send included, stops above the sheet.

`PageCard` is `position: fixed` in client coordinates; an `absolute` element in the top layer is new here. Its containing block is the initial containing block, so document coordinates (client rect plus `scrollX`/`scrollY`) are right and it scrolls with the page; `comment_popovers_scroll_with_the_page` proves it with the page already scrolled before opening. This assumes the document scrolls, not an inner box, which is true of every page view today.

Being in the top layer, these surfaces draw over everything fixed or sticky: the toasts, the reply pill and a chart table's sticky header row. Nothing on the page is a sticky header or a sticky message box today (the old `.comment-bar` was the only sticky bar, and it goes). The overlap is accepted: a hover card goes by itself, a pinned card's body scrolls past 60% of the window's height so it never fills the window, and the person can scroll it clear or close it; the pill and toasts keep their own places and are never moved for a card.

### D20. Highlights and Their Styles (Planning, 12/17/2026)

- `ao-comment`: every located comment on the version shown, as today.
- `ao-comment-pinned`: the pinned comment's range, painted over `ao-comment` (`priority` 1), `text-decoration: underline 2px var(--ao-ink)`, with no `text-underline-offset`. Like `ao-comment`, transparent inside chart hosts and `[data-ao-ui]`.
- The hover ring and markers are layer elements (D17), not highlights.
- Comments still in the outbox for the version shown are painted too, except one the outbox has given up on (D23).

### D21. Replying in the Card (Planning; Owner at Plan Approval, 12/17/2026)

Reply in a card opens a reply box inside the card (Reply in a hover card first pins its thread, then opens the box in the pinned card, since a hover card goes when the pointer leaves): a textarea named "Reply", the counter, the hint, Cancel and Send; keys as in the compose box. Send hands `{kind: 'message', version: <shown>, data: {text, thread: <comment id>}}` to the outbox, the same body the message box's chip sends. The reply-back then shows in the card, not in the message list (D8). Reply shows only once the thread has an agent reply, since the service refuses a reply-back to a thread without one (Context); before that the card shows the state ("Not Delivered" or "Taken") in place of Reply. Message threads keep the chip.

Why: replying where you read keeps the thread in one place; sending to the message box would carry you away from the highlight. Reply-only-after-the-agent departs from mock-up 5; the owner took it at plan approval (Open Question 2, option (a)), and `add-comments-everywhere` relaxes the service rule so Reply shows at once.

### D22. The Pill and the Unseen Dot Share One Rule (Planning, 12/17/2026)

`replyNotes.ts` keeps its rules and gains one pure lookup, `sightOf`. `PageView`'s observer also watches the index rows (`data-comment-thread="<comment id>"`) and records each row's last sighting in a `threadInView` map beside today's `inView`. The in-view lookup for a reply becomes: its own `[data-reply-id]` row's sighting if it has one, else true when its thread's card or sheet is open, or its thread's index row's sighting: an open card wins where the row is out of view (the spec's "or").

Today `settle` runs only in `onSight`, which fires when an observed row's visibility changes. A message reply adds a new row, which the observer reports at once. A comment reply adds no row (it shows in a card), and its thread's index row is already observed, so no report comes and the reply would never settle: no pill out of view, and never marked seen in view. So the watch on replies, after `readReplies` and `watchRows`, also calls `settle` at once with the recorded sightings; a reply whose rows have no sighting yet stays a candidate until the observer reports, as today. `onSight`'s second loop, which marks a waiting thread seen when its reply's row is in view (`inView.get(w.reply)`), uses `sightOf` too, so scrolling a comment's index row into view clears its waiting reply. When a thread card or sheet opens, `ReportView` emits `seen(thread)` and `PageView` calls `markSeen`. The unseen dot (marker and index) is "the thread is in `waitingThreads(notes)`", passed down as a prop. Show, for a comment thread, calls `ReportView`'s exposed `showThread(id)` (scroll the highlight into view and pin, or open the card at the index row when there is no highlight); `takeNotes`' focus fallback finds the index row by `threadDomId`, which the row carries.

Why: one notion of "you've seen it" for the pill and the dot. Kept per tab, like the pill, so a reload shows Replied without the dot; lasting unseen state would need storage and is a non-goal.

### D23. Pending Comments Paint at Once (Planning, 12/17/2026)

A comment in the outbox for the version shown is painted and marked Not Delivered as soon as it is sent (while `sending` or `waiting`; a `failed` one is not painted and shows only in the index as Not Sent), so the highlight appears with Send rather than after the next page read. When the service lists it, the outbox item is gone and the stored comment takes its place (matched by `client_id`, as `match-answers-by-client-id` does for answers), so nothing flickers. The outbox drops an item as soon as its POST succeeds, before the page reads its answers again, so `ReportView` keeps its own `sent` list: each comment it sends, from Send until the page lists it by `client_id`. The outbox's items and those `sent` copies the outbox no longer holds are what `commentThreads` reads as pending. A refused comment's copy leaves `sent` as soon as `send` resolves to the refusal, so only the outbox's `failed` item remains (unpainted, Not Sent) and nothing can bring the copy back once the item is dismissed or forgotten. Markers are keyed and pins tracked by client id, so the marker stays the same element when the stored comment replaces the sent one.

### D24. Timings and Sizes (Planning, 12/17/2026)

- Comment control: shown on the finishing `pointerup` or `keyup`, no delay; for touch, after 400 ms without `selectionchange` (long enough to cover a handle drag's pauses, short enough to feel like the lift).
- Hover card: 300 ms of rest, 250 ms grace after the pointer leaves both highlight and card. Between the tooltip's 150 ms and the page card's 500 ms: reading text moves the pointer over highlights often, so not instant, but a person who stops on one shouldn't wait.
- Card width about 26 rem (the page card's); its body scrolls past 60% of the window's height.
- Sheet: at most 70% of the window's height; pinned threads use it under 56 rem, everything under 40 rem.
- Click versus drag: 4 px.
- Quote in a marker's name and the index: 80 characters, cut with "…" (`chipQuote`).

### D25. Comments Without a Highlight (Planning, 12/17/2026)

A comment on another version, or one on the version shown whose quote `locate` can't find (a diff's header lines among them), has no highlight. Its index row says "On version N" or "Text not found", beside its state, and its Show pins its card beside the row (docked at the column's right edge, level with the row) at 56 rem and wider, or opens the sheet below that (D15). Its thread, Reply included, works as any other. One word, Show, on every row, as mock-up 9 draws it; the note beside the state says why it opens there. The owner took this at plan approval (Open Question 2, option (a)); a separate Open was the first draft.

### D26. Docs (Planning, 12/17/2026)

Per AGENTS.md "Keeping Docs Current", each in the group whose work it describes:
- `DESIGN.md`: Components gains a Comments section (control, compose box, highlight states, markers, cards, index, sheet; groups 2 to 6, each adding its part), Icons names the new icons (group 2), Threads says comment threads live in their cards (group 5). The Layout paragraph's list of boxes that span the column loses "the report's comment bar, form and outbox" (bar and form in group 3, outbox in group 5). The Reply pill paragraph's "nothing but Reply, Clear and Show scrolls the page or moves focus" gains the comment controls that do (Comment, a marker's Enter, a card's Reply, Show in the index), in group 5.
- `docs/guide.md`: the report paragraph (selecting, the control, the box, highlights, cards, the index; groups 3 to 5), Threads (comment threads in their cards; group 5), narrow windows, and the keyboard: reading threads by their markers and the index, and starting a comment from a caret-browsing selection (group 6). The code paragraph's "kept but not highlighted" for a diff's header lines gains "and listed in the Comments index as Text not found" (group 5).
- `docs/architecture/README.md`: the Web UI paragraph names the comment layer and `comments.ts` (group 2); Known Gaps gains "Unseen replies are per tab" only if the owner doesn't take that as a choice at plan approval (group 6 rechecks the list).
- `docs/roadmap.md`: item 3's row splits into this change and `add-comments-everywhere` (planning commit); In progress at task 0.3; Done at archive.
- No change to `concepts.md`, the binding pages, `flows.md`, `storage.md` or `security.md`: no role, contract, route, stored shape or security rule changes. The Owner UI still draws agent text as text and reports as sanitised markup.

### D27. One Change, Groups Reviewed One by One; Tier T2 (Planning, 12/17/2026)

The work is one change, built in the groups of `tasks.md`, each reviewed before the next starts, then a T2 branch review (four reviewers and a verifier). T2, not T3: no CSP, sanitiser, auth, schema, release or update path changes; exported web module signatures and the pill's rule do.

### D28. Escape Closes One Surface at a Time (Planning, 12/17/2026)

One `keydown` listener on the document handles Escape for comment surfaces, so a click-pinned card (which leaves focus where it was) can still be closed from the keyboard. It does nothing when the event is already `defaultPrevented`, or when focus is inside another dialog or popover (the finder, the delete dialog, a page card), which keep their own Escape. If focus is inside a comment surface, that surface closes. Otherwise, unless focus is in another text box (the message box keeps its own Escape), the first open of these closes, one per press: the hover card, the compose box, a card's reply box, the pinned card, then the Comment control. Closing a compose box opened from the control's own button brings the control back first while focus is still in the box and nothing newer is selected (D3), so a second Escape closes it. The hover card comes first because dismissing a passing preview (WCAG 1.4.13) shouldn't undo anything you set up; then the things you were writing, then reading, then the control. Focus returns as in D3, D5 and D21.

### D29. What Screen Readers Hear (Planning, 12/17/2026)

- A marker carries `aria-expanded` (true while its card is pinned) and `aria-controls` (the open card's id, absent when none).
- A hover card is a preview: no `dialog` role, reachable from its marker by `aria-describedby` while open. Pinned, the same card becomes a labelled non-modal `role="dialog"` ("Thread: " and the quote); the sheet is one too.
- One visually hidden polite status for comments, beside the pill's: "Comment available" when the Comment control appears, or its note "Comments can quote at most 500 characters." when the selection is over the limit; "Comment sent" when a comment or card reply is handed to the outbox. It says nothing for agent events (the pill's status already says "The agent replied").

## Decisions Carried to add-comments-everywhere

These are the owner's picks of 12/17/2026 that the next change builds. This change must not close them off.

- **D4, Ask.** A second verb beside Comment, with a service flag so the agent knows an answer is wanted. This change leaves the control as a one-button group and the box's verb on its heading line.
- **D16, a finer keyboard path.** A way to start a comment without caret browsing, built on D11's item anchors (for example, an item or code line taking focus and offering Comment). This change starts comments only from a selection.
- **D21, Reply at once.** The service accepts a reply-back to a comment thread before the agent has replied, and the card offers Reply from the start, as mock-up 5 draws it. This change offers Reply only after an agent reply.
- **D6, Resolve.** A thread ends with a reply or with Resolve; Resolve is stored state, so it needs the service. The state model of `comments.ts` gains Resolved.
- **D7, Outdated.** Dashed and muted, for a comment kept from an older version whose text moved or changed. This change shows such comments in the index only.
- **D10, Reach.** Every page type, agent-written text only: summaries, plan sections, draft text, option and decision text, block text, code and diff lines, never the owner's own inputs.
- **D11, Anchor.** Item, part, offsets within the item, quote, and code location `{file?, side?, line}`; the service checks the item exists in the version.
- **D12, Versions.** A comment carries forward when its item is unchanged and its quote is found in it; otherwise it is marked Outdated and kept in the index.
- **D13, Submit.** Comments never block Submit and don't change Waiting on You on question pages.
- **D14, Unattended.** On question pages, comments ride along with the next run (only Submit and messages start one); reports, checks and work pages keep today's rule, where comments and messages can reopen a session.
- **D15 at large.** The bottom sheet, markers and index apply on every page type.
- **Placement on block pages (D19).** Popovers stay outside `.blocks-page`, so its no-`style` test holds.

## Global Constraints

- **No service change:** no Rust, schema, route, event, CLI, skill or plugin change. The bodies sent are today's: a comment `{version, kind: 'comment', client_id, data: {text}, anchor: {start, end, quote}}`; a card reply `{version, kind: 'message', client_id, data: {text, thread}}`.
- **The report's DOM is untouched:** nothing comments add goes into the shadow root. `anchor.ts` behaves as today; its text-node walker `textNodes` is exported so `layer.ts` skips exactly what anchors skip.
- **CSP unchanged;** no inline `<style>`, no new Trusted Types policy, no HTML sink; agent text (quotes, replies) only as text nodes or through `Markdown.ts`.
- **Limits:** quote 500 code points (`QUOTE_LIMIT`), text 4,000 code points.
- **Words:** "Comment", "Send", "Cancel", "Reply", "Pin thread", "Close thread", "Comments can quote at most 500 characters.", "Enter to send, Shift with Enter for a new line", "Not Delivered", "Taken", "Replied", "Set Aside", "Not Sent (<code>)", "On version N", "Text not found", "Show", "Dismiss", "Comments (N)", "Messages", "Comment available", "Comment sent".
- **Highlights:** `ao-comment`, `ao-comment-pinned` (priority 1, `ink` underline 2 px, no offset).
- **Tokens:** existing only: `highlight`, `ink`, `waiting` (ring, clock), `primary` (dot), `surface`, `line`, Elevation 3. One new contrast check: `waiting` on `highlight` ≥ 3:1 (`comment_ring_meets_contrast`); `PAIRS` stays at 56.
- **Icons:** new map names `comment` (`MessageSquarePlus`, the control), `comment-idle` (`MessageSquare`, a focused idle marker), `awaiting-reply` (`Clock3`); existing `pin`, `unpin`, `dismiss`.
- **Timings:** control at once, or after 400 ms of quiet for touch; hover card 300 ms rest, 250 ms grace; click versus drag 4 px.
- **Breakpoints:** 56 rem (pinned threads use the sheet below it) and 40 rem (no hover, everything in the sheet; as the pill's).
- **Attributes:** `data-comment-thread` on index rows; `data-reply-id` stays on reply entries in cards.
- **Unchanged:** every anchor test, `comment_across_chart_leaves_chart_unhighlighted`, `comment_on_folded_code_unfolds_its_view`, the message thread, chip and pill tests, `live_changes_never_move_focus_or_route`, `page_load_p95_under_200ms`.
- **Clean room:** nothing from It's source, binary or repository.

## Interfaces per Task Group

### Group 1: Comment Threads and States

- **Consumes:** `AnswerView`, `ReplyView`, `OutItem`, `groupThreads`, `readAnchor`.
- **Produces:**
  - `web/src/answer/threads.ts`: `export function splitComments(rows: AnswerRow[]): { comments: AnswerRow[]; messages: AnswerRow[] }` (a row goes to `comments` when its answer, or its thread's first entry, is a comment).
  - `web/src/report/comments.ts`:
    ```ts
    export type CommentState =
      | { kind: 'not_delivered' }
      | { kind: 'taken' }
      | { kind: 'replied' }
      | { kind: 'set_aside'; reason?: string }
      | { kind: 'not_sent'; code: string; clientId: string }
    export interface CommentEntry {
      kind: 'comment' | 'reply' | 'reply_back'
      id: string
      text: string
      madeMs: number
      /** Absent on agent replies. */
      state?: CommentState
    }
    export interface CommentThread {
      /** The stored comment's id, or `out:<client id>` while it is only in the outbox. */
      id: string
      clientId: string
      version: number
      anchor: Anchor
      entries: CommentEntry[]
      state: CommentState
      awaiting: boolean
      hasReply: boolean
    }
    /** Every comment on the page, stored or in the outbox, with its entries, state and whether it awaits the agent. */
    export function commentThreads(answers: AnswerView[], replies: ReplyView[], outbox: OutItem[]): CommentThread[]
    /** Index order (D8): `located` maps a thread id to its start offset on the version shown. */
    export function indexOrder(threads: CommentThread[], shown: number, located: ReadonlyMap<string, number>): CommentThread[]
    export function stateWord(state: CommentState): string
    ```

### Group 2: Comment Layer, Highlights and Markers

- **Consumes:** `CommentThread`, `locate`, `unfoldTouched`, `realMove`.
- **Produces:**
  - `web/src/report/anchor.ts`: `textNodes` exported; nothing else changes.
  - `web/src/report/layer.ts`:
    ```ts
    export interface Box { left: number; top: number; width: number; height: number }
    export interface Lines {
      boxes: Box[]
      /** The last box's end; undefined when it is clipped away or there are no boxes. */
      end?: { x: number; y: number; height: number }
    }
    export type Scrollers = Map<Element, Element | null>
    /** Per text node `textNodes` yields, the node's part of the range (a StaticRange made live first), zero-width rects dropped, merged per line, relative to `origin`, each clipped to the node's nearest scrolling ancestor inside `root` (D17). `nodes` is `textNodes(root)` and `scrollers` a scroller cache; a caller measuring many comments reads both once and passes them to every call. Only the nodes from the range's start (found by binary search) to its end are measured or have their ancestors' styles read. */
    export function lineBoxes(root: ShadowRoot, range: AbstractRange, origin: DOMRect, nodes?: readonly Text[], scrollers?: Scrollers): Lines
    /** Merges rects on one line (vertical overlap over half the smaller height) into one box. */
    export function mergeLines(rects: readonly Box[]): Box[]
    export function clipBox(box: Box, to: Box): Box | undefined
    /** Every range under the point, in the order given (document order), with `slop` px (default 2). */
    export function hitTest(x: number, y: number, ranges: readonly { id: string; boxes: readonly Box[] }[], slop?: number): string[]
    /** Marker places, set side by side when within 12 px (D7); none past `maxX`, turning left at it (group 2 review). */
    export function spreadMarkers(ends: readonly { id: string; x: number; y: number }[], width: number, maxX?: number): Map<string, { x: number; y: number }>
    ```
  - `web/src/report/ReportBody.vue`: emits `charted` after `drawCharts` redraws from a state patch.
  - `web/src/report/CommentLayer.vue`: props `{ root: ShadowRoot | undefined; host: HTMLElement | undefined; painted: readonly { thread: CommentThread; range: Range }[]; hovered: readonly string[]; pinned?: string; unseen: ReadonlySet<string> }` (`hovered` is every thread under the pointer, D18); emits `focusMarker(id)`, `blurMarker(id)`, `pin(id)`; draws rings and markers, kept whole inside the layer; `defineExpose({ place, hitAt })`, where `hitAt(clientX, clientY): string[]` hit-tests the line boxes last placed against the host's current box, measuring nothing.
  - `ReportView.vue`: `paint()` builds `painted` from `commentThreads` (stored and pending, D23), sets `ao-comment` and `ao-comment-pinned`, then `unfoldTouched`; tracks `hovered` from `hitTest` (D18) and `pinned`.
  - `report.css`: `::highlight(ao-comment-pinned)` and its chart and `[data-ao-ui]` rules.
  - `web/src/icons/map.ts`: `comment`, `comment-idle`, `awaiting-reply`.

### Group 3: Comment Control and Compose Box

- **Consumes:** `anchorOf`, `quoteFits`, `messageKey`, `send`, `lineBoxes`.
- **Produces:**
  - `web/src/report/finish.ts`: `export function selectionFinisher(doc: Document, onFinish: () => void, options?: { quietMs?: number; coarse?: () => boolean }): () => void` (calls `onFinish` on a mouse or pen `pointerup`, on `keyup` while no pointer is down, and, when the last pointer was touch or none was seen and `coarse()` holds, once `selectionchange` has been quiet for `quietMs`, default 400; returns a remover).
  - `web/src/report/CommentStatus.vue`: the polite status of D29; `defineExpose({ say(text: string): void })`.
  - `web/src/report/CommentControl.vue`: props `{ at: { x: number; y: number; height: number }; tooLong: boolean; narrow: boolean }`; emits `comment`; a `role="group"` named "Comment on the selection".
  - `web/src/report/CommentBox.vue`: props `{ quote: string; label: string; verb: string; at?: { x: number; y: number }; sheet: boolean }`; emits `send(text)`, `cancel`; holds the textarea, counter, hint, Cancel and Send; reused by the card's reply box (`label: 'Reply'`).
  - `ReportView.vue`: the bar and form removed (`.comment-outbox` stays until group 5); `draft: { anchor, version, at }` drives `CommentBox`; the document Escape listener of D28.

### Group 4: Thread Card

- **Consumes:** `CommentThread`, `CommentBox`, `Markdown`, `stateWord`.
- **Produces:**
  - `web/src/report/ThreadCard.vue`: props `{ threads: CommentThread[]; pinned: boolean; anchorBoxes: readonly Box[]; dockTo?: HTMLElement; column: DOMRect; sheet: boolean }` (several threads only as a hover preview over overlapping highlights; `role="dialog"` only when pinned); emits `pin(id: string, reply: boolean)` (`reply` when Reply was pressed in a preview), `close()`, `reply(text: string)`, `dismiss(clientId: string)` (a refused reply-back, D9), `enter()`, `leave()`; `defineExpose({ openReply(): void; closeReply(): boolean; focus(): void; hasFocus(): boolean })`; agent replies carry `data-reply-id`. A card above its highlight is held by its bottom edge, so a reply grows it upward.
  - `web/src/report/CommentLayer.vue`: gains props `previewing?: readonly string[]`, `previewCard?: string` and `pinnedCard?: string` (the cards' element ids, for `aria-describedby` and `aria-controls`); `pin` becomes `pin(id: string, keyboard: boolean)`, keyboard when Enter or Space was pressed on the marker (or the click's `detail` is 0).
  - `web/src/answer/MessageBox.vue`: its outbox list leaves out messages whose `data.thread` names a comment (D21).
  - `ReportView.vue`: hover timing (300/250 ms), pin and close rules, `emits('seen', thread: string)` once a card has stayed open 500 ms (so a double-click's flash or a marker press's passing preview says nothing), `defineExpose({ showThread(id: string): void })`.

### Group 5: Comments Index and the Pill

- **Consumes:** `splitComments`, `commentThreads`, `indexOrder`, `waitingThreads`.
- **Produces:**
  - `web/src/answer/replyNotes.ts`: `export function sightOf(reply: string, threadOf: (reply: string) => string | undefined, replyRows: ReadonlyMap<string, boolean>, threadRows: ReadonlyMap<string, boolean>, open: ReadonlySet<string>): boolean | undefined` (D22).
  - `web/src/answer/CommentIndex.vue`: props `{ threads: CommentThread[]; shown: number; located: ReadonlyMap<string, number>; unseen: ReadonlySet<string> }`; emits `show(id, row: HTMLElement)`, `dismiss(clientId)`; rows carry `id=threadDomId(id)`, `tabindex="-1"` and `data-comment-thread`.
  - `AnswerList.vue`: draws `CommentIndex` above the message rows, with the two headings.
  - `PageView.vue`: the observer watches `[data-comment-thread]` into `threadInView`; `settle` uses `sightOf`, in `onSight` and once more after each `readReplies`, and `onSight`'s mark-seen loop uses `sightOf` too (D22); `seen` from `ReportView` calls `markSeen`; Show for a comment thread calls `showThread`; passes `unseen` down.
  - `ReportView.vue`: `.comment-outbox` removed.

### Group 6: Narrow Windows and Accessibility

- **Consumes:** everything above.
- **Produces:** `web/src/report/CommentSheet.vue` (props `{ label: string }`, a slot, emits `close`); `ReportView` puts pinned threads in the sheet below 56 rem and everything below 40 rem (`matchMedia('(width < 56rem)')`, `matchMedia('(width < 40rem)')`).

## Review Focus

- **Agent text into the DOM (groups 2 to 5):** quotes, comment text and replies only ever become text nodes or go through `Markdown.ts`; marker names and `title`s are attribute values set through Vue, never HTML.
- **The report untouched (group 2):** nothing appended to the shadow root; `anchor.ts` unchanged but for exporting `textNodes`; a mutation observer test proves it.
- **Nothing moves on its own (groups 2 to 5):** no `scrollIntoView`, `focus()` or `showPopover()` outside a handler of the person's own input; live reads only re-render text inside open surfaces.
- **The pill (group 5):** the message-thread tests pass unchanged; a comment thread's sight uses its index row's recorded sighting or an open card, never a hidden element; a reply to an already-observed row settles without waiting for an observer report (D22).
- **Measuring (group 2):** rings never cover a chart host, a code view's parts or text scrolled out of a code view; `lineBoxes` accepts a `StaticRange`.
- **Selection (group 3):** nothing shows while a pointer is down; `pointerdown` on the control doesn't clear the selection; Escape and outside clicks close the control without sending.
- **Accessibility (groups 2 to 6):** markers are real buttons with names, `aria-expanded` and `aria-controls`; a hover card is no dialog, pinned cards and the sheet are labelled non-modal dialogs; focus moves only on the person's Enter, Show or Reply; Escape closes one surface per press and returns focus (D28); the polite status (D29); axe in both modes.
- **Performance:** `pointermove` work is one rect test per comment per frame, against the boxes last placed, with no measuring; placing runs once per frame, walks the report's text nodes once, and measures each comment's own nodes only; `page_load_p95_under_200ms` unchanged.

## Assumptions

- The owner's browser is Chromium-family, as the e2e suite is (`playwright.config.ts`: Chromium only); `getComposedRanges`, the Highlight API, `popover` and `text-decoration` in `::highlight()` work there.
- Reports hold tens of comments, not thousands, so a rect test per comment per frame is cheap.
- 40 rem is 640 px at the default root size, the pill's breakpoint; 56 rem is 896 px.
- Every page view scrolls the document, not an inner box, so page coordinates hold for top-layer popovers (D19).
- An owner who wants lasting unseen state would say so; per tab matches the pill.

## Risks / Trade-offs

- [Markers overlap the next character's top] → They are raised like footnote marks, end above the line's middle, and take no pointer while they draw nothing (branch review); `markers_follow_the_text_on_resize` checks their place and `selection_from_just_after_a_highlight_finishes` that a press there selects; a later change could reserve space if the owner finds it busy.
- [Layer drift when layout changes from a source we don't hear] → Placing listens to resize, fills, recolours, folds, Split, inner scrolls and fonts; anything missed is corrected on the next pointer move over the report, which re-reads rects.
- [A pinned card can cover report text to its left] → It docks at the column's right edge and never covers its own highlight; it closes with one press; owner picked this in mock-up 5.
- [Without caret browsing, the keyboard can't start a comment] → The owner's pick (D16); reading works everywhere, and the finer path is carried to `add-comments-everywhere`.
- [Unseen state is per tab] → Recorded (D22); the index's Replied state is always there.
- [Tests that drive the old bar and form break] → Each is listed in its group and rewritten, not deleted.
- [Hover cards open while reading] → A 300 ms rest that needs a real move, and none while a selection is being made (pointer down).
- [Touch is tested by emulation only] → Playwright can't make a touch selection: the e2e tests start from a touch tap, then grow the selection by script (`setBaseAndExtent`), which fires the same `selectionchange` events a handle drag does; `finish.test.ts` covers `pointercancel` and the quiet timer with fake timers. The owner's hands-on check runs on a Mac, so a real phone is not checked; a timing that feels wrong there is a one-constant change.
- [Top-layer cards can cover the pill or toasts] → Accepted (D19): they are the person's own surfaces and close with one press.

## Migration Plan

- No data, schema or API change: comments made before show in the index and behind their highlights at once.
- Going back a release is clean: an older build shows the same comments in the old list.
- After merge, with the owner's yes: install the release and run the hands-on check (`tasks.md`, Workflow Follow-Up).

## Ordering and Overlap

Checked 12/17/2026: `origin/main` is `1df155b`; this branch, `feat/add-line-comments`, was cut there. No other change is in `openspec/changes/`. Task 0.1 lists `git branch -r` and open PRs and records any that touch `web/src/report/`, `web/src/answer/`, `PageView.vue`, `DESIGN.md` or `docs/guide.md`. No migration, so the schema-number hazard doesn't apply. `add-comments-everywhere` starts only after this change merges.

Task 0.1, 12/17/2026: fetched; `origin/main` is still `1df155b`, so nothing was merged and the branch head is `d52234b`. `git branch -r` lists only `origin/main`, and `gh pr list` shows no open pull request, so no other branch touches `web/src/report/`, `web/src/answer/`, `web/src/views/PageView.vue`, `DESIGN.md` or `docs/guide.md`. `openspec validate add-comment-popover --strict` passes.

Group 4 deviations, 12/17/2026, as built in `bd5787f` and after its review:
1. **Double-click.** The first click of a double-click arrives as an ordinary single click with a collapsed selection, so D5's rule alone pins on it. It pins; the second press (`pointerdown` with `detail` 2, or failing that its click) puts the pin back, so the card shows briefly (D5).
2. **Reply in a hover card** pins the thread and opens the reply box in the pinned card (D21).
3. **Dismiss in the card.** A refused reply-back shows "Not Sent (code)" with Dismiss in its card, as D9's table says; the message box no longer lists it, so nothing else could clear it.
4. **Interfaces.** `ThreadCard` emits `pin(id, reply)` and `dismiss(clientId)` and exposes `openReply`, `closeReply`, `focus` and `hasFocus`; `CommentLayer` gains the cards' ids and a keyboard flag on `pin`; `seen` waits 500 ms; the message box filter (Interfaces, Group 4).

Group 4, 12/17/2026: the two checks that a comment's reply and a card's stored reply-back are not in Answers and Messages (`reply_on_report_comment_shows_under_it`, `reply_from_the_thread_card_reaches_the_agent`) moved from task 4.1 to 5.1. They can only pass once 5.2 splits comment threads out of Answers and Messages, and that split needs D22's `sightOf`, or a comment reply would have no row for the pill to sight (`comment_highlights_show_their_states` would fail). Group 4 checks the card and `.message-outbox` only.

Group 5 deviations, 12/17/2026, as built:
1. **How the index gets its threads.** The Interfaces didn't say. `ReportView` emits `comments(shown: CommentsShown)` (`{ threads, located, open }`, typed in `comments.ts`) whenever any of them changes; `PageView` keeps it, passes `threads` and `located` to `AnswerList` (new props `comments`, `located`, `unseen`; new emits `show(id, row)` and `dismiss(clientId)`), and reads `open` for `sightOf`. `ReportView` already holds the pending copies (D23) and the painted ranges, so the index lists exactly what is painted and pending.
2. **`located`** maps each painted thread to its place in the report (0, 1, …), not its start offset: `indexOrder` only compares the numbers, and the painted list is already in document order.
3. **`sightOf` order.** An open card counts as in view before the index row's sighting, so a reply landing in a pinned card whose index row is out of view raises no pill (the spec's "or"; D22's sentence read as a fallback, and was reworded in group 6).
4. **The pill's Show on a comment thread** marks the thread seen without `takeNotes`' focus rule, since focus goes into the pinned card; through `takeNotes` the index row would have taken focus from the card a tick later.
5. **Show with no highlight** brings the index row into view first when it isn't fully in view (the pill's Show), then pins the card beside it.
6. **Index Show is named** "Show: " and the quote, as a message thread's Reply is ("Reply: " and the quote); the visible word is Show.
7. **Tests outside 5.1's list.** `comment_highlights_show_their_states` checked `.comment-outbox` while a stored comment waited to be read back; it now checks the index row still says Not Delivered. `comment_on_selected_report_text` finds its comment in the index, which says "On version 1" where the old row said "on version 1".
8. **"Open the thread's card before".** A card open when its reply lands counts as seen, so `show_pins_the_comment_thread_at_its_highlight` pins another thread's card (its reply row a copy inside the card) before the reply and Show; `comment_reply_out_of_view_raises_the_pill` has its second reply land in a pinned, scrolled-away card, which would raise the pill if the card's row were watched.

Group 6 deviations, 12/17/2026, as built:
1. **The sheet is the dialog.** A thread in the bottom sheet is the same `ThreadCard`, drawn in the sheet's flow without its role, name or Close Thread button: the sheet is the labelled dialog ("Thread: " and the quote, or "Comment on the Report" for the compose box), holds "Close", and takes the pinned card's id, so the marker's `aria-controls` names it.
2. **Focus is moved by the view, not the sheet.** `CommentSheet` exposes `hasFocus()` beside the Interfaces' `label`, slot and `close`. Pinning under 56 rem always moves focus into the sheet's card (6.2), a click or tap included; closing returns it to the marker as D5 says, and the compose box's Close works as Cancel (D3). Crossing 56 or 40 rem (a resize or a zoom) remounts the box and the pinned card in their new surface, so their text lives in the view (`draft.text` through `v-model` on `CommentBox`, the pinned thread's reply through `v-model:reply` on `ThreadCard`), and `onWidth` notes what had focus (the compose box or the reply box with its caret, the card or its Reply, or anything else) and gives it back to the same control in the new surface once both have mounted, so a moved box never keeps focus that was elsewhere (group 6 review; `comment_surfaces_keep_text_and_focus_across_widths`).
3. **Show under 56 rem** centres the highlight in the top 30% of the window rather than its middle, which the sheet (up to 70% of the height) could cover.
4. **No hover card under 40 rem** means none from a marker's focus either; Enter on the marker still pins into the sheet.
5. **No scrim.** Mock-up 11 shades the page behind the sheet; the sheet is non-modal (D29), so the page above it stays unshaded and usable.
6. **Comment under 40 rem** closes a thread pinned in the sheet: the compose box takes the sheet's place.
7. **Carried items.** `CommentsShown` gains `ready` (the report has been drawn), passed through `AnswerList` to `CommentIndex`, which says "Text not found" only once it is true (group 5 review). A marker's name ends in ", new reply" while its thread has a reply you haven't seen (group 2 review, D29); three e2e checks of a replied marker's name now expect it. `comment_reply_out_of_view_raises_the_pill` records every `IntersectionObserver` target and fails if a reply row inside a thread card is watched (group 5 review).
8. **The sheet keeps the page clear** (group 6 review, D19): it publishes its height as `--ao-sheet-inset` on the root element, so the pill and the toasts rise above it, and the page's foot and scroll padding keep that room (`sheet_keeps_the_pill_toasts_and_focus_clear`). `RUNTIME_PROPERTIES` in `tokens.test.ts` exempts that property from the token checks, since only the sheet sets it.
9. **Tests that passed before the work.** `touch_selection_finishes_when_quiet` and `narrow_selection_leaves_the_system_menu_alone` passed on `72ebac0`: group 3 built the quiet finish, the `(pointer: coarse)` wiring and the below-the-line control. They pin that behaviour; every other new test failed first.

Branch review deviations, 12/17/2026, as fixed after the T2 review:
1. **A refused reply-back leaves its comment painted.** A thread's state follows its newest entry (D6), so painting and the index's note test the comment entry's own state, not the thread's; a refused card reply no longer takes its comment's highlight, underline, marker and place in the index away (`refused_card_reply_can_be_dismissed`).
2. **Comment on a newer selection** keeps the draft's text, and a card's half-written reply is kept per thread (D3; `comment_on_a_newer_selection_keeps_the_draft_text`, `pinned_reply_survives_clicks_on_its_highlight`).
3. **Tab order.** The Comment control and the in-place compose box come right after the report in the DOM, before the comment layer, so the first Tab from a selection reaches Comment ahead of the markers (WCAG 2.4.3; `keyboard_comment_reaches_comment_past_markers`). D15's markers now come after the report, the control and the box.
4. **Markers and the pointer** (D7). An idle marker that isn't lit takes no pointer, so a press on the next character's top selects text; markers are raised 8 px rather than 6, so a 16 px marker ends above the middle of an 18 px line box and a shown marker doesn't take that press either (`selection_from_just_after_a_highlight_finishes`). The layer keeps a 4 px `overflow-clip-margin`, so a focused marker at its edge shows its whole ring.
5. **Keyboard finish** (D2). A `keyup` with Shift held is a step of a Shift and arrow selection; the selection finishes once Shift goes up, so "Comment available" is said once (`keyboard_selection_finishes_once_shift_is_released`).
6. **Focus on mount.** `CommentBox` takes an `autofocus` prop: the compose box takes focus as it opens only when Comment opened it, and a card's reply box only when Reply did, so a box moved across 40 rem, or a kept reply shown again, leaves focus where it was (`onWidth`'s `refocus` gives it back where it had it).
7. **Under 40 rem a tap leaves the compose box** in the sheet: `pinThread` returns at once while the box holds the sheet, rather than closing an empty draft first, so a tap never discards what is being written (`narrow_tap_leaves_the_compose_box_in_the_sheet`).
8. **Index rows.** An unseen reply is said in words (", new reply", visually hidden), and Dismiss is named "Dismiss: " and the quote. `PageView`'s observer stops watching rows that have left the page, such as a comment's row keyed by its outbox id once it is stored (`index_rows_gone_from_the_page_are_not_watched`).
9. **Interfaces.** `anchor.ts` gains `walk(root)` and an optional walk for `locate` (and nodes for `rangeOf`), so `paint` walks the report's text once for every comment, as `lineBoxes` measures; their results are unchanged (`locate_reads_a_walk_taken_once`).
10. **Fixed waits.** The remaining `waitForTimeout` calls in `comments.spec.ts` check that a timer-driven thing does not happen (a card, a POST, a pill) or space presses in time; none has an event to wait for instead, so they stay.
11. **Confirmation pass.** A marker lit by hover stays lit while the pointer is on it: the report host's `pointerleave` onto a hovered thread's marker keeps the hover, and the marker's own `pointerleave` clears it unless the pointer goes back onto the report, so the icon stays and the click pins (`lit_marker_takes_a_click`). Pinning another thread closes an empty reply box, as closing the card does (`empty_reply_box_closes_when_another_thread_is_pinned`). Markers stay clamped at the layer's top edge, where clamping higher would clip a focused marker's ring; the spec's "no marker covers the middle of the next character" excepts that edge.

Task 7.2, 12/17/2026: fetched; `origin/main` is still `1df155b`, an ancestor of `HEAD`, so nothing was merged. No open pull requests.

## Resolved at Plan Approval (12/17/2026)

The owner answered both open questions on approving the plan.

1. **Keyboard path to a new comment (D16): (c), against planning's recommendation of (a).** Caret browsing only in this change; a finer path comes in `add-comments-everywhere`, built on its item anchors. The section buttons were removed from the design, specs and tasks.
2. **Reply before the agent replies, and Show on every index row (D21, D25): (a), as recommended.** Reply shows once the agent has replied; `add-comments-everywhere` relaxes the service rule. Show on every index row.

Both carried parts are listed under Decisions Carried to add-comments-everywhere.

## Baseline

Task 0.2, 12/17/2026, on `d52234b` (`origin/main` `1df155b` plus the plan commits), every Acceptance command passed, so nothing is pre-existing:

| Command | Result |
|---|---|
| `cargo fmt --check` | Clean |
| `cargo clippy --all-targets -- -D warnings` | Clean |
| `cargo test --workspace` | 871 passed, 3 ignored, 0 failed |
| `pnpm --dir web typecheck` | Clean |
| `pnpm --dir web test` | 58 files, 375 passed |
| `pnpm --dir web build`, then `cargo build` | Built |
| `pnpm --dir web e2e` | 261 passed |
| `pnpm --dir web design:lint` | 0 errors, 16 warnings, 1 info |
| `sh scripts/docs/check-links.sh` | No broken link |
| `openspec validate add-comment-popover --strict` | Valid |

Task 7.1, 12/17/2026, on `33e73ec`, every Acceptance command passed:

| Command | Result |
|---|---|
| `cargo fmt --check` | Clean |
| `cargo clippy --all-targets -- -D warnings` | Clean |
| `cargo test --workspace` | 871 passed, 3 ignored, 0 failed |
| `pnpm --dir web typecheck` | Clean |
| `pnpm --dir web test` | 408 passed |
| `pnpm --dir web build`, then `cargo build` | Built |
| `pnpm --dir web e2e` | 317 passed |
| `pnpm --dir web design:lint` | 0 errors, 16 warnings |
| `sh scripts/docs/check-links.sh` | No broken link |
| `openspec validate add-comment-popover --strict` | Valid |

## Hands-On Check

Passed on 12/18/2026, on release `0.1.0-pre.935` (PR 15, merge commit `abb4d03`), installed with `agent-office update` at the owner's yes. Checked in the in-app browser on a test report that was deleted afterwards, at 1,400 px and 375 px, in dark and light mode.

- **Compose and send.** A finished drag showed the Comment control just after the selection's end. Comment opened the compose box in place with the quote; Enter sent it. The highlight, a clock marker and a Not Delivered row in the Comments index appeared at once, and the comment reached the agent's session.
- **Agent reply.** After `agent-office reply`, the index row said Replied. The row was in view, so the reply counted as seen: no dot, no reply pill, and the marker went idle.
- **Threads.** Hovering the highlight showed the thread card with the comment, the agent's reply and Reply; a click pinned it, docked at the column's right edge. At 375 px the pinned thread became the bottom sheet, and Escape closed it.
- **Branch review fixes.** A drag starting on the character right after a highlight selected text and showed the control. With a half-typed comment open, pressing Comment on a newer selection kept the typed text under the new quote.
- **Light and dark.** Both drew the highlight, cards, compose box and index as designed.
- **Not changed, as accepted:** the bottom sheet does not dim the page behind it (deviation recorded under group 6).
- **Found, outside this change:** at 375 px the top bar's nav is 478 px wide, so the layout viewport widens and every page column ends about 100 px short of the screen's edge. Separately, the page title also breaks mid-word, from the header row itself. It predates this change (`web/src/App.vue` was not touched) and is planned as `fix-narrow-nav`.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| — | — | Plan review not yet run: the first draft was written without subagents, by request. | — |
| 1 (12/17/2026) | Fresh plan reviewer, round 1 | 5 material, 12 minor | (1) D22 and task 5.2: comment replies settle at arrival against the index row's recorded sighting; new unit test. (2) D17 and `lineBoxes`: per text node, chart and `[data-ao-ui]` skipped, zero-width rects dropped, `StaticRange` made live; unit tests over a chart, a code view and an empty tail. (3) D17: boxes clipped to a sideways-scrolling code view, end-clipped markers hidden, layer `overflow: clip`; `markers_clip_to_a_scrolled_code_view`. (4) MODIFIED Boxes Span the Column, Answer Status on the Page, Unsent Submissions Are Retried, Thread Controls Are Accessible, What Clears the Pill. (5) D21 and D25 made Open Question 2; D16 made Open Question 1. Minors: single-click pin (D5); overlapping threads and side-by-side markers (D7, D18); focus to the index row when the quote goes (D5); D28 Escape order and the click-pin test's focus; D29 screen readers; touch quiet finish (D2) and how it's tested; 56 rem sheet for pinned threads (D15); top layer and containing block (D19) with `comment_popovers_scroll_with_the_page`; underline offset dropped (D7, D20); outbox kept until group 5, failed items unpainted (D8, D23); D26 doc additions; `charted` re-place (D17). |
| 2 (12/17/2026) | Fresh plan reviewer, round 2 | 2 material, 3 minor | (1) Pinned Thread Card and Comments on Older Versions dock only at 56 rem and wider, else the sheet (D25); Closing a Pinned Card defers to D28's Escape order. (2) D22: `onSight`'s mark-seen loop uses `sightOf`, so an index row coming into view clears its reply; `comment_reply_out_of_view_raises_the_pill` scrolls the row in. Minors: D28 skips `defaultPrevented` events and focus in another dialog or popover, with `escape_leaves_other_dialogs_alone`; the chart redraw folded into `markers_follow_the_text_on_resize`; "Comment sent" covers card replies in both D29 and the spec. |
| 3 (12/17/2026) | Fresh plan reviewer, round 3 | 0 material, 1 minor | Group 5 interfaces name the mark-seen loop's use of `sightOf`. Reviewer closed with "No further material findings". |
| 3 (12/17/2026) | Owner at plan approval | 1 change (keyboard path) | Open Question 1 answered (c), not the recommended (a): D16 rewritten as caret browsing only, the section buttons removed (D15, D17, Global Constraints, Interfaces, Review Focus, Risks; spec requirement `Comment on a Section From the Keyboard` and `keyboard_comment_on_a_section_heading` dropped; group 6 tests, code and docs), the keyboard requirement now says a comment starts from a selection made with caret browsing, and the finer path is carried. Open Question 2 answered (a), as planned; the relaxed reply-back rule is carried. Both questions moved to Resolved at Plan Approval. |
| Group 3 review (12/17/2026) | Implementation reviewer | Items carried to group 4 | Card reply-backs were listed twice (card and `.message-outbox`): the message box leaves out messages naming a comment's thread (task 4.2, checked in `reply_from_the_thread_card_reaches_the_agent`). Unsent entries have `madeMs` of `Infinity`: the card shows their state, never a time (`ThreadCard.test.ts` `pending_entries_show_their_state_not_a_time`, task 4.1). The unseen reply in a marker's name stays with group 6. |
| Group 1 review (12/17/2026) | Implementation reviewer | Fixed in group 1 | Two pending reply-backs keep their outbox order, a refusal without a code reads as `error`, and the index sort drops its NaN guard (`b7b8c4b`). |
| Group 2 review (12/17/2026) | Implementation reviewer | Fixed in group 2, one item carried | Hover hit-tests the line boxes last placed instead of measuring each frame; placing walks the text once and `lineBoxes` measures only a comment's own nodes; markers are kept inside the clipping layer (`markers_stay_inside_the_layer`), and spread markers apart at its edge; a refused comment's sent copy leaves at once; late fonts re-place (`f6ece19`, `e5723f5`). A marker's name gaining "new reply" was carried to group 6. |
| Group 4 review (12/17/2026) | Implementation reviewer | 1 material, 7 minor | Material: a hover card above its highlight grew down over it when a reply landed; it is now held by its bottom edge (`hover_card_above_its_highlight_grows_upward`). Minor: Escape in a hover card returns focus to its marker (`escape_in_a_hover_card_returns_to_its_marker`); `escape_closes_one_surface_at_a_time` covers the hover card and the compose box ahead of the reply box; `hover_card_pin_and_reply_pin_the_thread` and `refused_card_reply_can_be_dismissed`; these deviations recorded under Ordering and Overlap and in D5, D21 and Interfaces; duplicate `[data-reply-id]` rows handed to tasks 5.1 and 5.2; `seen` waits 500 ms; a pointer press clears the hover rest. From the reviewer's notes: a double-click's second press takes the pin back, and a marker hears Enter and Space itself, so a screen reader's click (`detail` 1) still moves focus into the card. |
| Group 5 review (12/17/2026) | Implementation reviewer | Carried to group 6 | The index says "Text not found" only once the report is drawn (`ready`; `index_says_text_not_found_only_once_the_report_is_drawn`), and `comment_reply_out_of_view_raises_the_pill` fails if a reply row inside a thread card is watched (Group 6 deviations, item 7). |
| Group 6 review (12/17/2026) | Implementation reviewer | Fixed in group 6 | Crossing 56 or 40 rem keeps the compose box's and the card's reply text, caret and focus (`comment_surfaces_keep_text_and_focus_across_widths`); the sheet publishes `--ao-sheet-inset` so the pill, toasts and focused controls stay clear of it (`sheet_keeps_the_pill_toasts_and_focus_clear`) (`33e73ec`; Group 6 deviations, items 2 and 8). |
| Branch review (12/17/2026) | Tier T2, 4 reviewers | 4 material (refused reply-back unpaints; newer Comment drops draft; Tab order; idle markers eat pointer), 12 minor | Each fixed test first; see Branch review deviations. Minors: Shift finish, kept replies through clicks, the tap under a compose box, index row words and Dismiss names, the layer's clip margin, focus on mount, unwatched gone rows, one text walk per paint, spec text, the Escape guard test, this record. Fixed waits kept (deviations, item 10). |
| Confirmation pass (12/17/2026) | Branch review verifier | 1 material (a hover-lit marker went unlit and unclickable as the pointer reached it), 2 minor (an empty reply box came back after switching pins; the top clamp can cover the first line's middle) | Hover kept while the pointer is on a marker (`lit_marker_takes_a_click`); empty reply dropped on a pin switch (`empty_reply_box_closes_when_another_thread_is_pinned`); spec sentence narrowed to except the layer's top edge (deviations, item 11). |
| Second confirmation pass (12/17/2026) | Branch review verifier | 0 material, 1 minor (leaving the report onto another thread's marker kept the first highlight lit) | The hover holds only for a hovered thread's marker. No further material findings. |
