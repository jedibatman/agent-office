# Design: Keep Submitted Answers

## Context

Today (`web/src/views/PageView.vue`), a successful Submit resets the staged work to a fresh, empty form (`handleReply`), and the browser-ui spec removes the staged copy from local storage ("Staged Choices Kept Until Sent"). A closed page resets the form too ("Closed Pages"). The answer list (`web/src/answer/AnswerList.vue`) shows each answer's kind, version, time, maker and status, but for an `answer` it shows no content (`sentText` returns nothing for that kind). So once you submit, nothing on the page says what you chose.

The page read already carries everything needed: `page.answers` holds every answer with its `data` (the M1 payload), `made_by_person`, `version` and live `status`; `page.state` holds the agent's `status`, `result` and `closed`. A new version clears `status`, `result` and `closed` (page-store spec).

## Goals / Non-Goals

**Goals**
- The form shows your latest answer to the version on screen after Submit, after a reload, and on a closed page.
- A distinct read-only state while the agent works on that answer, with a way out.
- No accidental second send of the same answer.
- Each answer row says what it sent.
- A new version starts from your last answer where it still fits (D3).

**Non-Goals**
- No schema change, store write or CLI change (D2). The service gains one read-only browser route (D3a) and the read-only store method behind it (`version_data`).
- No change to messages, comments or reports.
- The agent-office skill gains only the item-id contract (D3b); it already tells agents to reply with `result` and `closed`, which is what unlocks the form.
- Answers made by agents (`made_by_person: false`) are not shown on the form; they keep their row in the list.

## Decisions

### D1. Owner Choices (12/6/2026)

On the decision page, from sketches A–D:
- **Display:** your picks stay on the form with Submitted tags, are summarised in each answer row, and the form is read-only while the agent works ("C with a read-only state").
- **Unlock:** when the agent replies (a result, a close or a new version), or when you press Change Answer.
- **Resubmit:** Submit stays off until you change something.

On the plan page (round 1): unlock from what the page already shows (D2); for a new version, pre-pick from the previous version unless something shows it isn't compatible (D3, redrafted for round 2).

### D2. Telling That the Agent Replied, Without a Schema Change (Owner, 12/6/2026)

The lock ends when the page's state holds a `result` or `closed: true`, when a newer version is shown, or when the answer is set aside. The UI judges this from the state it already receives; the service records no time for a `result`.
- **Limitation:** a second answer on a version that already has a `result` (you pressed Change Answer after the agent replied, and submitted again) is not locked, since the old `result` still counts as a reply. Agents close a page or publish the next round once they act, so this is rare.
- **Alternative (offered on the plan page, not chosen):** the service stamps `replied_ms` on a page when a state patch adds or changes `result` or sets `closed`, and the lock compares it with the answer's `made_ms`. Exact in every case, but it needs schema version 6 with a migration and rollback steps, a page-store and browser-api change, and T3 review.

### D3. A New Version Starts From Your Last Answer (Owner, 12/6/2026; Open: Plan Questions 1 and 2)

The owner's answer on the plan page: pre-pick from the previous version unless something shows the new version isn't compatible with it.

