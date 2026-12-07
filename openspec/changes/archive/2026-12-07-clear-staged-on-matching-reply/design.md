# Design: Clear Staged Work Only for the Matching Reply

## Context

`handleReply` in `web/src/views/PageView.vue` runs when an answer's reply arrives. On success it removed the page's stored staged work whenever that record belonged to the page the answer was sent on, without checking which send the record holds. Then, in a view still showing that page, it reset the form to empty, and the staged-work watcher wrote that reset through to storage: an empty form clears storage.

The page watcher already does this the careful way: it starts over and clears storage only while `stored()?.sending === work.sending`.

Two ways newer work reaches storage before an older reply:

- **Another tab sends newer work.** Tab A sends `c1`, tab B shows it as submitted in another tab, changes it and sends `c2`. A's reply for `c1` cleared B's record holding `c2`. If B's send is still waiting (answers can't get through) and B reloads, the work is gone.
- **Another tab changes the work without sending it.** A's reply cleared B's unsent edits. B's storage listener already puts them back (it saves work you changed while the other tab's answer was noted), so this only loses work when B is not open to hear the clear.

## Decisions

### D1. Clear Only the Matching Send

A new `clearSent(pageId, clientId)` in `web/src/answer/staged.ts` removes the stored record only when its `sending` is `clientId`, next to `releaseClientId`, which already does the same match for a refusal. `handleReply` calls it on success in place of the old creation-time check. Client ids are ULIDs minted per send, so a match also means the record is for the page the answer was sent on; a page deleted and published again under the id since keeps its record, as before.

### D2. The Reply's Reset Leaves Storage Alone

The reset in `handleReply` goes through `startOver(p, d, false)`, as the page watcher's does: the form starts over and the staged-work watcher skips writing that reset to storage. The only storage write for a saved reply is D1's.

## Global Constraints

- The stored record's shape, the outbox, `clientIdFor` and the page watcher's rules are unchanged.
- No service, schema or API change.

## Review Focus

- A reply whose send is still in storage clears it, as before (`clears_on_success_closed_or_gone`, `second_tab_reuses_client_id`, `two_tabs_store_one_answer`).
- Nothing else the reply used to clear now lingers: work equal to your standing answer is still cleared by the page watcher, and a closed or deleted page by its own rules.

## Assumptions

- Storage that can't be written (full or off) can leave an older record in place. One that carries a send's client id is cleared by the page watcher once the page lists that id. Older unsent work (no `sending`) stays, and after a reload comes back as staged changes over your answer, where the old code's unconditional clear removed it. Accepted: it needs storage to fail mid-session, and keeping newer work matters more.

## Review Record

| Round | Reviewer | Material findings | Changes |
| --- | --- | --- | --- |
| 1 | Fresh branch reviewer (T1, single layered pass) at fe6b29d | None. Minor: the storage-failure assumption overstated what the page watcher clears; a code comment said client ids are never reused (`clientIdFor` reuses one across tabs) | Assumption rewritten to name the accepted case; comment now says pages never share a client id. No further material findings |
