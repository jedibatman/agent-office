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

**Non-Goals**
- No service, API, schema or CLI change (D2).
- No change to messages, comments or reports.
- No change to the agent-office skill: it already tells agents to reply with `result` and `closed`, which is what unlocks the form.
- Answers made by agents (`made_by_person: false`) are not shown on the form; they keep their row in the list.

## Decisions

### D1. Owner Choices (12/6/2026)

On the decision page, from sketches A–D:
- **Display:** your picks stay on the form with Submitted tags, are summarised in each answer row, and the form is read-only while the agent works ("C with a read-only state").
- **Unlock:** when the agent replies (a result, a close or a new version), or when you press Change Answer.
- **Resubmit:** Submit stays off until you change something.

### D2. Telling That the Agent Replied, Without a Schema Change (Open: Plan Question 1)

The lock ends when the page's state holds a `result` or `closed: true`, when a newer version is shown, or when the answer is set aside. The UI judges this from the state it already receives; the service records no time for a `result`.
- **Limitation:** a second answer on a version that already has a `result` (you pressed Change Answer after the agent replied, and submitted again) is not locked, since the old `result` still counts as a reply. Agents close a page or publish the next round once they act, so this is rare.
- **Alternative (not recommended, offered on the plan page):** the service stamps `replied_ms` on a page when a state patch adds or changes `result` or sets `closed`, and the lock compares it with the answer's `made_ms`. Exact in every case, but it needs schema version 6 with a migration and rollback steps, a page-store and browser-api change, and T3 review.

### D3. A New Version Starts Empty (Open: Plan Question 2)

Your answer belongs to the version it was made on. When the agent publishes a new version, the form shows that version empty, as today, and your earlier answer stays listed, with its summary, under Answers and Messages. Staged work you hadn't sent still carries over by the existing rule.
- **Alternative offered:** carry your last answer's picks onto unchanged items of the new version as staged work, by the existing carry-over rule. Quicker to answer a follow-up round, but a picked-for-you form makes it easy to resend old picks without looking.

### D4. Which Answer the Form Shows

**Your answer** is the latest person-made answer of kind `answer` to the version on screen, by `made_ms`, whatever its status. The form reads it back and its picks get Submitted tags. It is **standing** while it isn't Set Aside: only a standing answer locks the form (D5) or makes work "unchanged" (D6), so a set-aside answer can be sent again as it was.