- **When.** Whenever the version shown, `page.answers` or the staged work changes, the view checks the pre-fill conditions (also re-checked when an answer of this view stops pending): the page is open, you have no answer to the shown version, `changing` is off, nothing with choices is staged, no answer for this page is pending in this view (`answerPending`) and no stand-in is held, and you have a person-made answer to an earlier version of this page (the latest by `made_ms`, whatever its status). It runs at most once per page id, creation time and shown version. So the race case (v2 arrives while your v1 answer is in flight) pre-fills only after the reply has reset the form and the stand-in is gone, never before, so the reply can't wipe it. Unsent work you had (`changing` on) carries over as today and wins.
- **How.** The browser reads that earlier version's data (D3a; successful reads cached by page id, creation time and version), reads your answer back against it (`readAnswer`) and moves it to the shown version with `carryOver`, then applies the stricter note rule below (`prefill`). The result is staged work: stored, `changing` on when it has choices, Submit on, and its marks (answered version → shown version) replace the view's marks.
- **When the read comes back.** The result is applied only if every condition above still holds for the same page id, creation time and shown version; otherwise it is dropped. It never overwrites a pick you made while it was loading, a newer version, a close, or an answer to the shown version from another tab.
- **What counts as incompatible, per item.** The carry-over rule decides. A pick carries only if its item is still there with the same fingerprint (title, text and options) and still offers what you picked. A plan verdict carries only if no section, question or header changed. A draft verdict carries only if its text is unchanged, and an edited draft text only if the agent's text is the one you edited (otherwise it is offered back as an earlier edit). Notes are stricter than plain carry-over: a note carries only on an unchanged item, and the page note only when at least one pick carried. Anything that doesn't carry stays empty and is marked New or Changed; when nothing carries, the form is empty, with no pre-fill line. A plan's title is stored per page, not per version, so a title-only change doesn't clear a plan verdict; accepted.
- **What the form says.** A line above the form: "Picked from your answer to version N. Check each item before you submit." No Submitted tags: those belong to the version you answered. The staged record keeps `prefilledFrom: N` (`readStaged` keeps it when it is a number), so the line survives a reload. `stage()` and Submit's copy into `staged` drop it.
- **When nothing is pre-picked.** The earlier version was pruned (the store keeps the last 10), or its read fails: the form starts empty, with no message.
- **Once per arrival.** Clearing every pick leaves nothing stored, so a reload pre-fills again; accepted.
- **Where the earlier version comes from (owner, plan round 2):** the read-only route in D3a, so it works on every device.

### D3b. Carry-Over Semantics in the Page Contract (Owner, 12/6/2026)

The owner's answer in round 2: incompatibility "should be baked into the contract or design", with semantics that account for this behaviour, rather than left to what the browser can infer. So the page contract states what an item id means across versions, and both the pre-fill (D3) and today's carry-over of unsent work follow it.

**Decision (owner, plan round 3): item ids are the contract.**
- A question's, decision ask's or draft's `id` names the same item across versions of a page. Keeping an id says "this is the same question, and an earlier pick still answers it"; an item whose meaning changed gets a new id, even if its words didn't. An option's id counts only inside its question; plan sections have no id and match by position, and the plan verdict covers the whole plan.
- The browser keeps its content check as a safety net: same id but changed content (title, text or options) still clears the pick and marks the item Changed. Notes and draft edits keep today's rules for unsent work (the pre-fill's stricter note rule is D3's).
- **Where it is written:** both sides of the contract are spec requirements. The browser side is a new browser-ui requirement, "Item Ids Carry Meaning Across Versions". The agent side is a new claude-code-plugin requirement, "Skill States the Item-Id Contract", checked like the other skill requirements by `crates/agent-office/tests/plugin_files.rs`; the skill's Rounds line and question notes say "keep an item's id in the next round only when it still asks the same question; give it a new id when its meaning changes". No data-shape or service change. Since add-release-builds, `service install` writes the plugin at the binary's version, so `plugin.json` is left alone.

**Alternative A, not chosen: ids plus a version-level field.** The version data gains an optional `carry` field (`"answers"`, the default, or `"none"`) in every question type's shape, so an agent can declare a fresh start. Needs a page-store data-shape change (the store checks shapes), so it breaks D2's no-store-change line, plus the field in the skill.

**Alternative B, not chosen: ids plus a per-item revision.** Items gain an optional `rev` number. The same id and `rev` carry the pick even when the wording changed; a new `rev` clears it. More precise for rewording, but a data-shape change on every item type, and agents must manage revisions.

### D3a. The Earlier-Version Route

`GET /api/pages/{id}/versions/{v}` returns `{ "version": v, "data": <that version's data> }` for a version the store still keeps, behind the `browser-access` checks. A page that doesn't exist gets 404 `not_found`; a version that was pruned or never existed gets 409 `version_gone` (M1's error table); a `v` that isn't a whole number from 1 up gets 422 `invalid_data`. A new read-only store method, `version_data(id, v)` in `crates/ao-core/src/pages.rs`, reads `page_versions`; there is no schema, write path or CLI change. The route logs the route, page id and error code, never data. In the browser, `fetchVersion(id, v)` in `web/src/api.ts` calls it. The browser-api spec gains the route.

