# Design: Let a Page Change Its Type

## Context

`publish` in `crates/ao-core/src/pages.rs` refuses an existing id whose type differs. Lifting that check alone breaks five things, found by an independent review of the code on 12/31/2026:

- `page_versions` and `answers` don't record a type. A comment on an older version is checked, and an earlier answer is listed, as the page's current type.
- Question state and report state each have a field the other refuses (`updated`, `charts`). One left behind makes every later state patch fail, `closed` included.
- `PageView.vue` builds the earlier version's answer with the new type's rules. `buildAnswer` throws for 16 of the 20 pairs of question types.
- Submit stays where it was while the page under it changes. A blocks page whose inputs are all optional or have defaults builds a valid answer untouched, so one click could submit a page nobody read.
- A page note carries over between options, plan and blocks pages, so "Go ahead" on a plan could be sent with something else.

## Goals and Non-Goals

- **Goal:** one address for a conversation, whatever kind of answer each round asks for.
- **Goal:** nothing the owner did on one type is ever sent as an answer to another.
- **Goal:** nothing the owner typed is lost.
- **Non-goal:** changing to or from checks and work pages.
- **Non-goal:** moving a conversation between two existing pages, or forwarding one address to another.
- **Non-goal:** carrying picks between types, even on identical questions.
- **Non-goal:** any change to a new version of the same type.

## Decisions

- **D1. Same address, new type (owner, 12/31/2026).** Passed over: a new address that the old one forwards to, which leaves comments and answers on two pages; and letting all eight types change, which would erase live rows for a switch nobody has asked for. The six that can change are the ones whose new version opens a round (`opens_rounds`).
- **D2. Only the owning session changes a type.** The type check is what stops an agent that reuses another session's id by accident, whenever the types differ. A session that means to take a page over publishes once in the page's type, then changes it. The cost is that extra version.
- **D3. The type is stored on each version and each answer.** `page_versions.type` and `answers.page_type`, both `TEXT NOT NULL DEFAULT ''`, filled from `pages.type` by migration `0013`, which is right for every existing row because no page has ever changed type. Answers need their own copy because they outlive their version, which goes after 10 newer ones. `pages.type` stays as the current version's type, since the list and Waiting on You read it, and one `UPDATE` in `publish` sets it with `current_version`. Passed over: working the type out from the data's shape, which goes wrong silently when a shape gains a field; and a `CHECK` on the new columns, which would mean a table rebuild for the next new type. An empty type is never written, and reading one fails.
- **D4. A type change empties the live state,** in the publish transaction, and raises the revision if there was any. The round keys go on every new version already; what else could be left (`updated`, `charts`) belongs to the old type. Emptying it leaves nothing to list or forget.
- **D5. The refusal is `type_change_refused`, 409,** with one of two fixed sentences that name the page's type and what to do, and no page data:

  Checks and work:

  > this page's type is `<type>`, and checks and work pages can't change type, nor can another page become one: their rows are live state, which a change would erase. Publish under a new id

  Another session's page:

  > this page's type is `<type>` and another session owns it. Only the owner can change its type. If you meant a page of your own, use another id. If you mean to take this one over, publish it as `<type>` first, then change its type

  It is checked after `create_only` and before the open-run rule, where the check is today. When both apply, the first sentence is given.
