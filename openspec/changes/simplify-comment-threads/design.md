## Context

`CommentSurface.vue` owns every way to start and read a comment. `CommentTools.vue` draws an item's two icons, and `CommentControl.vue` the same two at a selection's end. `ThreadCard.vue` draws a thread: a hover card, a pinned card docked at the column's right edge, or, under 56 rem, the bottom sheet's content. The card itself scrolls, its head included. Nothing hears a click outside it.

Ask came with `add-comments-everywhere` (D2, D7, D8): `ask: true` in a comment's data tells the agent to answer and change nothing, may start an unattended run while the page waits, and drives the waiting pill.

## Decisions

D1 to D3 are the owner's, 12/28/2026. D4 onward are planning's.

- **D1 (owner): one Comment button, and the agent reads what you mean.** Amends `add-comments-everywhere` D2, D3, D7 and D8. A question gets an answer in its thread and changes nothing; feedback is acted on, with a reply saying what was done. If it could be either, the agent answers and asks before changing anything. Accepted with it: no waiting pill for a new comment, a question on a page still Waiting on You rides along with the Submit, and "change nothing" rests on the agent's judgement. Passed over: tracking every comment like an Ask, and an "answer only" tick box.
- **D2 (owner): threads are Wide.** 44 rem from a 90 rem (1,440 px) window, 52 rem from 120 rem (1,920 px): the two steps the page column widens at. Passed over: 36 and 40 rem.
- **D3 (owner): a thread's close button stays in view, and a click outside closes the thread.** Dragging a thread was asked about and deferred to its own roadmap item.
- **D4: only the browser stops offering Ask.** Asks already made keep their tag, their pill, their place in unattended reopen and what the agent is told. The service still takes `ask`, so a tab or outbox from before the update loses nothing. Taking out what is then unused (the pill's Ask forms, the flag, the run rule) is its own roadmap item: it reaches into the page view's focus rules, the store and the runner, and nothing the owner asked for needs it.
- **D5: the whole top line is sticky, in the card and in the sheet,** on `surface`, over the thread that scrolls under it. In a hover card listing several threads each section's line sticks within its section, so its pin stays too. A quote shown whole is at most 8 lines (160 px) high and scrolls inside, so it can't fill the card. `scroll-padding-top` keeps what is focused or scrolled to clear of the line.
- **D6: what a click outside is.** A primary click or tap, pressed and released outside the comment surfaces, that moved 4 px or less (`CLICK_SLOP`).
  - A drag isn't one, so words can be selected beside an open thread, and an empty box moves to a new selection as today. Nor is a press that began inside a card, nor a "click" the keyboard makes.
  - A click in a dialog or on the reply pill doesn't count: neither is the page.
  - A click on a highlight or a marker keeps its own meaning for the pinned card: it pins that thread, or closes the one it belongs to.
  - The click still does what it does on the page: follows a link, presses a button, picks an option.
  - Focus stays where the click put it. It doesn't go back to the marker or the icon.
- **D7: a compose box closes on a click outside only while it is blank.** A thread's half-written reply is kept already ("A Half-Written Reply Is Kept"), so its card always closes. A new comment has nowhere to be kept, so its box stays.
- **D8: the hover card is as wide as the pinned one,** so pinning it doesn't change its width. The compose box stays 26 rem: it holds a few lines of your own.
- **D9: one icon needs less room.** An item keeps 50 px clear for it, and 62 px where it always shows at 40 px (from 78 and 102). Left and Right no longer do anything on it; Up, Down, Home and End move as before.

## Global Constraints

- No schema, route, event or CLI change. `ask` stays valid in a comment's data.
- Widths: 26 rem; 44 rem at `width >= 90rem`; 52 rem at `width >= 120rem`; never wider than the window less 1 rem. Height stays at most 60% of the window's.
- `CLICK_SLOP` 4 px. Whole quote at most 160 px.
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