The view has a `changing` flag.
- **On:** you press Change Answer; you change anything on the form (the `stage()` path that body components call, never the view's own writes to `staged` such as a reset, carry-over or the storage event, so picks made before an answer arrives from elsewhere are never hidden behind a read-back); carry-over brings work with choices onto a new version that differs from your answer on that version (the same rule as restoring from storage); stored staged work that differs from your standing answer is restored; this tab adopts another tab's in-flight work (the storage event's "submitted in another tab" branch); you press Submit (below).
- **Off:** a successful reply in this view; the saved-copy rule below; a new version (unless carry-over turns it back on); the page closes; another page under the same id (the id changes, the creation time changes, or the page is `not_found`).

The form shows:
1. staged work, when `changing` is on or you have no answer (clearing every pick while changing keeps the form yours, empty);
2. otherwise your answer, read back (`readAnswer`);
3. otherwise an empty form.

The body components emit changes to the work they are shown, so a first change on a read-back answer starts from its picks and turns `changing` on. **Submit** first copies the work shown into `staged` and turns `changing` on, then runs today's submit unchanged, so `clientIdFor`, the `sending` stamp, the outbox and a stale refusal's reload (which carries `staged` over) all work from `staged` as now.

**A sent copy that was saved elsewhere.** When `page.answers` changes, staged work that carries `sending` and whose built payload equals your standing answer's `data` counts as saved: storage is cleared, the work is reset and `changing` turns off. This covers another tab's answer and a tab that reloaded before its own reply (the outbox lives in memory, so that reply never comes). The storage event's clear branch resets nothing any more: this tab's own sends end in the reply handler, and work adopted from another tab ends with this rule on the next page read. So a record cleared by another tab (its answer saved, or its work edited back to your answer) never empties this tab's form or its in-flight work.

**Between the reply and the next page read.** On a successful reply, the view holds a stand-in answer `{ id: reply.id, kind: 'answer', version, data: <the payload sent>, made_by_person: true, status: 'held', made_ms: <now> }`, recorded with the page id and creation time. It counts as your answer only while the page on screen has that id, creation time and version, is dropped on the same triggers that turn `changing` off for another page under the same id, and is dropped once `page.answers` lists that id. So the form never flashes empty, and a newer version that arrived meanwhile isn't given it.

### D5. The Lock

`isLocked` is true when your answer is standing, `changing` is off, the page isn't closed, and the state has no `result`. While locked:
- the choices are disabled and greyed (the `closed` prop the components take today), the form carries a Read Only tag, and a line says "Submitted at h:mm." (your answer's `made_ms`) followed by "Waiting for the agent to take it." (Held) or "The agent has your answer and is working on it." (Delivering, Taken);
- Change Answer sits beside Submit; Submit is off.

Change Answer is in the page on every open options, decisions, plan or draft page that has a person-made answer on any version, whether you are changing it or a newer version arrived (a page never answered has none, and focus can't be on a button that was never there). It is active only while `isLocked`; otherwise it is marked `aria-disabled="true"` with an `aria-describedby` reason ("Available while your answer waits for the agent") and ignores clicks, never `disabled`: a focused control that becomes `disabled` loses focus, so a reply that ends the lock would drop it (the list rows already do this for a deleted page).

On a closed page your answer shows greyed with Submitted tags, and there is no Read Only tag or Change Answer: Closed already says the page is done. This is the one case where focus on Change Answer is lost, the same as for a focused choice that a close disables today.

### D6. Change Answer, Unchanged Work and Storage

Change Answer turns `changing` on with your answer copied into staged work, and moves focus to the form's first control (your press, so the "Nothing an Agent Does Moves the Screen" rule holds).

Work whose built payload equals your standing answer's `data` (sorted JSON) is unchanged: Submit is off with "Nothing changed since you submitted". Unchanged work is never in storage: the save watcher clears the stored record instead of writing it, and staged work loaded from storage (including a copy saved with `sending` by a tab that reloaded before its reply) that is unchanged is cleared and treated as nothing staged. So after a reload the lock comes back.

**On a new version,** staged work that is unchanged against your standing answer for its own version is dropped before carry-over, so pressing Change Answer never pre-picks the next version (D3). Work you really changed carries over as today.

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

`DESIGN.md` adds the read-only form state, Change Answer's unavailable state and the Submitted tag under Components (Pills and Badges, Banners). The README's page notes describe what stays on the page after Submit.

## Global Constraints

- Answers, staged work and state are drawn as text, never markup (browser-ui "Agent Text Is Never Markup").
- Nothing an agent does moves the screen or focus; only Change Answer (your press) moves focus.
- Staged storage keeps its key `ao:staged:<page id>` and record shape; only what is written changes (D6).
- The 32 KiB answer limit and every check in `buildAnswer` are unchanged.
- Light and dark, keyboard reachable, axe clean (browser-ui "Accessibility Check").
- Clean room: no It source, binary or repository.

## Interfaces per Task Group

| Group | Consumes | Produces |
|---|---|---|
| 1 Reading an answer back | `PageData`, `Staged`, `buildAnswer`, `fingerprints`, `AnswerView` | in `web/src/answer/submitted.ts`: `yourAnswer(answers, version): AnswerView \| undefined`, `readAnswer(type, data, answerData, version, title, created): Staged \| undefined`, `sameAsAnswer(type, data, work, answerData): boolean`, `answerLines(type, data, answerData): string[]`, `isLocked({ answer, changing, closed, state }): boolean` |
| 2 The form after Submit | group 1; `PageView.vue` staging and reply flow | the lock, Change Answer, Submit reason, Submitted tags, storage rule |
| 3 Answer summaries | `answerLines` | `AnswerList.vue` props `type: PageType`, `data: PageData \| undefined`, and its lines |
| 4 Docs and acceptance | groups 2–3 | `DESIGN.md`, README, roadmap; validation |

## Review Focus

- `PageView.vue` staging watchers: the new source of shown work must not break carry-over, stale reload, the race banner, "Submitted in another tab", or delete handling.
- The storage rule: an unchanged copy is never stored, a changed one always is, and a closed or deleted page still clears storage.
- The lock never strands the form: Set Aside, a result, a close, a new version and Change Answer each end it, and a reload mid-send restores it.
- The `changing` flag, the saved-copy rule and the stand-in answer: no path shows an empty form after a successful Submit, pre-picks a new version, stores unchanged work, or hides another tab's in-flight work behind a read-back.
- Read-back fidelity for every type, including Other, notes, partial decisions and edited drafts.

## Risks / Trade-offs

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

## Hands-On Check

Recorded here after the reinstall (task 4.4).
