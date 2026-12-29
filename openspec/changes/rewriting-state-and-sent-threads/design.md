## Context

`sendComment` in `CommentSurface.vue` hands a comment to the outbox and closes its box. The thread it makes shows only on hover or once pinned (`pinThread`): in a card docked at the column's right edge, or, under 56 rem, in the bottom sheet.

A question page's live state is `status`, `result`, `closed` and `updated` (`QuestionState` in `shapes.rs`). `waiting_sql!` in `answers.rs` decides Waiting on You, which the list, the menu bar, notifications and toasts all read. Publishing clears `status`, `result` and `closed` (`ROUND_KEYS` in `pages.rs`). The service has never refused a Submit for a page's state, only the UI.

## Decisions

D1 to D5 are the owner's, 12/28/2026. D6 onward are planning's. The owner approved the plan the same day, and picked two of them from mock-ups: the thread opens in the sheet in a narrow window (D7; passed over: closing it there, as today), and the agent rewrites without asking first (D14; passed over: asking in the thread).

- **D1 (owner): a sent comment's thread stays in view.**
- **D2 (owner): a click elsewhere closes it, as for any thread.** Passed over: holding it open until the reply. The reply pill still tells of the reply.
- **D3 (owner): a page being rewritten is greyed, with a banner over it** that gives the agent's reason. Passed over: folding the old version away.
- **D4 (owner): in the lists it is a tag, Rewriting,** among All Pages. Passed over: a section of its own.
- **D5 (owner): it stays locked until its agent acts.** Passed over: an Unlock button. The page's agent mark already says when nothing is listening; a message, a reconnect or Delete is the way out.
- **D6: the thread opens once the comment is painted, for the comment it was sent as.** It is pinned by client id, so it survives the change from sent to stored. A first comment on a page has no layer to measure yet, so the pin waits until it is drawn. Where the thread has neither highlight nor marker to hang from (a new version took its words), it opens where the box was, not at its index row, which may be off screen, and keeps that place when the window is resized. A sent thread's docked card with less than a card's greatest height (60% of the window) between its top and the window's bottom is held by its bottom edge, as the hover card is, so the reply grows it upward and stays in the window: raised to fit. If it would cover its words, it goes on the side of them with more room, no taller than that room: above, held by its bottom edge, or below, held by its top. With no words to hang from, the same goes for where the box was. One whose top would be above the window is held by its top at the window's, so it is inside at that edge too, and only words that show count as covered. A whole item's Comment icon, which has focus again after Send, counts as part of its words. Where neither side of the words has 96 px, the card stays at the window's edge and may cover them, since less would show nothing of the thread. Whether it would cover them is judged at the greatest height its reply can give it. It is fitted again when the window is resized only if it was in sight before: one scrolled away is placed as any other pinned card, at its words, or stays where it was if they are gone. Whether it was in sight is judged by the scroll at the old size, since text that wraps anew makes the browser move the scroll, before or after the page hears of the resize. Only the first click of a double-click can close a thread as a click outside, so one on Send doesn't close the thread it opened. A double-click on another highlight puts the thread that was open back exactly where it was, out of sight too. Reply scrolls the card, never the page, to its text box, since a card fitted beside its words can be low. Any other pinned card is held by its top, as today.
- **D7: focus after Send.** Docked, the thread takes no focus, so focus goes where it goes today: the item's icon, the text, or where it was. An Enter or Space still held down does nothing on an item's icon, a card's Reply or a comment's marker, so holding Enter to send doesn't open another box, and holding it on Close doesn't open the thread again. Nor does it send from a text box: only an Enter first pressed in the compose, reply or message box sends, so holding it on a button that moves focus to one, such as Dismiss, doesn't send what was half-written there. In the sheet it moves into the sheet, as pinning there always does, and closing the sheet gives it to the comment's marker. A refused comment keeps its thread open, with Not Sent and Dismiss. Dismiss takes the thread away, so focus goes to the message box, without scrolling.
- **D8: read means in sight, for every comment.** A reply in an open card counts as read only while `inSight` holds, looked at every half second. The index row in view still counts for a comment that is not an Ask. Show scrolls to the reply in its card for every comment. The `seen` event and its timer go: the half-second look does their work.
- **D9: `rewriting` is a boolean in live state,** beside `closed`, on question pages and reports, and the next version clears it. A separate state word would break every reader of `closed` for no gain. Where both are set, Closed is what shows. Checks and work pages have no rounds and refuse it.
- **D10: the service refuses an `Answer` on a page being rewritten,** with `page_rewriting`, 409, after the client-id and version checks. So a retry of a Submit already stored still gets its id, one for an older version still gets `stale_version`, and an old tab or a waiting outbox can't get past the UI. Comments and messages pass.
- **D11: the lock is not `closed`.** Closing a page throws away unsent picks and draft edits. Rewriting only disables the form, so unsent work stays stored and carries over to the next version by the existing rules, and comes back if the agent drops the rewrite. Change Answer stays in the page, marked unavailable, so it never drops focus. An open draft box stays open too, disabled, through the lock, a dropped rewrite and a new version, so nothing below it moves and no key you go on typing presses a button. What a refused Submit says stays true whether the rewrite then lands or is dropped, and goes when a new version is shown, you submit again (in any tab) or the page is closed. Lines that ask for a Submit are hidden while the page is locked. If the new version is shown before the refusal comes, the banner a stale answer gets says it instead.
- **D12: the status line moves into the banner** while the page is being rewritten, as the agent's reason, so one thing says it.
- **D13: a plain comment on a page being rewritten may start an unattended run,** where both keys allow one. The rule that it rides along exists because a Submit will come and carry it; here none can. It is also the way back for a session that closed partway. This is what "Comments That Ride Along" already says of a page that isn't waiting.
- **D14: when an agent rewrites.** The test in the skill: would a Submit on this page still be any use? If not, it replies in the thread, sets `rewriting` with a one-line reason, does the rewrite in that turn, takes what is held, and publishes the same id. If it would, nothing changes: reply, and keep the change for the next round. A Submit that asks for a redraft counts too; it has no thread, so `status` alone tells the owner. For a report the test is whether it is still worth reading once the feedback is in. A rewrite that needs an answer is published with that as its question, not held locked. An agent that drops the rewrite sets it to `null` and says why.
- **D15: a Submit taken while rewriting is not a yes.** One made just before the lock can still be on the current version. It is input to the next version: the agent carries out nothing from it, and says so in the new version's summary. The approval rules and the run's note say the same. Once it has taken a Submit on that version, before or during the rewrite, it doesn't drop the rewrite: the page would no longer be Waiting on You, and nobody would act on the Submit. A bare reconnect message is the one exception (D16).
- **D16: no page is left locked by a turn that ended.** With no Unlock button (D5), an agent that finds a page of its own still being rewritten from an earlier turn finishes the rewrite or drops it before ending the turn. In a reopened run that is part of what the comment asks, and the run's note says so too, for a conversation with an older copy of the skill. After a reconnect message alone it drops one left by an earlier turn, never the one it is in the middle of, saying in `status` that the rewrite stopped and a message will start it again: work cut off earlier is not to be resumed on another session's word. If an answer that comes with it asks for the rewrite, or is a Submit on that page, it finishes the rewrite.

