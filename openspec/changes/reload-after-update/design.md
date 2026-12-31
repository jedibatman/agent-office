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
- Words: "Agent Office was updated. Reload to use the new version." and "Anything you typed and haven't sent will be lost."
- Retry waits: 1 s, doubling to 5 s, as in `live.ts`.

## Decisions

- **D1: the tab compares asset names; the service says nothing new.** On each stream open the tab fetches `/` and takes every `/assets/*.js` and `/assets/*.css` name in it. It took its own from the document as it started. Different sets mean another web app. Passed over: a version in the event stream or the page read, which touches a contract that `wait`, the hooks and the menu share, and reloads tabs for a release that changed no web code. It costs one small loopback request per tab each time the stream opens.
- **D2: a bar, not a toast.** A toast goes by itself and stacks with others; the owner asked for a message that persists. It sits under the top bar, in the page's flow and sticky, so it covers nothing.
- **D3: reload on going to another screen.** A screen change already drops what the old screen held, so a reload there costs nothing more but what the tab keeps in memory across screens: the outbox, and unread answers to your Asks. It runs after the router has changed the address, so Back and Forward keep working. This is the case that bit the owner: an old tab, then a click on a new page.
- **D4: in the background, only when the tab holds nothing.** "Holds nothing" is judged broadly rather than box by box: any `input` or `change` event since the screen was opened counts as work, whatever it was in, so a text box added later is covered without anyone remembering to register it. A scrolled page counts too, since a reload would lose your place. The cost is that some tabs that could reload show the bar instead. Passed over: reloading a visible tab, which would pull the page from under you.
- **D5: what lives outside the form registers a hold.** `holdReload(kind, fn)`: the outbox (`unsent`, checked in both cases), unread answers kept across screens (`unsent`), and unseen replies on the page shown (`here`, checked in the background only).
- **D6: once per web app.** The set of names reloaded for is kept in `sessionStorage`. The same set again shows only the bar.

## Interfaces

- `web/src/update/build.ts`: `assetsIn(html: string): string[]` (sorted, unique names), `ownAssets(doc: Document): string[]`, `differs(own: string[], served: string[]): boolean` (false when either is empty).
- `web/src/update/reload.ts`: `createUpdateWatch(deps)` with injected `read`, `own`, `reload`, `storage`, `document` and timers; returns `{ outOfDate: Ref<boolean>, atRisk: Ref<boolean>, check(): Promise<void>, onScreenChange(): void, reloadNow(): void, holdReload(kind: 'unsent' | 'here', fn: () => boolean): () => void }`. The app's own instance is exported beside it.
- `web/src/answer/outbox.ts`: `hasItems(): boolean`.
- `web/src/main.ts`: `onStreamOpen(check)` and `router.afterEach(onScreenChange)`.

## Rule Mistakes Out

1. **Mistakes made impossible, and what catches the rest.** A new text box can't be forgotten, because any input counts as work (D4). A reload loop can't happen (D6). What a later change could forget is a hold for new in-memory state outside the form; the browser test with one case per kind of work is where it is added.
2. **Is the code it copies worth copying?** The retry copies `live.ts`'s shape, and the sharing copies nothing: each tab hears `open` through `share.ts` already.
3. **What takes judgment to use safely?** Only `holdReload`'s kind. `unsent` is the safer of the two and the one its comment says to use when in doubt.

## Review Focus

Losing an answer, a message or half-written text to a reload; reload loops; a false "out of date"; Back and Forward after a reload.

## Assumptions

- Vite names every script and style sheet by content, and the entry script or a listed file changes name when any lazily loaded part does, since its importers name it.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
