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
- **D3. The type is stored on each version and each answer.** `page_versions.type` and `answers.page_type`, both `TEXT NOT NULL DEFAULT ''`, filled from `pages.type` by migration `0012`, which is right for every existing row because no page has ever changed type. Answers need their own copy because they outlive their version, which goes after 10 newer ones. `pages.type` stays as the current version's type, since the list and Waiting on You read it, and one `UPDATE` in `publish` sets it with `current_version`. Passed over: working the type out from the data's shape, which goes wrong silently when a shape gains a field; and a `CHECK` on the new columns, which would mean a table rebuild for the next new type. An empty type is never written, and reading one fails.
- **D4. A type change empties the live state,** in the publish transaction, and raises the revision if there was any. The round keys go on every new version already; what else could be left (`updated`, `charts`) belongs to the old type. Emptying it leaves nothing to list or forget.
- **D5. The refusal is `type_change_refused`, 409,** with one of two fixed sentences that name the page's type and what to do, and no page data:

  > Checks and work: this page's type is `<type>`, and checks and work pages can't change type, nor can another page become one: their rows are live state, which a change would erase. Publish under a new id

  > Another session's page: this page's type is `<type>` and another session owns it. Only the owner can change its type. If you meant a page of your own, use another id. If you mean to take this one over, publish it as `<type>` first, then change its type

  It is checked after `create_only` and before the open-run rule, where the check is today. When both apply, the first sentence is given.
- **D6. `publish` prints `changed_type_from`,** the page's previous type or `null`, beside `took_over_from`. An owning session that reuses its own id by mistake was refused before; now it is told.
- **D7. Staged work records its type** in a new `type` field beside its fingerprints, not in them: a fingerprint that changed would drop every unsent pick at the update. Work stored without one is taken as the type of the page it is loaded for, and is given it on load, as `created` is, so comparing it with work held here doesn't differ over a missing field.
- **D8. Work of another type is taken apart, never carried (owner, 12/31/2026: Start Empty, Keep Your Words).** When the page shown has another type than the work held or stored, the form starts empty, with no marks and no pre-fill, and the typed text in that work is kept (D9). Work that is just your sent answer, or a pre-fill you never touched, keeps nothing, as for a new version today.
- **D9. Kept text lives with the earlier edits.** It is a kind of `EarlierEdit` in the same record (`web/src/answer/earlier.ts`, `ao:earlier:<page id>`) under a key starting `t:` followed by its label, so every rule for how long it lasts, across tabs, reloads, sends, closes and deletes, is the one already written and tested. What counts as typed: notes, Other text, draft edits, a blocks page's text, number and date inputs, and row notes. Picks don't. Earlier edits of drafts are moved under `t:` keys too, since the drafts they belong to are gone. Text in work that was on its way is marked `sent` with that send's client id, so it goes if the answer turns out to have been saved, and stays if it was refused.
- **D10. Labels come from the old version's data:** the version just shown, else a read of it (`/versions/{v}`), else none. Without data, the labels are the plain "Page note", "Note", "Other text", "Edited draft" and "Answer", and any text value is kept, an option id included: showing one too many is better than losing words. The new page is shown, with Submit off, while that read runs, with the wait `finishRestore` already has.
- **D11. Kept text is a panel above the form,** `KeptText.vue`, headed "What You Had Typed", with each text under its label and version, a Copy button on each, and Dismiss for all. It shows on reports too, which have no Submit to clear it. Its placement is the owner's to pick on the plan page (Q1).
- **D12. An open tab says so and holds Submit.** When this view has drawn the page as one type and then draws it as another, a line says "The agent changed this page from <old> to <new>.", with a Got It button. Submit is off, with the reason beside it, until you press Got It or change anything on the form; either also takes the line away. A page opened fresh, or reloaded, has no line: you are looking at the page for the first time. It is held in memory only.
- **D13. A Submit refused because the page changed type first** says "Your answer wasn't saved: the page changed to another type first. Anything you typed is kept above.", in place of the words that ask you to review marked changes.
- **D14. Earlier answers are drawn by their own type,** with names from their own version's data while the service still keeps it, else ids, as for an item that has gone. Only answers of another type than the page's cost a read, once each version.
- **D15. A report's comments need its body.** The report's root is let go of when the page stops being a report, so its comments are listed as Outdated by the existing rule. A half-written comment stays open as it does on any new version, and can still be sent, since it is checked against the version it names.

## Global Constraints

- Migration number 12, checked again against `origin/main` before the merge (AGENTS.md, Migration Numbers).
- No migration rebuilds a table; no `CHECK` on the new columns.
- Fingerprints of existing pages don't change (`separate-yes-no-from-choices` depends on it too).
- `take`, the hook lines and the socket's answer shapes don't change.
- Agent text and your kept text are drawn as text, never as HTML. No `localStorage` key is added.
- Nothing an agent does moves focus, scrolls or opens anything.