- **D6. `publish` prints `changed_type_from`,** the page's previous type or `null`, beside `took_over_from`. An owning session that reuses its own id by mistake was refused before; now it is told.
- **D7. Staged work records its type** in a `type` field beside its fingerprints, not in them: a fingerprint that changed would drop every unsent pick at the update. In memory the field is required, so the compiler finds every place that builds staged work by hand (`fresh`, `carryOver`, `nothingStaged`, and reading a stored record). Only the stored record may lack it: `loadStaged` takes the page's type and fills it in, as `created` is, so comparing it with work held here doesn't differ over a missing field.
- **D8. Work of another type is taken apart, never carried (owner, 12/31/2026: Start Empty, Keep Your Words).** One function, `leaveType`, does it, in the page watcher on every page read, before the return for a page without a form and before anything reads the work as the page's type:
  1. A closed page, a report included, lets go of staged work and earlier edits, as today for question pages. Nothing below runs.
  2. Earlier edits sent with an answer the page lists go, as today.
  3. The work held here and the stored record are judged apart, since another tab may have written the record:
     - **Held work of another type:** its typed text is kept (D9), and the form then starts as if the page had just been opened. That is today's first-draw path: a stored record of the page's own type is loaded, unless it is from a newer version than the one shown (this tab's read is late), else `fresh`, with no marks and no pre-fill. A record that isn't loaded is left as it is.
     - **A stored record of another type, from an older version than the one shown:** its typed text is kept, and the record is cleared, or written over with this tab's work if that is unsent work on the page's type. The form isn't touched.
     - **Either one of the page's own type,** or a stored record from a newer version than the one shown (this tab's read is late): left alone.

     Where labels need a read (D10), the step waits for it, with the old work still in storage. The form is empty and held meanwhile only when it was the held work that was old. The record and the page's answers are looked at again when the read is done, so an answer saved meanwhile keeps none.
  4. On any page but a draft, earlier edits under a draft's key move to the kept text, whether or not anything was staged. Each is named from its own version's data, read as in D10, and keeps its version and its `sent` mark. A Submit made before the move is done takes out none of them.
  5. A page without a form holds empty work of its own type. Going from it to a form is then a type change like any other, and starts from `fresh`.

  Work keeps nothing when it is a pre-fill you never touched, when it is just your standing answer, or when the page now shown lists the client id it was sent under (`usedUp`), which covers a reload before the reply. As a second lock, `shown`, the one place the form and Submit read from, gives empty work whenever the staged work's type isn't the page's.

  Every write and every clear of the stored record goes through one pair in `staged.ts`, `writeStaged` and `clearStagedOf`: the save on every change and its clear when nothing is left, Submit, the save after another tab's clear, and `startOver`. Each is given the work it acts for, and looks at the record first:
     - **A record of another type from an older version:** its text is kept, in storage only, with the labels it can give at once, and then it is written over or cleared.
     - **A record of another type from a newer version:** it is left alone, since this tab is the one behind. A write stores only this tab's typed text, as kept text, in place of what this tab last put there, so typing doesn't pile up entries; a clear takes that text out again. This holds only while the tab still holds the work that text came from. Once step 3 takes that work apart, the text is ordinary kept text, and no later write or clear takes it out: a tab only takes back text put there by the very work, by type and version, that it still holds.
     - **Anything else:** as today, including a record with another creation time, which belongs to a deleted page: it is written over or cleared, and its text isn't kept.

  Text that can't be stored, because storage is full, never costs the record it came from: `keepEarlier` says whether it stored, and if it didn't, the record is neither written over nor cleared. The text and this tab's work are then held in the tab only, and the next page read, write or clear tries again. The same goes for the drafts' earlier edits of step 4, which stay under their own keys until the move is stored.

  Only a close, a page that is gone and a send that was saved clear the record without this check, as today.

  A tab that was closed while a page went to another type and back finds work of the page's own type, and carries it over by the ordinary rules: it was made on that type, and unchanged items are still what you answered.
