## Context

`CommentSurface.vue` owns every way to start and read a comment. `CommentTools.vue` draws an item's two icons, and `CommentControl.vue` the same two at a selection's end. `ThreadCard.vue` draws a thread: a hover card, a pinned card docked at the column's right edge, or, under 56 rem, the bottom sheet's content. The card itself scrolls, its head included. Nothing hears a click outside it.

Ask came with `add-comments-everywhere` (D2, D7, D8): `ask: true` in a comment's data tells the agent to answer and change nothing, may start an unattended run while the page waits, and drives the waiting pill.

## Decisions

D1 to D3 are the owner's, 12/28/2026. D4 onward are planning's.

- **D1 (owner): one Comment button, and the agent reads what you mean.** Amends `add-comments-everywhere` D2, D3, D7 and D8. A question gets an answer in its thread and changes nothing; feedback is acted on, with a reply saying what was done. If it could be either, the agent answers and asks before changing anything. Accepted with it: no waiting pill for a new comment, a question on a page still Waiting on You rides along with the Submit, and "change nothing" rests on the agent's judgement. Passed over: tracking every comment like an Ask, and an "answer only" tick box.
- **D2 (owner): threads are Wide.** 44 rem from a 90 rem (1,440 px) window, 52 rem from 120 rem (1,920 px): the two steps the page column widens at. Passed over: 36 and 40 rem.
- **D3 (owner): a thread's close button stays in view, and a click outside closes the thread.** Dragging a thread was asked about and deferred to its own roadmap item.
- **D4: only the browser stops offering Ask.** Asks already made keep their tag, their pill, their place in unattended reopen and what the agent is told. The service still takes `ask`, so a tab or outbox from before the update loses nothing. Taking out what is then unused (the pill's Ask forms, the flag, the run rule) is its own roadmap item: it reaches into the page view's focus rules, the store and the runner, and nothing the owner asked for needs it.
- **D5: the whole top line is sticky, in the card and in the sheet,** on `surface`, over the thread that scrolls under it. In a hover card listing several threads each section's line sticks within its section, so its pin stays too. Nothing shows above it or, in the sheet, beside the close button, which keeps its own place. A quote shown whole is at most 8 lines (160 px) high, or with its first line 30% of the window's height if that is less, and scrolls inside, so it can't fill the card.
  - `scroll-padding-top`, on the card and the sheet, clears the line, with a larger value while a quote is shown whole (`:has(.whole)`).
  - `inSight` counts from under the line, not from the card's top: the line would otherwise hide part of a long answer to an earlier Ask, and it would never count as read.
- **D6: what a click outside is.** A primary click or tap, pressed and released outside the comment surfaces, that moved 4 px or less (`CLICK_SLOP`), without Shift.
  - It is heard on `document`, `pointerdown` and `click` both in the capture phase, before anything the click does. So it judges what was open before the click: an item's icon closes the open thread and then opens its box; Show closes it and then pins its own.
  - `pointerdown` records where the press began, and whether that was in a surface. A press that began in one, a drag, and a "click" the keyboard or a script makes (`detail` 0) don't count.
  - A press on the reply pill, or in a dialog or popover, doesn't count: neither is the page. A toast is neither, so a click on one counts.
  - The pinned card ignores a click on a highlight (not on a link or control over it), which is `onClick`'s: it pins the thread there, closes the one it belongs to, or, late in a double- or triple-click or over a selection, leaves things as they are. What a click is on is worked out once, before anything closes, because closing the sheet can scroll the page. Markers are inside the surface.
  - Words can be selected beside an open thread by dragging or with Shift. The first click of a double-click counts, and closes it.
  - The click still does what it does on the page: follows a link, presses a button, picks an option. Focus stays where it put it, never the marker or the icon: both surfaces close by a path that skips `returnFocus`, `iconNow` and `focusMarkerOf`.
- **D7: a compose box closes on a click outside only while it is blank.** A thread's half-written reply is kept already ("A Half-Written Reply Is Kept"), so its card always closes. A new comment has nowhere to be kept, so its box stays. A blank box closes on a click on a highlight too, which then pins its thread, under 40 rem as well.
- **D8: the hover card is as wide as the pinned one,** so pinning it doesn't change its width. The compose box stays 26 rem: it holds a few lines of your own.
- **D9: one icon needs less room.** An item keeps 50 px clear for it, and 62 px where it always shows at 40 px (from 78 and 102). Left and Right no longer do anything on it; Up, Down, Home and End move as before.

## Global Constraints

- No schema, route, event or CLI change. `ask` stays valid in a comment's data.
- Widths: 26 rem; 44 rem at `width >= 90rem`; 52 rem at `width >= 120rem`; never wider than the window less 1 rem. Height stays at most 60% of the window's.
- `CLICK_SLOP` 4 px. Whole quote at most 160 px, and with its first line at most 30% of the window's height.
- Styles use only `--ao-*` tokens. The CSP allows no inline style element.

## Interfaces

- `CommentTools.vue`: `<CommentTools :item :name>` draws one button, `data-verb` gone.
- `CommentControl.vue` emits `start` with no argument, and exposes `focus()`.
- `CommentSurface.vue` exposes `start(target, opener?)` in place of `start(verb, target, opener?)`. Its `asked` event stays for a reply in an Ask's thread.
- `web/src/comment/verbs.ts` goes.

## Risks / Trade-offs

- **An agent on an old copy of the skill** treats a question as a plain comment to act on. The old rule already says to ask in the thread when unsure, and the run's note, which is sent each time, carries the new rule.
- **An unread answer to a new question isn't kept** when you leave the page and come back, as for any comment today.
- **A wide card covers more highlights,** so it more often sits below its text than beside it. That is the existing rule.

## Review Focus

The outside click against every existing click rule (toggle, double-click, overlapping highlights, option cards, the report's shadow root, touch), focus after it, and text that must never be lost.

## Review Record

| Round | Reviewer | Material Findings | Outcome |
|---|---|---|---|
| Plan, 1 | Fresh reviewer over the plan | Five: the delete-dialog Escape scenario, focus rules that disagreed, when the click is heard, the skill calling every plain comment feedback, and the top line's untested clauses and `inSight` | All taken, and the nine minor ones |
| Plan, 2 | Same reviewer, confirmation | One: the in-sight clause said the wrong thing and had no test | Reworded and tested as asked, with the one minor one. "No further material findings beyond the one above" |
| Branch, 1 (T2) | Four fresh reviewers over the whole branch | Four: a sliver of a later thread's answer counted as read in a hover card (2 of 4); a tap on a highlight from a blank box in the sheet could pick its option, since the page scrolled as the sheet went (1 of 4); in WebKit, Next lay under the sheet's close button (1 of 4); a double-click (WebKit) or triple-click (Chromium) on a highlight closed the open thread (3 of 4) | All fixed, each with a test that failed before, except WebKit's layout, which the Chromium-only suite can't see: measured in WebKit by hand. Minor ones taken: a whole quote's height in a short window, wording left from two buttons, a test's unused names, a toast click. The refused half of `ask_pill_waits_through_an_outage` stays with the unit test `ask_pill_waits_from_sent_to_answered` |
| Branch, 2 | Fresh reviewer, confirmation and spec check | One, in a test: `blank_box_tap_on_a_highlight_never_picks` passed without its fix, since finding the words scrolled the page away from its end | The window is taller, so the words show at the page's end, and the test checks that nothing scrolled: run three times each, it fails on the build before the fixes and passes after. The two minor ones taken |
| Branch, 3 | Same reviewer, confirmation | None | "No further material findings" |

## Validation Record

On 12/28/2026, on the branch after the review's fixes; what came later changed only a test, run on its own, and comments and docs.

- `pnpm --dir web typecheck`: clean. `pnpm --dir web test`: 519 passed.
- `pnpm --dir web build`, `cargo build`, then `pnpm --dir web e2e`: 531 passed.
- `cargo test`: 996 passed. `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`: clean.
- `pnpm --dir web design:lint`: 0 errors, and 16 warnings and 1 note, as on `main`. `sh scripts/docs/check-links.sh` and strict validation: clean.
- In Safari's engine (WebKit 26), by hand: the new tests pass, but for two that rest on Chromium's own ways (Tab reaching links; no overlay scrollbar at the card's edge), and Next is clear of the sheet's close button at 375 and 700 px.
