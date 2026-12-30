## Context

An open thread card and the compose box are popovers in the top layer, placed in page coordinates (`add-comment-popover` D19), so they scroll with the page. They were placed on opening and on a window resize, and `add-comment-popover` D21 kept everything the agent does from placing them again, so that nothing moves under the person. But a new version can make the page above them shorter or longer. Then all of the page moves and they alone don't.

Reproduced on the merged code of 0.3.0, in a 1,400 by 1,000 px window with a thread open at 852 to 999 px: after a version that shortened the drafts above, it was at 1,163 to 1,362 px, below the window, whether or not its words were still there. With longer drafts above, it was above the window. The compose box went the same way. In WebKit the card stayed in the window, but only because it held the page open at its old length, with its draft scrolled out of sight.

The markers don't have the fault, because they are measured again on every change.

## Goals and Non-Goals

**Goal:** an open thread or compose box stays beside what it is on, and in the window if it was in it.

**Not in this change:** dragging a card (on the roadmap), and moving a card back to its words when they have gone and come back.

## Decisions

- **D1: it moves as far as what it is on moves.** The closest thing drawn both before and after counts: its words, else its item, else the index row it is docked to, else the article or report. If that hasn't moved, neither does the card, so a new version that only changes words elsewhere still moves nothing. Passed over: placing it afresh, as a resize does, which would make a card jump to its item's marker when its words go though nothing on the page moved; and holding it still in the window, which would leave it beside text it has nothing to do with.
- **D2: what you could see stays in the window.** A card that was in the window and is now somewhere else in it is fitted as a sent thread is (`rewriting-state-and-sent-threads` D6), against the edge it would have passed, without covering its words. It costs a card that isn't level with its words after a large change, which beats one you can't see. A card you had scrolled away from moves with its words and isn't brought back.
- **D3: the scroll before the change is remembered, and the browser's own scrolling isn't taken for yours.** A page that gets too short is scrolled back by the browser at once, and Chromium's scroll anchoring can move it again a frame later. So the card is carried from where it stood before the change, at once and in the next two frames. An open card or box also counts towards the page's height, so where it stood it holds the page open past its new end, and each time it moves the page shrinks by about a window more. So it goes on being carried while the page is still being cut to its end, for 60 frames at most. 150 paragraphs cut to 2, in each of the two drafts above, took 12 frames in WebKit and 7 in Chromium. A fixed number of frames would leave a long enough page scrolled into blank space. Where nothing it is on has moved and the page wasn't cut short, any scroll is yours and nothing is done.
- **D4: the same for the compose box, the hover card and the Comment control.** All four hang in page coordinates. The compose box follows D1 and D2. The hover card and the control are measured again, as on a resize, and only if their text has moved by a pixel or more, so late colouring doesn't nudge them.
- **D5: any change in the article's size counts,** not only a new version: a picture that loads, a fold you open, a line of live status.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Branch, 12/30/2026 | Independent subagent | A thread docked by widening the window in one step wasn't carried; a page cut far shorter was left scrolled past its end, and the compose box was carried once rather than three times | What the card and box are on is noted again when either width is crossed, and only on a real change; they are carried until the page is no longer being cut (D3); a test for each. Also a test and a line of the spec for the hover card and the Comment control (D4), and a comment that had gone wrong |
| Confirmation, 12/30/2026 | The same reviewer | None: "No further material findings" | |

## Validation

On 12/30/2026, on the reviewed code: 524 unit tests, `cargo test`, the typecheck, the design lint, the link check and `openspec validate --strict` pass. In the browser suite 586 pass and 3 fail: `find_in_page_reveals_a_folded_line`, `report_with_script_onerror_and_javascript_link_runs_nothing` and `markdown_report_renders_table_in_shadow_root`. They fail on `main` too with the older Chromium used here (1243, where the project pins 1255), and pass on Chrome 159.

## Checked in Both Engines

On 12/30/2026, in Playwright's WebKit 2248 and Chromium 1243 at 1,400 by 1,000 px: the thread and the compose box ended wholly in the window with the page at its own end after drafts of 12 and of 150 paragraphs were cut to 2, the thread was in the window after 4 grew to 40, and one scrolled away stayed away.