### D4. Which Answer the Form Shows

**Your answer** is the latest person-made answer of kind `answer` to the version on screen, by `made_ms`, whatever its status. The form reads it back and its picks get Submitted tags. It is **standing** while it isn't Set Aside: only a standing answer locks the form (D5) or makes work "unchanged" (D6), so a set-aside answer can be sent again as it was.

The view has a `changing` flag.
- **On:** you press Change Answer; you change anything on the form (the `stage()` path that body components call, never the view's own writes to `staged` such as a reset, carry-over or the storage event, so picks made before an answer arrives from elsewhere are never hidden behind a read-back); carry-over brings work with choices onto a new version that differs from your answer on that version (the same rule as restoring from storage); the pre-fill (D3) brings work with choices; stored staged work that differs from your standing answer is restored; this tab adopts another tab's in-flight work (the storage event's "submitted in another tab" branch); you press Submit (below).
- **Off:** a successful reply in this view; the saved-copy rule below; a new version (unless carry-over turns it back on); the page closes; another page under the same id (the id changes, the creation time changes, or the page is `not_found`).

The form shows:
1. staged work, when `changing` is on or you have no answer (clearing every pick while changing keeps the form yours, empty);
2. otherwise your answer, read back (`readAnswer`);
3. otherwise an empty form.

The body components emit changes to the work they are shown, so a first change on a read-back answer starts from its picks and turns `changing` on. **Submit** first copies the work shown into `staged` and turns `changing` on, then runs today's submit unchanged, so `clientIdFor`, the `sending` stamp, the outbox and a stale refusal's reload (which carries `staged` over) all work from `staged` as now.

**A sent copy that was saved elsewhere.** When `page.answers` changes, staged work that carries `sending` and whose built payload equals your standing answer's `data` counts as saved: storage is cleared, the work is reset and `changing` turns off. This covers another tab's answer and a tab that reloaded before its own reply (the outbox lives in memory, so that reply never comes). The storage event's clear branch resets nothing any more: this tab's own sends end in the reply handler, and work adopted from another tab ends with this rule on the next page read. So a record cleared by another tab (its answer saved, or its work edited back to your answer) never empties this tab's form or its in-flight work.

**Between the reply and the next page read.** On a successful reply, the view holds a stand-in answer `{ id: reply.id, kind: 'answer', version, data: <the payload sent>, made_by_person: true, status: 'held', made_ms: <now> }`, recorded with the page id and creation time. It counts as your answer only while the page on screen has that id, creation time and version, is dropped on the same triggers that turn `changing` off for another page under the same id, and is dropped once `page.answers` lists that id, at once if it already does when the reply arrives. So the form never flashes empty, and a newer version that arrived meanwhile isn't given it.

### D5. The Lock

`isLocked` is true when your answer is standing, `changing` is off, the page isn't closed, and the state has no `result`. While locked:
- the choices are disabled and greyed (the `closed` prop the components take today), the form carries a Read Only tag, and a line says "Submitted at h:mm." (your answer's `made_ms`) followed by "Waiting for the agent to take it." (Held) or "The agent has your answer and is working on it." (Delivering, Taken);
- Change Answer sits beside Submit; Submit is off.

Change Answer is in the page on every open options, decisions, plan or draft page that has a person-made answer on any version, whether you are changing it or a newer version arrived (a page never answered has none, and focus can't be on a button that was never there). It is active only while `isLocked`; otherwise it is marked `aria-disabled="true"` with an `aria-describedby` reason ("Available while your answer waits for the agent") and ignores clicks, never `disabled`: a focused control that becomes `disabled` loses focus, so a reply that ends the lock would drop it (the list rows already do this for a deleted page).

On a closed page your answer shows greyed with Submitted tags, and there is no Read Only tag or Change Answer: Closed already says the page is done. This is the one case where focus on Change Answer is lost, the same as for a focused choice that a close disables today.

### D6. Change Answer, Unchanged Work and Storage

Change Answer turns `changing` on with your answer copied into staged work, and moves focus to the form's first control (your press, so the "Nothing an Agent Does Moves the Screen" rule holds).

Work whose built payload equals your standing answer's `data` (sorted JSON) is unchanged: Submit is off with "Nothing changed since you submitted". Unchanged work is never in storage: the save watcher clears the stored record instead of writing it, and staged work loaded from storage (including a copy saved with `sending` by a tab that reloaded before its reply) that is unchanged is cleared and treated as nothing staged. So after a reload the lock comes back.

**On a new version,** staged work that is unchanged against your standing answer for its own version, or that still has `prefilledFrom` (a pre-fill you never touched), is dropped before carry-over, and the pre-fill from your answer (D3) applies instead, giving the same picks with the pre-fill line. Work you really changed carries over as today.

### D7. Submitted Tags

Each body component takes an optional `submitted` form state. A question option, decision choice, plan verdict or draft verdict that equals the submitted one shows a `Submitted` tag (neutral success tone, the same tag shape as Recommended). Other text and notes show no tag; their boxes hold the sent text. The tag stays on the submitted pick while you change your answer, so you can see what you are changing from.

### D8. Answer Summaries

`answerLines(type, data, answerData)` gives one line per item, using the names in the version on screen:
- options, plan and draft questions: `<question title>: <option name>`, or `<question title>: Other, "<text>"`;
- decisions: `<ask name>: <choice>`, with ` · <note>` when there is one;
- plan: `Verdict: Approve Plan` or `Verdict: Request Changes`;
- draft: `<draft name>: Approve` (`, edited` when edited), `Change` with its note, or `Skip`;
- the page note last: `Note: <text>`.
An id the version on screen doesn't have (an older version's item) shows as the id. Each line is cut to 200 characters with an ellipsis. Lines are plain text, never Markdown.

### D9. Docs

`DESIGN.md` adds the read-only form state, Change Answer's unavailable state, the pre-fill line and the Submitted tag under Components (Pills and Badges, Banners). The README's page notes describe what stays on the page after Submit.

## Global Constraints

- Answers, staged work and state are drawn as text, never markup (browser-ui "Agent Text Is Never Markup").
- Nothing an agent does moves the screen or focus; only Change Answer (your press) moves focus.
- Staged storage keeps its key `ao:staged:<page id>` and record shape, plus one optional field, `prefilledFrom` (D3); otherwise only what is written changes (D6). A record without it loads as before.
- The 32 KiB answer limit and every check in `buildAnswer` are unchanged.
- Light and dark, keyboard reachable, axe clean (browser-ui "Accessibility Check").
- Clean room: no It source, binary or repository.

## Interfaces per Task Group

| Group | Consumes | Produces |
|---|---|---|
| 1 Earlier-version route | `page_versions`, `browser_api.rs` routing and error table | `GET /api/pages/{id}/versions/{v}` → `{version, data}`; `version_data(id, v)` in `ao-core`; `fetchVersion(id, v): Promise<{ version: number; data: PageData }>` in `web/src/api.ts` |
| 2 Reading an answer back | `PageData`, `Staged`, `buildAnswer`, `fingerprints`, `carryOver`, `AnswerView` | in `web/src/answer/submitted.ts`: `yourAnswer(answers, version): AnswerView \| undefined`, `earlierAnswer(answers, version): AnswerView \| undefined`, `prefill(type, fromData, answer, toData, toVersion, title, created): Carried \| undefined`, `readAnswer(type, data, answerData, version, title, created): Staged \| undefined`, `sameAsAnswer(type, data, work, answerData): boolean`, `answerLines(type, data, answerData): string[]`, `isLocked({ answer, changing, closed, state }): boolean` |
| 3 The form after Submit | groups 1–2; `PageView.vue` staging and reply flow | the lock, Change Answer, Submit reason, Submitted tags, storage rule, the new-version pre-fill |
| 4 Answer summaries | `answerLines` | `AnswerList.vue` props `type: PageType`, `data: PageData \| undefined`, and its lines |
| 5 Docs and acceptance | groups 3–4 | `DESIGN.md`, README, roadmap; validation |

## Review Focus

- `PageView.vue` staging watchers: the new source of shown work must not break carry-over, stale reload, the race banner, "Submitted in another tab", or delete handling.
- The storage rule: an unchanged copy is never stored, a changed one always is, and a closed or deleted page still clears storage.
- The lock never strands the form: Set Aside, a result, a close, a new version and Change Answer each end it, and a reload mid-send restores it.
- The `changing` flag, the saved-copy rule and the stand-in answer: no path shows an empty form after a successful Submit, pre-picks a new version other than by D3, stores unchanged work, or hides another tab's in-flight work behind a read-back.
- Read-back fidelity for every type, including Other, notes, partial decisions and edited drafts.
- The pre-fill: only compatible items carry, unsent work wins, a pruned or failed read leaves the form empty, and it never runs on a version you answered.
- The route: behind the browser checks, read-only, logs no data.

## Risks / Trade-offs

- [D3 pre-fill] A picked-for-you form makes it easy to resend old picks without looking. Mitigation: owner's choice; the pre-fill line and New or Changed marks show what to check.

- [D2 limitation] A resubmit on a version with a result isn't locked. Mitigation: documented; agents close or publish next rounds.
- [Payload drift] If the answer payload shape changes, `readAnswer` must follow. Mitigation: unit tests round-trip `buildAnswer` → `readAnswer` → `buildAnswer` for every type.
- [Old answers] Malformed or foreign `data` (an agent-made answer) is ignored: the form falls back to empty, the row shows no summary.

## Assumptions

- The owner is the only person answering, so every person-made answer is "yours".
- `page.answers` is re-read on answer and state events, as the "Answer Status on the Page" requirement already needs.

## Baseline

`main` at 5ee3acd: `pnpm --dir web test` 171 passed, `pnpm --dir web e2e` 147 passed.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Fresh plan reviewer | 4: a reload mid-send left an unchanged copy stored and no lock; Change Answer's copy carried onto a new version; a set-aside answer couldn't be resent unchanged; the in-memory answer between reply and read had no shape. 7 minor | D4 rewritten (your answer and your live answer, a `changing` flag, Submit builds from the work shown, the stand-in answer); D5 keeps Change Answer in the page; D6 clears unchanged work on save and load and drops it before carry-over; D8 covers draft questions; interfaces named; tests added |
| 2 | Fresh plan reviewer (confirmation) | 3: the `changing` flag ignored another tab's in-flight work (shown under a read-back, then lost to Change Answer, or an empty form after that tab's answer saved); a `disabled` Change Answer drops focus; Submit from a read-back left `staged` empty for the client id and a stale reload. 6 minor | D4: one "your answer", standing unless Set Aside; `changing` on/off lists cover the storage event, Submit and another page under the same id; Submit copies the work shown into `staged` first; stand-in gains `kind`. D5: `aria-disabled` Change Answer, close named as the exception. Spec and tests added for the other-tab case and a stale resend; 4.4 marked manual |
| 3 | Fresh plan reviewer (confirmation) | 1: Change Answer left the page (dropping focus) on a new version or when another tab's work was adopted. 4 minor | D5: Change Answer on every open answerable page, active only while locked; D4: any staged change turns `changing` on, a saved-copy rule clears sent work once its answer is listed, the stand-in is tied to its page id and creation time; MODIFIED "Staged Choices Kept Until Sent" |
| 4 | Fresh plan reviewer (confirmation) | 1: a storage record cleared by another tab (its work edited back to your answer) still reset this tab's own in-flight work. 4 minor. Reviewer: no further material findings once it is fixed | D4: the storage event's clear branch resets nothing; `changing` on only through `stage()` and differing carry-over; D5: Change Answer only once the page has an answer, with an unavailable reason; tests named for the stand-in version check and the standing-answer storage clause |
| 5 | Owner, plan page round 1 | Unlock from what the page shows; new version: pre-pick from the previous version unless incompatible (Other, a redraft) | D3 rewritten with a per-item compatibility rule and the earlier-version route (D3a); two new plan questions; groups renumbered with a route group |
| 6 | Fresh plan reviewer (round 5, on the redraft) | 3: a late pre-fill read could overwrite your picks; the race case never pre-filled; notes carried on changed items. 5 minor | D3: conditions re-checked on every change, once per page, creation time and version, a late read applied only if they still hold; notes carry only on unchanged items; marks replace; `prefilledFrom` keeps the line; D3a: store read, status codes, path fixed |
| 7 | Fresh plan reviewer (confirmation of round 5) | 2: the reply could wipe the race-case pre-fill; an untouched pre-fill fell back to loose carry-over on the next version. 3 minor. Reviewer: no further material findings once fixed | D3: no pending answer or stand-in before a pre-fill; stand-in dropped at once if already listed; successful reads cached; `prefilledFrom` kept by `readStaged`, dropped by `stage()` and Submit; D6: an untouched pre-fill is dropped before carry-over |
| 8 | Owner, plan page round 2 | Route chosen for the earlier version; incompatibility (Other): bake the semantics into the contract | D3 records the route; new D3b makes item ids the carry-over contract (spec requirement and skill text), with two data-shape alternatives on the page |
| 9 | Fresh plan reviewer (D3b delta) | 2: plan sections have no id; "start empty" overstated what carries for unsent work. 4 minor | D3b and the requirement name ids for questions, asks and drafts only, sections by position, picks cleared on changed items; the agent side becomes a claude-code-plugin requirement with a plugin_files test; tasks moved; proposal updated |
| 10 | Owner, plan page round 3 | Approved; contract: item ids (recommended) | D3b recorded as decided; alternatives marked not chosen |
| 11 | Drift check after merging main (add-release-builds) | None: the plugin now installs at the binary's version | The `plugin.json` bump is dropped from D3b, the proposal and task 5.1 |
| 12 | Branch review, T2 (4 reviewers; no verifier: no Important findings) | 0 material; 13 minor (5 raised by two or more reviewers) | 12 fixed: set-aside resend gets a new id, one summary line per item, a stronger late pre-fill test, an untouched pre-fill gives way to an answer from elsewhere, storage cleared only by its owner, a late reply keeps Change Answer, the earlier version cached before a drop, skill wording, and doc fixes. 1 accepted: answer rows for earlier versions stay named from the version on screen (D8 as written) |
| 13 | Fresh reviewer (confirmation of round 12) | None. 1 minor (this row's wording, fixed) | Accepted gap: a used-up copy is judged by payload, so an identical resend under a new id can be cleared by a reload or another tab mid-send (worst case one duplicate answer); closing it fully needs client ids in listed answers |

## Hands-On Check

Run 12/6/2026 on release v0.1.0-pre.415 (built from main at be00779, installed with the owner's yes), in the in-app browser on a two-question options test page, deleted afterwards. What was seen:

- **Submit:** the picks and the note stayed, each pick tagged Submitted; the form was read only with "Waiting for the agent to take it."; the answer row listed Database, Cloud and the note.
- **Reload:** the answer came back read only with "The agent has your answer and is working on it.", the choices disabled, Submit off, and nothing staged in local storage.
- **Agent status:** a `status` patch kept the form locked.
- **Change Answer:** the form unlocked with the picks still chosen, focus on the first choice, and Submit off with "Nothing changed since you submitted"; nothing was stored.
- **Agent result:** after a reload re-locked the form, a `result` patch unlocked it live, with the picks and Submitted tags kept and Change Answer unavailable.
- **Next round:** version 2 changed the Cloud options. It showed MySQL picked, Cloud empty and marked Changed, the note carried, the pre-fill line naming version 1, no Submitted tags, and Submit on. Submitting it locked the form again.
- **Close:** a `result` with `closed: true` left both answers' picks greyed with Submitted tags, no Read Only tag or Change Answer, and the message box usable.
