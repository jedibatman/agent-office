## Context

The service embeds the web app and updates itself, by default without asking, when the owner is idle. Every tab's event stream drops with the old service and reopens on the new one, and every view then reads its data again. The code that draws the data stays the one the tab was loaded with. The shell is served `no-store`, and its scripts and style sheets carry a hash of their content in their names.

Proof from the owner's Mac (12/31/2026): the update to 0.3.0 went in at 04:22 UTC. A message sent at 12:25:12 UTC names version 2 of the page, published 7 seconds before, so that tab was following live. The service log shows two other tabs still acting on a read from before the update.

## Goals and Non-Goals

**Goal:** no tab goes on running replaced code without the owner knowing, and most replace it on their own.

**Not in this change:** keeping half-written text across a reload; telling an old tab which data it can't draw; the tabs open when this ships, which don't have it.

## Global Constraints

- The CSP, the shell route and the event stream stay as they are (`shell.rs` is a sensitive path).
- No HTML parsing sink (`web/src/no-html-sinks.test.ts`), so the shell is read as text.
- No polling (`live-updates`): the check runs when the stream opens, and its retries only follow a failed read.
- Words: "Agent Office was updated. Reload to use the new version." and "Text you typed and haven't sent may be lost."
- Retry waits: 1 s, doubling to 5 s, as in `live.ts`.

## Decisions

- **D1: the tab compares asset names; the service says nothing new.** On each stream open the tab fetches `/` and takes every `/assets/*.js` and `/assets/*.css` name in it. It took its own from the document as `main.ts` started, before any lazily loaded part adds a link, and only from attribute values that start with `/assets/`: a browser extension can add a style sheet from an address of its own that has `/assets/` further in. It reads with `cache: 'no-store'`. Different sets mean another web app. Passed over: a version in the event stream or the page read, which touches a contract that `wait`, the hooks and the menu share, and reloads tabs for a release that changed no web code. It costs one small loopback request per tab each time the stream opens.
- **D2: the top bar stays in view, and the message is attached under it (owner, 12/31/2026).** The path here: a bar that stuck to the top of the window by itself; then, as that didn't seem sure to be seen, a floating toast; then the owner's pivot: "the top bar should just float as it scrolls out of view on the page so that it always stays visible... which seems like a cleaner design anyways". Today the top bar scrolls away with the page. Read as the whole top bar staying put, which the owner confirmed. How:
  - **One block, always in the window:** a `pinned-top` block in `App.vue` holds the top bar and, under it, the update bar, so the two can't drift apart. It isn't there on the Not Paired screen.
  - **In the top layer.** Comment cards, compose boxes and page previews are popovers there, and `z-index` can't beat them. They are placed on the page and scroll with it, so a bar that was only `position: sticky` would have them slide over it, and the Reload button sits at the right, where a docked card is. The block is a `popover="manual"`, with the browser's popover styles reset (`inset`, `margin`, `border`, `padding`, `background`, `color`, `overflow`, `width`). `overflow` is `visible`, for the tips. Any `display` of its own applies only while `:popover-open`, or it would undo the browser's hiding of a closed popover. `<header class="top">` stays inside it as it is, and the update bar sits beside that header, in a labelled region.
  - **Raised when a popover opens** (`web/src/top/raise.ts`): on a `toggle` event heard on the document as it is captured, only when its `newState` is `open` and its target is a `[popover]` other than the block itself, it is hidden and shown again in one step, which puts it last. Not while focus is in it, so focus is never dropped: that raise is made on the `focusout` that leaves it. Not while `dialog:modal` matches anything, since over a dialog it would be inert and could hide the dialog's buttons: that raise is made on the `close` that leaves none, and looked at again after each screen change, as a dialog taken away while open fires no `close`.
  - **`CommentSurface.vue` treats `[popover]` as over the page** in three tests, for clicks, Escape and focus. The block is left out of them, so a click or a key in the top bar does what it does today.
  - **Its height is known in one place** (`web/src/top/inset.ts`): measured, and published as `--ao-top-inset`. The top padding of `.main` uses it, so the page starts where it does today. It is padding and not a spacer element, which a browser could anchor the scroll to and so move twice. So does `scroll-padding-top` on `html`, with 16 px more, which covers every `scrollIntoView` and what a key focuses. The 16 px are for the focus ring and for a text box, which a browser scrolls to by its caret: with the height alone its top edge stopped 11 px behind the bar. The code that takes the window's top as 0 takes `topInset()` instead: `ThreadCard.vue`, `CommentBox.vue` and `PageCard.vue` where they place themselves, `carriedTo` in `layer.ts`, `showThread` in `CommentSurface.vue` (its middle, or 15% in the sheet, is measured within the room below the block), `inSight` in `sight.ts`, and in `PageView.vue` the test for a reply taller than the window and the reply observer, which is made again with a new `rootMargin` when the height changes. The bottom sheet's greatest height is also held to the room below the block.
  - **Two cards that would reach behind the block are held below it.** A pinned card whose words are partly behind the block, or above the window, starts just below it instead of level with their first line, or its Close button would be out of reach. That holds each time it is placed, as on a resize, but one scrolled out of sight isn't brought back. A hover card above its words is no taller than the room between them and the block, and scrolls inside.
  - **When the update bar appears,** the page's top padding grows. On a page that isn't scrolled that pushes it down. On a scrolled page the scroll moves by the same amount in the same step, so nothing you read or type in moves. Browsers don't do this by themselves for a change of padding (tried in Chromium, 12/31/2026: the words moved down by the whole change).
  - **Cards move with their words, by an explicit call.** Nothing the comment layer watches changes when only the padding does. So `onTopInset` callbacks run in the same step, after the padding and the scroll have changed and before the browser's `scroll` event: `CommentSurface.vue` calls `onPageMoved()` there. In that order its `scrolled` still holds the old scroll, so `carriedTo` sees something that stayed still in the window and moves the card or box by exactly the bar's height; after the event the sum would be wrong. The open page preview is placed again there too (`cardMoved` in `web/src/preview/rowCard.ts`), but only when its row moved in the window, as it could otherwise flip to the row's other side. The scroll we made doesn't close it; that is noted only when the scroll really changed, so your next one still does.
  - **Announced by its own status,** visually hidden, always present, outside the block, with its text set once, as `ReplyPill.vue` does. A status inside the block could be read again each time it is raised, so Reconnecting…'s status moves out of the block in the same way; its words stay in the top bar, hidden from screen readers.
  - **On paper** the block is `position: absolute`, so it prints once, on the first page.
  - **Cost:** the top bar takes 53 px of the window for good, and the update bar about 50 more while it shows, more in a narrow window. On a scrolled page the update bar covers the strip under the top bar as it appears, which can hold a card's close button, until you scroll; moving the page under you would be worse. Passed over: hiding the top bar as you scroll down and bringing it back as you scroll up, which wouldn't always be visible.