## Global Constraints

- State field `rewriting`, boolean, `null` reads as absent. Error code `page_rewriting`, HTTP 409, CLI exit 3.
- Words: tag `Rewriting`; banner "The agent is rewriting this page. You can't submit this version. The new one shows here when it's ready, and you can still comment or send a message." On a report the second sentence is left out. The banner is a polite status, so a screen reader hears the lock.
- Refused Submit: "Your answer wasn't saved, because the agent was rewriting this page. Your choices are kept."
- Change Answer's reason while rewriting: "Not available while the agent rewrites this page". Submit's reason is the banner's text, which it is described by.
- The tag is outlined in `primary`, no fill. Styles use only `--ao-*` tokens.
- `PageSummary` and `PagePreview` gain `rewriting: bool`. No migration, route, event or CLI command.
- A reply is looked at every 500 ms (`LOOK_EVERY_MS`), as today.

## Interfaces

- **Group 1 produces** `sentThread`-style pinning inside `CommentSurface.vue` only; it drops the `seen` event. `sightOf` in `replyNotes.ts` keeps its arguments.
- **Group 2 produces** `rewriting` in `QuestionState`, `ReportState`, `PageSummary` and `PagePreview`, and `Error::PageRewriting`.
- **Group 3 consumes** Group 2's fields and code, as `rewriting` in `web/src/types.ts` and `questionState()`.
- **Group 4 consumes** Group 2's field name. It alone touches `runner.rs`.

