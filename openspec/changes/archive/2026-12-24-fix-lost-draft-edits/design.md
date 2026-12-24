## Context

`carryOver` (`web/src/answer/carry.ts`) moves unsent work to a new version. An edit whose agent text changed goes to `earlierEdits`, one text per draft, which `PageView.vue` holds in a ref and `Draft.vue` offers under the draft. The ref loses text in four places, each shown by a browser test that fails on `main` at `df53d6be`:

| Where | What It Does |
|---|---|
| `moveToVersion` | Merges by draft key, so a second edit replaces the first |
| First draw of a page | Starts with an empty ref: nothing was stored |
| `tryPrefill` | Assigns the pre-fill's earlier edits over the ones held |
| `restore` in `Draft.vue` | Stages the old edit over the one being typed |

## Goals / Non-Goals

**Goals:** text you typed into a draft and that a new version, a pre-fill, a reload or Restore moves out of the box stays on offer until you submit, or the page is closed or gone.

**Non-Goals:**

- A history of a draft's rounds or a diff between them (the owner's idea of 12/24/2026, its own change if wanted).
- Agents reading back earlier rounds (likewise).
- An unsent edit to a draft that a new version removes or makes fixed. It is dropped by an existing rule (`drops_edit_when_draft_becomes_non_editable`), which this change leaves alone.
- Syncing earlier edits live between tabs.

## Decisions

- **D1 (owner, 12/24/2026): a tab on the draft.** With earlier edits, the card has two tabs, Draft and Earlier Edits. The second lists them by version, each opened on its own to read or restore. The owner wanted something like a wiki's history that takes little room. Passed over: stacked boxes under the draft, a button that opens the list under it, and a window over the page.
- **D2 (owner, 12/24/2026): kept until you submit,** or the page is closed or deleted, like other unsent work. No Discard button.
- **D3 (owner, 12/24/2026): Restore swaps.** The restored edit leaves the list, and what was typed in its place joins it.
- **D4: their own storage record,** `ao:earlier:<page id>`, holding the page's creation time and the edits by draft key. Putting them in the staged record was passed over: that record is replaced or cleared in many places (a pre-fill, work that equals your answer, a version with nothing carried), and each would have to remember to spare them. In a record of their own they go only where the code says so.
- **D5: storage is changed by adding and taking out edits, never by writing a view's whole list.** Two tabs on one page each hold their own list, so writing one whole would drop what the other set aside.
- **D6: the verdict is on the Draft tab.** The picture the owner chose from still showed the verdict under the list. A new version leaves the open tab alone, so there you could approve a rewritten text you hadn't seen, which Changed Draft Text Is Never Approved Unseen rules out. The counter, Reset and the note go with it.
- **D7: the list is newest version first, and each line has the edit's first words.** Two edits can be to one version, after a swap or a pre-fill, and only the words tell them apart.
- **D8: a Submit marks the edits on offer with its client id, and they go once that answer is saved.** The mark is on each edit, here and in the stored record. A page read that lists the answer, or its reply, takes out the edits marked with it. So it needs no knowledge of which tab sent, whether that tab reloaded, or which version it has drawn since, and an edit another tab set aside carries no mark and stays. The form is read-only while an answer is on its way, so the one edit that can be set aside meanwhile is the one you sent; it stays listed, as the pre-fill would list it anyway. Passed over: working out from the staged work and the outbox what a saved answer had on offer. The branch review found two orders of events that got it wrong.
- **D9: the same text is kept once per draft, on the newest version it was on.** A pre-fill offers the edit in your last answer again on every version, so without this it would pile up. An emptied box holds no text and is not kept.

## Interfaces

`web/src/answer/earlier.ts`:

```ts
export interface EarlierEdit { version: number; text: string; sent?: string }   // version: the one the edit was last on; sent: D8
export type EarlierEdits = Record<string, EarlierEdit[]>          // by draft key, newest version first
export function withEdits(held: EarlierEdits, added: EarlierEdits): EarlierEdits      // D9
export function withoutEdits(held: EarlierEdits, gone: EarlierEdits): EarlierEdits    // by key and text
export function withSent(held: EarlierEdits, offered: EarlierEdits, clientId: string): EarlierEdits   // D8
export function withoutSent(held: EarlierEdits, clientIds: string[]): EarlierEdits                   // D8
export const earlierKey: (pageId: string) => string
export function loadEarlier(pageId: string, created: number): EarlierEdits
export function keepEarlier(pageId: string, created: number, added: EarlierEdits): void
export function dropEarlier(pageId: string, created: number, gone: EarlierEdits): void
export function markSent(pageId: string, created: number, offered: EarlierEdits, clientId: string): void
export function dropSent(pageId: string, clientIds: string[]): void
export function clearEarlier(pageId: string): void
```

A view of an older page never writes over the record of a newer one under the same id. `Carried.earlierEdits` becomes `EarlierEdits`; `Draft.vue` takes `earlierEdits?: EarlierEdits` and emits `restored: [key: string, edit: EarlierEdit, typed: string | undefined]`.

## Risks / Trade-offs

- **Storage full or off:** earlier edits then last until a reload, as staged work does.
- **Two tabs:** an edit set aside in one shows in the other after a reload, and one that a Submit took out in one stays listed in the other until then.
- **A page's creation time going backwards,** after the database is put back from a copy, say, under a page deleted and published again: new earlier edits for that id last until a reload, since the stored record looks newer.
- **A page closed while you type** still drops your unsent work and earlier edits, as today.

## Review Record

| Round | Reviewer | Material Findings | Outcome |
|---|---|---|---|
| Plan | Fresh reviewer over the plan commit | 4: a reload mid-send with a newer version kept the edits; the drop of edits whose draft a version lacks wasn't named; a rewritten text could be approved behind the list; focus wasn't specified | All four taken into the spec and design (D6, D8), with tests. Of the minor ones: first words on each line (D7), delete tests, two-tab risk, fixed drafts, attribution of D1, a roadmap row |
| Branch 1 | Fresh reviewer (T1) over `f78a5ffd` | 3: a Submit in one tab took out another tab's edits; a reload after the new version was drawn kept edits a Submit had used; a late reply for a deleted page wiped the record of the new page under its id | All fixed by the marks (D8, rewritten) and by never writing over a newer page's record, each with a test that failed first. Of the minor ones: "last on" and Restore's wording in the docs, tab keys left alone with a modifier, a test that Restore is off on a read-only form |
| Branch 2 | The same reviewer over `f78a5ffd..8345ce0b` | None: "No further material findings" | Both minor ones taken: a text set aside again takes its newer version (D9), and the creation-time risk is named |

## Validation Record

Run on 12/24/2026, on this branch over `main` at `2e0cb7f3`.

| Check | Result |
|---|---|
| Four new browser tests on the code before the fix (`df53d6be`) | All four failed, one per place in Context |
| `pnpm --dir web typecheck` | No errors |
| `pnpm --dir web test` | 519 passed |
| `pnpm --dir web build`, `cargo build` | Built |
| `cargo test`, before those fixes, which touch no Rust | All passed |
| `pnpm --dir web e2e`, as eight shards side by side, after the branch review's fixes | 514 passed |
| `swift test --package-path macos/notifier`, `sh scripts/release/test.sh`, `sh scripts/release/notices.sh --check`, `sh scripts/docs/test.sh` | All passed |
| `pnpm --dir web design:lint` | No errors |
| `sh scripts/docs/check-links.sh` | No broken links |
| `openspec validate --all --strict` | All passed |
| The tab by eye, at 900 px in light and 340 px in dark | As the picked mock-up, but for the verdict (D6) |