## Interfaces

- **Group 1 produces:** `Error::TypeChangeRefused { current: PageType, why: TypeChangeRefusal }` with `TypeChangeRefusal::{LiveRows, NotOwner}`; `Published.changed_type_from: Option<PageType>`; `AnswerView.page_type: PageType`; `Store::version_data(&PageId, u32) -> Result<(PageType, Value), Error>`.
- **Group 2 consumes** those and produces the wire: `GET /api/pages/{id}/versions/{v}` gives `{version, page_type, data}`; each of a page read's `answers` has `page_type`; `publish` prints `changed_type_from`.
- **Group 3 consumes** the wire and produces `Staged.type?: PageType`; `fresh(type, data, version, title?, created?)`; `web/src/answer/keptText.ts` with `keptText(work: Staged, data: PageData | undefined, earlier: EarlierEdits): EarlierEdits` (keys `t:<label>`) and `keptEntries(edits: EarlierEdits): { label: string; edit: EarlierEdit }[]`; `web/src/answer/versions.ts` with `createVersionReads(): { read(page, version): Promise<{ type: PageType; data: PageData } | undefined> }`, which replaces the `earlierData` map.
- **Group 4 consumes** `keptEntries` and produces `KeptText.vue` (`entries` in, `dismiss` out) and the notice.

## Boundary Contract: `Store::publish`

- **Takes** what it takes today. **Gives** `Published` with `changed_type_from`.
- **Refuses** a changed type when either type is checks or work, or when the caller isn't the owner; a refusal writes nothing.
- **In one transaction:** the version row with its type, `pages.type` with `current_version`, the emptied state, and the event. No reader can see a type and data that don't belong together.
- **Delta:** today every changed type is `InvalidData{path:"type"}`.

## Rule Mistakes Out

1. **Mistakes made impossible, and what catches the rest.** Emptying the state (D4) means no field can be left that the new type refuses. Reading a version's type from its own row means no reader can pair old data with a new type. `version_data` returns the two together, so a caller can't take one and forget the other, and `fresh` takes the type first, so the compiler finds every place that makes staged work. What a later change could still miss is a new kind of typed input that `keptText` doesn't know: it switches over the input types with an exhaustive `never`, so a new one fails the typecheck.
2. **Is the code it copies worth copying?** The kept text copies nothing: it uses the earlier-edits record as it is. The migration follows `0005`, which adds and fills columns in place.
3. **What takes judgment to use safely?** Whether to change type at all is the agent's judgment, and the owner's picks go when it does. The skill says when, and `changed_type_from` shows a change that wasn't meant.

## Review Focus

- That no pick, verdict or note can be sent on a type it wasn't made on, across reloads, tabs, a refused Submit and a pre-fill.
- That typed text survives every one of those too.
- That a page read never pairs one version's data with another's type.
- That Submit can't be pressed on a page that changed under the pointer.
- That a database with pages, versions and answers from schema 11 comes through the migration whole.

## Order With Other Changes

- **After `separate-yes-no-from-choices`,** being built now: it changes `shapes.rs`, `pages.rs`, `error.rs`, `agent_api.rs`, `web/src/answer/`, `SKILL.md` and the `page-store` spec. This branch takes `main` in once it has merged, before group 1.
- **Beside `reload-after-update`:** both edit `PageView.vue`. Whichever is second merges the other. Tabs loaded before this change don't know how to change type and can fail on a switch; that change reloads them.
- **Beside `follow-owner-on-page-rule`:** a line of `SKILL.md` only.

## Limits

- **An old tab.** A tab still running the web app from before this change may show errors when a page switches type, until it is reloaded. Nothing wrong can be submitted from it: the service refuses an answer whose version isn't current.
- **Work stored before the update** has no type. If its page changes type between the update and the tab's next load, that work is taken as the new type's, and the carry-over rule of today applies to it once.
- **Kept text shows no picks,** so you pick again from memory. The owner chose this.
- **An agent can change type needlessly,** and each time costs the owner their unsent picks. Only the skill speaks to that.

## Migration Plan

`0012` runs in the ordinary migration transaction when the service starts: two `ADD COLUMN`s and two `UPDATE`s. If it fails, nothing is changed and the service doesn't start. There is no downgrade: an older build refuses schema 12, as for every schema change, so the way back is a newer build. The release notes say so.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Design, 12/31/2026 | Fresh, against the code, before the owner's picks | Five: the open tab throws on most switches; one click can submit an unseen page; leftover state blocks later patches; comments on the older version are refused; earlier answers go blank, and a type on versions alone doesn't cover pruned ones | D3, D4, D8, D12 and D14 |