- **D3: reload on going to another screen.** A screen change already drops what the old screen held, so a reload there costs only what the tab keeps across screens (D5). It runs after the router has changed the address, so Back and Forward keep working. Only a change of path counts, with no navigation failure: the page list writes its search into the query on every key press, and a link to the page already open changes nothing. This is the case that bit the owner: an old tab, then a click on a new page.
- **D4: in the background, only when the tab holds nothing.** Judged broadly rather than box by box: any `input`, `change` or `click` since the screen was opened counts, whatever it was on, so a control added later is covered without anyone registering it. A scrolled page counts too, since a reload would lose your place. The cost is that some tabs that could reload show the bar instead. The warning in the bar goes by `input` and `change` alone, so it doesn't cry wolf at every click. Passed over: reloading a visible tab, which would pull the page from under you.
- **D5: what no event shows registers a hold.** `holdReload(kind, fn)`. `unsent`, checked in both cases: the outbox, Clear Closed Pages while it deletes, and `pageNotes` while it has an entry. `here`, checked in the background only, for the page shown: replies you haven't seen, with new ones nothing has reported on yet, as nothing does in a hidden tab; change marks; the banner and problem lines, the words for an answer caught by a rewrite, and what a Stop did; and an answer's reply while it is being dealt with, as it has left the outbox by then and the page may be read before its message shows. Why a Stop failed shows only in its open dialog, which D4 covers. `pageNotes` holds only pages with an Ask from before the page had one Comment button, so holding on any entry is rare; one visit to such a page stops self-reloads for the rest of that tab's life, and the bar still shows. The Clear Closed Pages hold is let go when its loop ends, not when its component goes, since the loop outlives it. Passed over: keeping it in `sessionStorage`, code that would go when Ask does (roadmap).
- **D6: once per web app.** Before reloading, the set of names is written to `sessionStorage` (`ao-reloaded-for`); if the write fails there is no reload. Only the latest set is kept, so a later change back and forth still reloads.
- **D7: only while the stream is up.** Otherwise a reload would replace a working app that says Reconnecting… with the browser's error page.
- **D8: judged at three moments, not continuously:** going out of date, going to the background, and a check after the stream reopens. A hold that clears in between leaves the bar, which costs one press.
- **D9: a tab forgets a page that is gone (owner, 12/31/2026).** A tab open on a page deleted before a restart asked for it again on every event of any page: 736 refused requests in the log in one night. `Tracker` in `web/src/live.ts` still held the last read, whose `boot` differs from every event's after a restart, and a different `boot` counts as a change whatever the event is about. On `not_found` it now drops that read. Then only an event about the page itself, or the stream opening again, reads it, so a page published again under the same id still comes back.

