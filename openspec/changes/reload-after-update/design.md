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
- Words: "Agent Office was updated", "Reload this tab to use the new version.", Reload, and "Text you typed and haven't sent may be lost."
- Retry waits: 1 s, doubling to 5 s, as in `live.ts`.

## Decisions

- **D1: the tab compares asset names; the service says nothing new.** On each stream open the tab fetches `/` and takes every `/assets/*.js` and `/assets/*.css` name in it. It took its own from the document as `main.ts` started, before any lazily loaded part adds a link. It reads with `cache: 'no-store'`. Different sets mean another web app. Passed over: a version in the event stream or the page read, which touches a contract that `wait`, the hooks and the menu share, and reloads tabs for a release that changed no web code. It costs one small loopback request per tab each time the stream opens.
- **D2: a floating toast that can't be missed (owner, 12/31/2026).** The first plan had a bar under the top bar. The owner turned it down: "i want a floating notification that is guaranteed to be visible.. perhaps reusing the existing toast notification component". So the message is a toast in the existing stack, with the toast's look, drawn by `Toasts.vue`, with these differences:
  - **It isn't in `ToastQueue`.** The queue's rules (10 seconds, three at most, gone when the page stops waiting) are all wrong for it. It is drawn last in the stack, at the corner, so page toasts grow above it and it never moves for them.
  - **The stack goes into the top layer while it shows.** Comment cards, compose boxes and page previews are popovers there, and `z-index` can't beat them. The stack becomes a `popover="manual"`, and when another popover opens (a `toggle` event heard on the document as it is captured) it is hidden and shown again in one step, which puts it last. It isn't raised while focus is in it, so focus is never dropped.
  - **A modal dialog covers it until it closes.** Drawn over one it would be inert, so its button wouldn't work, and it could hide the dialog's own buttons.
  - **`CommentSurface.vue` treats `[popover]` as over the page** for clicks, Escape and focus. The stack is left out of those three tests, so a click on a toast still closes a thread as the spec says.
  - **No Dismiss,** as it must stay. So the page makes room for it at its foot and in its scroll padding, as it does for the bottom sheet.
- **D3: reload on going to another screen.** A screen change already drops what the old screen held, so a reload there costs only what the tab keeps across screens (D5). It runs after the router has changed the address, so Back and Forward keep working. Only a change of path counts, with no navigation failure: the page list writes its search into the query on every key press, and a link to the page already open changes nothing. This is the case that bit the owner: an old tab, then a click on a new page.
- **D4: in the background, only when the tab holds nothing.** Judged broadly rather than box by box: any `input`, `change` or `click` since the screen was opened counts, whatever it was on, so a control added later is covered without anyone registering it. A scrolled page counts too, since a reload would lose your place. The cost is that some tabs that could reload show the toast instead. The warning in the toast goes by `input` and `change` alone, so it doesn't cry wolf at every click. Passed over: reloading a visible tab, which would pull the page from under you.
- **D5: what no event shows registers a hold.** `holdReload(kind, fn)`. `unsent`, checked in both cases: the outbox, Clear Closed Pages while it deletes, and `pageNotes` while it has an entry. `here`, checked in the background only: unseen replies, change marks, and the banner, problem and Stop lines of the page shown. `pageNotes` holds only pages with an Ask from before the page had one Comment button, so holding on any entry is rare; one visit to such a page stops self-reloads for the rest of that tab's life, and the toast still shows. The Clear Closed Pages hold is let go when its loop ends, not when its component goes, since the loop outlives it. Passed over: keeping it in `sessionStorage`, code that would go when Ask does (roadmap).
- **D6: once per web app.** Before reloading, the set of names is written to `sessionStorage` (`ao-reloaded-for`); if the write fails there is no reload. Only the latest set is kept, so a later change back and forth still reloads.
- **D7: only while the stream is up.** Otherwise a reload would replace a working app that says Reconnecting… with the browser's error page.
- **D8: judged at three moments, not continuously:** going out of date, going to the background, and a check after the stream reopens. A hold that clears in between leaves the toast, which costs one press.

## Interfaces

- `web/src/update/build.ts`: `assetsIn(html: string): string[]` (sorted, unique names), `ownAssets(doc: Document): string[]`, `differs(own: string[], served: string[]): boolean` (false when either is empty).
- `web/src/update/reload.ts`: `createUpdateWatch(deps)` with injected `read`, `own`, `connected`, `reload`, `storage`, `document` and timers; returns `{ outOfDate: Ref<boolean>, atRisk: Ref<boolean>, check(): Promise<void>, onScreenChange(to, from, failure?): void, reloadNow(): void, holdReload(kind: 'unsent' | 'here', fn: () => boolean): () => void }`. The app's own instance is exported beside it.
- `web/src/live.ts`: `connected: Ref<boolean>`, now exported.
- `web/src/answer/outbox.ts`: `hasItems(): boolean`.
- `web/src/main.ts`: `onStreamOpen(check)` and `router.afterEach(onScreenChange)`.

## Rule Mistakes Out

1. **Mistakes made impossible, and what catches the rest.** A new text box can't be forgotten, because any input or click counts as work (D4). A reload loop can't happen (D6). What a later change could forget is a hold for new in-memory state outside the form; the browser test with one case per kind of work is where it is added.
2. **Is the code it copies worth copying?** The retry copies `live.ts`'s shape, and the sharing copies nothing: each tab hears `open` through `share.ts` already.
3. **What takes judgment to use safely?** Only `holdReload`'s kind. `unsent` is the safer of the two and the one its comment says to use when in doubt.

## Review Focus

Losing an answer, a message or half-written text to a reload; reload loops; a false "out of date"; Back and Forward after a reload; the toast stack in the top layer (clicks, Escape and focus around comment cards).

## Open Question

- **Q1: also stop tabs on deleted pages from reading again?** A tab open on a page that was deleted before a restart asks for it again on every event of any page, since the read it still holds has the old `boot` (`Tracker.newer` in `web/src/live.ts`). Harmless, but 736 refused requests in the log in one night. The owner decides on the plan page.

## Assumptions

- Vite names every script and style sheet by content, and the entry script or a listed file changes name when any lazily loaded part does, since its importers name it.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Plan, 12/31/2026 | Independent subagent | Six: a search or a link to the open page would reload; a reload while the service is down; Clear Closed Pages cut short; clicks not counted as work; change marks and messages lost; an Ask's answer that arrives after you leave | D3 to D5 reworked, D7 and D8 added, five scenarios added, and the minor findings on wording, timing and tests |
| Confirmation, 12/31/2026 | The same reviewer | None: "No further material findings" | Three minor findings taken: when the Clear Closed hold ends, a test for the Ask hold, the warning's wording |
| Owner, 12/31/2026 | The owner, on the plan page | A bar isn't good enough; a floating notification that is sure to be seen, reusing the toast | D2 rewritten; three requirements replace the bar's |