## Risks / Trade-offs

- **An agent that stops partway leaves a locked page off Waiting on You.** Accepted (D5). It still counts as a quiet session's open page, so its mark shows it. A message, a comment or "reconnect my sessions" gives the agent a turn, and D16 ends the lock in it. A reconnect is the weakest of these: its fixed message doesn't mention rewriting, so it relies on the session still having the skill.
- **A Submit stored just before the lock** goes stale once the next version is out, unread if the agent forgot to take it first. The skill says to take what is held before publishing (D15).
- **An agent may rewrite too readily.** The skill's test is narrow, and the owner sees it at once.
- **Going back to an older build** with a page being rewritten: that build refuses every state patch on it, and its publish doesn't clear the field, so only the newer build or deleting the page helps. Self-update has no downgrade, and only a failed start goes back.
- **An open thread covers a little of the page** after Send, in windows too narrow to dock beside the text. D2's click closes it.
- **A field being typed in when the page locks loses its caret,** as when a page closes. What was typed is kept.

## Review Focus

Text and picks that must survive the lock; focus after Send in every width; replies that must not count as read unseen; a Submit racing the lock; and whether the skill's test keeps ordinary comments from causing a rewrite.

## Review Record

| Round | Reviewer | Material Findings | Outcome |
|---|---|---|---|
| Design | Independent read of both requests, before the choices went to the owner | Five risks: reusing `closed` would wipe unsent work; comments starting runs; replies read while out of sight; a UI-only lock; a frozen page | D11, D8, D10 and D5 take four. D13 differs on the runs, with its reason |
| Plan, 1 | Fresh reviewer over the plan and the code | Four: a scenario that D8 contradicts; a page left locked when a reopened run or a reconnect follows the older rules; a Submit taken while rewriting read as a yes; the refused Submit's message outliving the rewrite | All taken (D8's scenario, D16, D15, D11), and the eight minor ones |
| Plan, 2 | Same reviewer, confirmation | One: a sent thread fitted to the window while short, so its reply could still land below it | D6 holds it by its bottom edge, tested with a reply. The five minor ones taken |
| Plan, 3 | Same reviewer, confirmation | None: "No further material findings" | The four minor ones taken: a card between two short sides, a late refusal that said nothing, and two slips |
| Service (group 2) | Fresh reviewer | None | One minor taken: a Submit after a rewrite dropped with `false` had no test |
| Instructions (group 4) | Fresh reviewer, two passes | Three: a Submit has no thread to reply in; the rewrite test made no sense for a report; dropping a rewrite could strand a Submit | All fixed, with the minor ones; then "No further material findings" |
| Thread (group 1) | Fresh reviewer, four passes | Three: a resize after scrolling on pulled the card to the window; a reply grew it over its words; a resize that rewraps the page left it partly below the window | All fixed, each with a test that failed first, with the minor ones; then "No further material findings" |
| Locked page (group 3) | Fresh reviewer, two passes | One: the lock closed an open draft box and moved focus to its button | Fixed with a test that failed first, with the six minor ones; then "No further material findings" |

## Checks

- **In Safari's engine** (WebKit 26, a throwaway config outside the branch): 29 of the 33 new tests pass as written. The other four rest on Chromium's own ways, and pass without that part:
  - Safari doesn't hold the view still when something appears above it, so the lock's banner pushes the page down by its height, as the banner of a run already does. `page_being_rewritten_locks_and_says_why`, and the scroll that `resize_that_rewraps_the_page_keeps_a_sent_thread_in_sight` waits for.
  - A click gives a button no focus there: `rewrite_after_a_submit_holds_change_answer`, and the click on Close in `narrow_send_shows_the_thread_in_the_sheet`.
  - Comment pressed from the keyboard opens no box there. That is older than this change: `keyboard_comment_leaves_the_caret_at_the_quote_end` and its neighbours fail the same way.
- **By eye**, in light and dark at 1,920, 1,000 and 375 px, in Chromium: a sent thread with its reply is whole inside the window, clear of its option's icon and marker, and in the sheet at 375 px. A page being rewritten shows the tag, the banner with the reason and the greyed form, with no overlap or sideways scroll, and Waiting on You drops to 0. A thread that is open when the lock comes stays where it is, so the banner can push its option under it.