**Known limits, left as they are.** None loses an answer or typed text.

- A reply stored in the seconds between the service coming back and a hidden tab reconnecting can lose its "The agent replied" cue, if that tab reloads before it has read the page. The reply is on the page. Waiting for the page's read first would add a state that could get stuck.
- A pin, Stop or Delete on its way doesn't hold a reload on a screen change. The service has it by then; only its message could go unseen.
- In the moment the service goes down, the tab still counts its stream as up, so a screen change then, or hiding the tab, could reload into the browser's error page.

## Interfaces

- `web/src/update/build.ts`: `assetsIn(html: string): string[]` (sorted, unique names), `ownAssets(doc: Document): string[]`, `differs(own: string[], served: string[]): boolean` (false when either is empty).
- `web/src/update/reload.ts`: `createUpdateWatch(deps)` with injected `read`, `own`, `connected`, `reload`, `storage`, `document` and `sending` (the outbox's `hasItems`: it holds every reload, and counts for the bar's warning); returns `{ outOfDate: Ref<boolean>, atRisk: Ref<boolean>, check(): Promise<void>, onScreenChange(to, from, failure?): void, reloadNow(): void, holdReload(kind: 'unsent' | 'here', fn: () => boolean): () => void }`. The app's own instance is exported beside it.
- `web/src/top/raise.ts`: `keepOnTop(block: HTMLElement): { recheck(): void; stop(): void }` (shows the block as a popover, raises it by the rules in D2; `recheck` runs after each screen change).
- `web/src/top/inset.ts`: `topInset(): number` (the pinned block's height in px, 0 without one), `onTopInset(fn: () => void): () => void`, and `trackTopInset(block: HTMLElement): () => void`, which publishes `--ao-top-inset` and keeps your place on a scrolled page.
- `web/src/live.ts`: `connected: Ref<boolean>`, now exported.
- `web/src/answer/outbox.ts`: `hasItems(): boolean`.
- `web/src/main.ts`: `onStreamOpen(check)` and `router.afterEach(onScreenChange)`.

## Rule Mistakes Out

1. **Mistakes made impossible, and what catches the rest.** A new text box can't be forgotten, because any input or click counts as work (D4). A reload loop can't happen (D6). What a later change could forget is a hold for new in-memory state outside the form; the browser test with one case per kind of work is where it is added.
2. **Is the code it copies worth copying?** The retry copies `live.ts`'s shape, and the sharing copies nothing: each tab hears `open` through `share.ts` already.
3. **What takes judgment to use safely?** Code that places or measures something against the window's top must start from `topInset()`, not 0; nothing in the types says so, so the browser tests on cards, focus and replies cover each place there is today, and `DESIGN.md` states the rule. The other is `holdReload`'s kind. `unsent` is the safer of the two and the one its comment says to use when in doubt.

## Review Focus

Losing an answer, a message or half-written text to a reload; reload loops; a false "out of date"; Back and Forward after a reload; the top layer (clicks, Escape and focus around comment cards and dialogs); anything that still takes the window's top as 0.

## Owner's Answers

On the plan page, version 3, 12/31/2026: approved, with these picks.

- **What stays in view:** the whole top bar (D2).
- **How much a tab reloads by itself:** when nothing can be lost (D3, D4).
- **Tabs left open on deleted pages:** fixed here (D9).

## Assumptions

- Vite names every script and style sheet by content, and the entry script or a listed file changes name when any lazily loaded part does, since its importers name it.

## Acceptance Record

**Every suite, 12/31/2026,** on 2d4f66a0, with `main` at d402954a merged in. Clean: typecheck, 567 unit tests, the web and Rust builds, `cargo test` (1,034 passed), `design:lint` (no errors), the link check, and `openspec validate --all --strict`. Browser suite: 637 passed, 3 failed: `find_in_page_reveals_a_folded_line`, `report_with_script_onerror_and_javascript_link_runs_nothing` and `markdown_report_renders_table_in_shadow_root`. The same three fail without this change on the Chromium used here, which is older than the one the repo pins.

**Two real builds swapped under open tabs, 12/31/2026** (headless Chromium, scratch home, both built from 10f423e0, the second with one attribute added to the update bar so that its script has another name). All as designed:

- The same build started again: no update bar.
- The other build: a background tab with nothing left in it reloaded itself. One with a pick waited, with the bar. The page's hidden state was set by script, since a headless tab is never hidden.
- A tab in view showed the bar and didn't reload. Going to a page from it loaded the new app on that page, and Back returned to the list.
- A scrolled page with half a message kept its text and its place, with the warning. Its Reload button loaded the new app.

**WebKit, 12/31/2026** (macOS's own, in a `WKWebView` driven by script, not Safari itself; the same two builds). Passed: the top bar is whole and on top at the top and at the end of a page; a compose box passes behind it and its links can still be pressed; it isn't raised while focus is inside it or a dialog is open, and is raised after; the update bar appears under it with the words, the compose box, its text and its focus where they were; both fit at 320 px with no sideways scroll. Not tried in WebKit: an open thread card, a preview, and a screen reader.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Plan, 12/31/2026 | Independent subagent | Six: a search or a link to the open page would reload; a reload while the service is down; Clear Closed Pages cut short; clicks not counted as work; change marks and messages lost; an Ask's answer that arrives after you leave | D3 to D5 reworked, D7 and D8 added, five scenarios added, and the minor findings on wording, timing and tests |
| Confirmation, 12/31/2026 | The same reviewer | None: "No further material findings" | Three minor findings taken: when the Clear Closed hold ends, a test for the Ask hold, the warning's wording |
| Owner, 12/31/2026 | The owner, on the plan page | A bar isn't good enough; a floating notification that is sure to be seen, reusing the toast | D2 rewritten around a toast |
| Toast, 12/31/2026 | The same reviewer | Four, on raising the toast, reading its words once, scroll padding, and two requirements it contradicted; then "No further material findings" | All taken; the raise rules carry over to the top bar |
| Owner, 12/31/2026 | The owner, on the plan page | A pivot: the top bar should stay in view as the page scrolls | D2 rewritten again; the toast is gone; Q2 added |
| Top bar, 12/31/2026 | The same reviewer | Three: nothing told an open card to move when the update bar appears; moving the scroll breaks Nothing an Agent Does Moves the Screen; A Click Outside Closes a Thread and A Sent Thread Fits the Window needed changing | The explicit call and its order in D2; three modified requirements; a compose box and a preview in `update_bar_keeps_your_place`. All seven minor findings taken |
| Confirmation, 12/31/2026 | The same reviewer | None: "No further material findings" | Four minor findings taken: a requirement's wording, the tests that look for Reconnecting…, when a preview is placed again, and what the update bar covers on a scrolled page |
| Built code, group 1, 12/31/2026 | Independent subagent | One: a card went back behind the bar when it was placed again, as on a resize | Closed by `cards_start_below_the_pinned_top_bar`. Four minor findings taken |
| Built code, group 2, 12/31/2026 | Independent subagent | Two: a background reload could come between an answer's refusal and its message; an extension's style sheet or script counted as the tab's own, for an update bar nothing cleared | Closed by `refusal_is_told_before_a_background_reload` and `what_an_extension_adds_is_not_ours`. One minor finding taken: a case of `background_tab_with_work_waits` for each part of the page's hold |