- **D9. Kept text lives with the earlier edits.** It is a kind of `EarlierEdit` in the same record (`web/src/answer/earlier.ts`, `ao:earlier:<page id>`) under a key starting `t:` followed by its label (`u:` for a plain label with no name to go by, so an item that is itself called "Note" isn't taken for one), so every rule for how long it lasts, across tabs, reloads, sends, closes and deletes, is the one already written and tested. What counts as typed: notes, Other text, draft edits, a blocks page's text, number and date inputs, and row notes. Picks don't. Earlier edits of drafts are moved under these keys too, since the drafts they belong to are gone. Text in work that was on its way is marked `sent` with that send's client id, so it goes if the answer turns out to have been saved, and stays if it was refused. After a type change the list shown is what this tab held together with what is stored, so both tabs list it and a Submit only takes out texts that were on screen. The same text from the same version is listed once: of a plain label and a name, the name is kept (`withKept`).
- **D10. Labels come from the old version's data:** the version just shown, else a read of it (`/versions/{v}`), else none. Without data, the labels are the plain "Page note", "Note", "Other text", "Edited draft" and "Answer", and every text or number in a blocks page's `inputs` is kept, an option id of a choice included: showing one too many is better than losing words. `values`, which only ever holds picks, is never kept. The new page is shown while that read runs, with the wait `finishRestore` already has. Submit is off meanwhile only when it was the held work that was old, as D8 says. Text that isn't listed yet isn't marked as offered, so a Submit made then can't take it out.
- **D11. Kept text is a panel above the form,** `KeptText.vue`, headed "What You Had Typed", with each text under its label and version, and Dismiss for all. Clicking anywhere on a text copies the whole of it (owner's comment, 12/31/2026). A line above the texts says so ("Click a text to copy it."), for a touch screen too, and each text shows it three ways: the text takes `stripe-hover` and a pointer cursor, a "Click to copy" tooltip shows at its start, and a copy icon button (Lucide `Copy`, no word) sits at its right. The icon is always there, not only on hover, since a touch screen has no hover and the keyboard needs something to land on. After a copy it turns into a check for 2 seconds, the tooltip reads "Copied" (or "Copy failed"), and a polite status says the same. Dragging to select part of a text selects it and copies nothing. It shows on reports too, which have no Submit to clear it. It is open from the start (owner, 12/31/2026), so you see at once that nothing was lost; passed over: one folded line with Show, which keeps the form higher but asks you to remember what you had typed.
- **D12. An open tab says so and holds Submit.** When this view has drawn a page as one type and then draws the same page (same id and creation time) as another, a line says "The agent changed this page from <old> to <new>.", with a Got It button. After several changes it names the latest. Submit is off, with the reason beside it, until you press Got It or change anything on the form; either also takes the line away. A pick made in the full-size mock-up view does neither, whenever the view was opened: it stays open through a change of type, with the page and the line behind it. A page opened fresh, or reloaded, has no line: you are looking at the page for the first time. It is held in memory only. A leftover line that an answer was saved goes when the type changes: it is about the old type, and the answer stays listed below the page. One that says an answer was refused because the page changed or was being rewritten becomes "Your answer wasn't saved: the page changed to another type first.", since there are no marked changes to review any more. One that names another reason, such as `too_large`, keeps it. None shows once you have answered a later version, in another tab say, or once the words about a rewrite have gone with their version (`refusalLeft`).
- **D13. A Submit refused because the page changed type first** says "Your answer wasn't saved: the page changed to another type first." and, while kept text is listed, "What you typed is kept above.", in place of the words that ask you to review marked changes. It covers both refusals, `stale_version` and `page_rewriting`, since the skill has agents set `rewriting` before they publish. The type it was sent on travels with the send (`OutItem.type`), so a view opened after the Submit can tell too. A page can also be back on its first type by the time the refusal arrives, so the client ids of work taken apart are remembered beside the outbox, for every view in the tab, and get these words as well.
- **D14. Earlier answers are drawn by their own type,** with names from their own version's data while the service still keeps it, else ids, as for an item that has gone. Only answers of another type than the page's cost a read, once each version; a failed read is tried again at the next read of the page. A tab that already read the version keeps the names until it is reloaded.
- **D15. A report's comments need its body.** The report's root is let go of when the page stops being a report, so its comments are listed as Outdated by the existing rule. A half-written comment stays open as it does on any new version, and can still be sent, since it is checked against the version it names.

## Global Constraints

- Migration number 13 (12 until `main` took it on 12/31/2026), checked again against `origin/main` before the merge (AGENTS.md, Migration Numbers).
- No migration rebuilds a table; no `CHECK` on the new columns.
- Fingerprints of existing pages don't change (`separate-yes-no-from-choices` depends on it too).
- The answers that `take`, the hook lines and the socket give keep their shape. The socket's publish reply gains `changed_type_from`.
- Agent text and your kept text are drawn as text, never as HTML. No `localStorage` key is added.
- Nothing an agent does moves focus, scrolls or opens anything.

## Interfaces

- **Group 1 produces:** `Error::TypeChangeRefused { current: PageType, why: TypeChangeRefusal }` with `TypeChangeRefusal::{LiveRows, NotOwner}`; `Published.changed_type_from: Option<PageType>`; `AnswerView.page_type: PageType`; `Store::version_data(&PageId, u32) -> Result<(PageType, Value), Error>`.
- **Group 2 consumes** those and produces the wire: `GET /api/pages/{id}/versions/{v}` gives `{version, page_type, data}`; each of a page read's `answers` has `page_type`; `publish` prints `changed_type_from`.
- **Group 3 consumes** the wire and produces:
  - `Staged.type: PageType`; `StoredStaged`, the same with `type` optional, which only `staged.ts` sees; `fresh(type, data, version, title?, created?)`; `nothingStaged(type, version)`; `loadStaged(pageId, created, type): Staged | undefined`; `carryOver` keeps the type; `writeStaged(pageId, created, work, texts)` and `clearStagedOf(pageId, created, work, texts)` hold the rule above, where `texts` gives a piece of work's typed text; `forgetLateText(pageId)`, called by `leaveType` once held work's text is kept. Only `writeStaged` and `clearStagedOf`, `clearSent`, `clearStaged` and `releaseClientId` touch the record.
  - `web/src/answer/earlier.ts`: `keepEarlier(pageId, created, added, merge = withEdits): boolean`, false when the text couldn't be stored. Kept text passes `withKept` as `merge`.
  - `web/src/answer/keptText.ts`: `keptText(work: Staged, data: PageData | undefined): EarlierEdits` (keys `t:<label>`, or `u:<label>` with no name, marked `sent` while `work.sending` is set), `splitKept(edits: EarlierEdits): { drafts: EarlierEdits; kept: EarlierEdits }` (by key: `d:`, or `t:` and `u:`), `movedDrafts(edits: EarlierEdits, dataOf: (version: number) => PageData | undefined): { gone: EarlierEdits; kept: EarlierEdits }`, `withKept(held: EarlierEdits, added: EarlierEdits): EarlierEdits`, and `keptEntries(edits: EarlierEdits): { label: string; edit: EarlierEdit }[]`.
  - `web/src/answer/versions.ts`: `createVersionReads(): VersionReads`, with `peek(page, version): VersionData | undefined`, `keep(page, version, type, data): void` and `read(page, version): Promise<VersionData | undefined>`, where `VersionData` is `{ type: PageType; data: PageData | undefined }`, keyed by id, creation time and version, in place of the `earlierData` map. `read` answers from what is kept, else asks the service once at a time per version; a failed read gives `undefined` and isn't remembered, so the next one tries again, except `version_gone`, which is: that version gives `undefined` from then on without asking.
  - `web/src/mockups/scope.ts`: `provideAssetPage` returns `{ viewIsOpen(): boolean }`, whether the full-size mock-up view is open (added in group 4).
  - `web/src/ui/copy.ts`: `copyText(text: string): Promise<'Copied' | 'Copy failed'>` and `SAID_MS`, how long the result shows.
  - `KeptText.vue` (`entries` in, `dismiss` out).
  - `OutItem.type?: PageType`, set on an answer and not on a comment, and `noteTakenApart(clientId)` and `wasTakenApart(clientId)` beside the outbox.
- **Group 4 consumes** `keptEntries` and `KeptText.vue`, and produces the notice.

## Boundary Contract: `Store::publish`

- **Takes** what it takes today. **Gives** `Published` with `changed_type_from`.
- **Refuses** a changed type when either type is checks or work, or when the caller isn't the owner; a refusal writes nothing.
- **In one transaction:** the version row with its type, `pages.type` with `current_version`, the emptied state, and the event. No reader can see a type and data that don't belong together.
- **Delta:** today every changed type is `InvalidData{path:"type"}`.

## Rule Mistakes Out

1. **Mistakes made impossible, and what catches the rest.** Emptying the state (D4) means no field can be left that the new type refuses. Reading a version's type from its own row means no reader can pair old data with a new type. `version_data` returns the two together, so a caller can't take one and forget the other. `Staged.type` is required in memory, so work can't be built without one, and `shown` won't give the form work of another type even if a caller forgets `leaveType`. What a later change could still miss is a new kind of typed input that `keptText` doesn't know: it switches over the input types with an exhaustive `never`, so a new one fails the typecheck.
2. **Is the code it copies worth copying?** The kept text copies nothing: it uses the earlier-edits record as it is. The migration follows `0005`, which adds and fills columns in place.
3. **What takes judgment to use safely?** Whether to change type at all is the agent's judgment, and the owner's picks go when it does. The skill says when, and `changed_type_from` shows a change that wasn't meant.

## Review Focus

- That no pick, verdict or note can be sent on a type it wasn't made on, across reloads, tabs, a refused Submit and a pre-fill.
- That typed text survives every one of those too.
- That a page read never pairs one version's data with another's type.
- That Submit can't be pressed on a page that changed under the pointer.
- That a database with pages, versions and answers from schema 12 comes through the migration whole.

## Order With Other Changes

- **After `separate-yes-no-from-choices`,** merged 12/31/2026 and taken in here. It also modified "Error Shape" and "Error to HTTP Status", and archiving writes a modified requirement whole, so this change's copies were rebuilt from `main` with its `UnclearChoice` in them (task 0.2). No other requirement modified here had changed, there or in `serve-several-agent-hosts` below.
- **After `reload-after-update`,** merged 12/31/2026 and taken in here. It reloads a tab in the background unless something holds that. A reload would take the type line and its hold on Submit away unseen, so the line joins the page's `holdReload('here', …)` in `PageView.vue`, and its requirement, "An Out-of-Date Tab Reloads in the Background", is modified here to name the line. Kept text needs no hold: it is stored. Tabs loaded before this change don't know how to change type and can fail on a switch. A tab from a prerelease with that change says so in its update bar or reloads itself; a tab on 0.3.0 or earlier does neither (Limits).
- **After `serve-several-agent-hosts`,** merged 12/31/2026 and taken in here. It took migration 12 (`0012_session_host.sql`, columns on `sessions`, none of the tables here), so this change's is 13, and the service-lifecycle requirements that name the schema version are modified here only for that number and the two new columns.
- **Beside `fix/comment-gaps`,** in progress on 12/31/2026: `CommentSurface.vue` and its own browser-ui requirements, none of them modified here.

## Limits

- **An old tab.** A tab still running the web app from before this change may show errors when a page switches type, until it is reloaded. One on 0.3.0 or earlier also carries picks and notes across a change of type where the ids match, and the service accepts its Submit, since that tab has read the new version. Such a tab has no update bar, so the release notes say to reload open tabs once after this update. Passed over: a check in the service for the type a tab thinks it answers. It would be there for good, for tabs that are gone after one reload.
- **Work stored before the update** has no type. If its page changes type between the update and the tab's next load, that work is taken as the new type's, and the carry-over rule of today applies to it once.
- **Kept text can hold words you have sent,** when they were part of work you had since changed: an answer you were changing, or an edit you sent that the agent has since reworded. So the card says only that none of it is on the new page, and the answer's own row shows what was sent. Passed over: leaving those out, which means matching texts across versions, and a miss would lose words.
- **Kept text sent or dismissed in one tab** stays listed in another that is open until that one is reloaded, as a draft's earlier edits do already. It is only listed.
- **Kept text shows no picks,** so you pick again from memory. The owner chose this.
- **Browser storage that is full:** while a page's typed text can't be stored, the old work it came from stays in storage, so text you dismissed or sent can be listed again until there is room. It is only listed, never sent.
- **An agent can change type needlessly,** and each time costs the owner their unsent picks. Only the skill speaks to that.

## Migration Plan

`0013` runs in the ordinary migration transaction when the service starts, with `0012` when both are pending: two `ADD COLUMN`s and two `UPDATE`s. If it fails, nothing is changed, and after a self-update the start guard puts the previous build back. There is no downgrade once it has run: an older build refuses schema 13, as for every schema change, so if the new build fails after that, the way back is a newer build. The release notes say so.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Design, 12/31/2026 | Fresh, against the code, before the owner's picks | Five: the open tab throws on most switches; one click can submit an unseen page; leftover state blocks later patches; comments on the older version are refused; earlier answers go blank, and a type on versions alone doesn't cover pruned ones | D3, D4, D8, D12 and D14 |
| Plan, 12/31/2026 | Fresh, over all artifacts and the code | Ten: the type was lost after one ordinary version; reports had no defined path; earlier edits alone stayed hidden, then were deleted; a saved answer's text could be listed; a closed tab's text could be overwritten; a Submit refused as being rewritten asked for a review; six main requirements still said otherwise; archiving would erase the sibling change's error; two tiers were too low; the version reads had no way to keep data in hand. Seven minor | D5, D7 to D14, Interfaces, Order With Other Changes, the deltas and tasks 0 to 4. All seven minor ones taken |
| Plan fixes, 12/31/2026 | The same reviewer, over the revision | One: with two tabs open, a tab that caught up late cleared the other's new picks, or reset its form. Six minor, about the one write rule, doubled labels, how moved edits get names, a page back on its first type, a stale pointer and text already sent. The other 16 earlier findings closed | D8 step 3 judges the two apart; D8, D9, D13, Interfaces, the deltas and tasks 3.1 to 3.6. All six minor ones taken |
| Plan fixes again, 12/31/2026 | The same reviewer, over the revision | One: a tab still behind could replace or clear the other's newer record, so its picks lasted only in memory. Two minor, about a loose rule on sent text and views opened later | D8's rule for every write and clear, D9 (the loose rule is gone), D13, Interfaces, the deltas and tasks 3.1, 3.4 and 3.6 |
| Plan fixes, third pass, 12/31/2026 | The same reviewer, over the revision | One: a late tab could take back typed text that a type change had already kept. One minor, about a record left by a deleted page. The reviewer gave the text that closes the first and asked for no further pass with it in as written; it is | D8, Interfaces and task 3.1 |
| Group 1, 12/31/2026 | Fresh, against the code | None, and nothing minor | Nothing |
| Group 2, 12/31/2026 | Group 1's reviewer, against the code | None. One minor: a module comment gave the old reply shape | The comment |
| Group 3, 12/31/2026 | Fresh, against the code | One: a tab whose read was late loaded the other tab's work from a newer version, carried it back, and lost what the older version didn't have. Five minor: full storage could lose typed text, a plain click over a selection copied nothing, a restore used another type's data, four rules had no test, and one export went around the write rule | `start` loads only work from the version shown or an older one (D8 step 3). `late_read_leaves_newer_work_on_the_new_type` covers it, and failed before the fix. All five minor ones taken |
| Group 4, 12/31/2026 | Fresh, against the code | One: Pick This in the full-size mock-up view, which stays open through a change of type, took the line and the hold away before the line could be seen. One minor: after a failed version read an answer's row showed ids until the page was reopened | A pick made while the view is open leaves both (D12). `pick_in_the_full_size_view_keeps_the_type_line` covers it, and failed before the fix. The minor one taken (D14) |
| Group 5, 12/31/2026 | Fresh, against the code | Three: the copy icon's tooltip closed when the pointer moved onto it; only one of the lines about an earlier answer was dealt with on a type change (two more, about a page being rewritten, were found in the confirmation pass); DESIGN.md's Tooltips section was out of date | A tooltip each for the words and the icon; every such line dealt with; the section corrected. Closures: `clicking_kept_text_copies_it` moves onto both tooltips; `late_saved_line_goes_with_the_old_type` and `refused_answer_still_says_so_after_a_type_change`; no check for the wording, which no test can judge |
| Whole branch (T3), 12/31/2026 | Six fresh reviewers at 710cd4fd, each over all of it | Two: a tab still on 0.3.0 carries picks across a type change and the service accepts them, where Limits said it couldn't (shown with 0.3.0's web app); the card said "none of this is sent" of text that had been (found by two). Twelve minor | The first is documented, in Limits and the 0.4.0 notes; no check, since the fault is in a released build. The second: the card's words, with `kept_text_never_claims_it_was_not_sent`. Minor ones fixed with a test that failed before: a refusal shown after another tab's answer, one that came back with the wrong cause, one whose own reason was replaced (`refused_answer_still_says_so_after_a_type_change`), a late tab that never took in the newer work (`late_read_leaves_newer_work_on_the_new_type`), an item called "Note" (`an_item_may_be_called_what_a_plain_label_says`). Fixed in words: names in earlier answers, a report's charts in the skill, the update limit. A guard that did nothing is gone. Recorded in Limits: the list in a second open tab |
| Branch fixes, 12/31/2026 | Fresh, over 710cd4fd..1b6b5602, the merge of `main` with the new migration number included | None. Two minor, both about two tabs: a late tab's untouched pre-fill still hid the newer work, and a refusal stayed up after an answer in another tab to the version of the new type | Both fixed (`drawn`, and a watch on your answer), with tests that failed before: `late_pre_fill_gives_way_to_newer_work`, and a new part of `refused_answer_still_says_so_after_a_type_change`. A second pass, over 46ab2075, found the line could still stay when that answer is first read with its result; fixed the way the reviewer had tried, with a part of the same test that failed before |

Plan approved by the owner on 12/31/2026, with the open panel (D11) and the copy icon from their comment.

## Acceptance Record

- **A copy of a real database, 12/31/2026 (6.2):** made with SQLite's backup and opened in a throwaway home by the binary at 1bca8dbb. Schema 11 became 12, with integrity and foreign keys sound. All 48 pages, 121 versions, 96 answers, 48 states and 67 replies were unchanged, and each page, version and answer read back with its type and data. Again at 1b6b5602, once `main` had taken 12: schema 11 became 13, with all 47 pages, 118 versions, 101 answers, 47 states and 71 replies unchanged.
- **The commands, 12/31/2026 (6.1):** clean at 46ab2075: 1,103 Rust tests, 691 web unit tests, formatting, clippy, type check, design lint, release and docs scripts, and the OpenSpec and link checks. Browser suite in Chromium: all but three tests, which fail on `main` too with this Mac's older Chromium. The one fix after it, b5c7d65f, was checked with the type change and answer tests, the unit tests and the type check.
- **By eye, 12/31/2026 (6.3):** Chromium and Playwright's WebKit 2248, light, dark and 360 px wide, on a throwaway service at 40214fcb. An open options page with a note became a plan, a report, then a blocks page: the line, the kept text, the copy tooltip and the earlier answer's row were right, and nothing ran off the side. The first look, at 1bca8dbb, led to 40214fcb: the tooltip was far from the words, nothing said to click before you hovered, and an old "Your answer was saved." stood beside a line saying that nothing had been sent.
