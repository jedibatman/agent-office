// What you had typed on a page that has since become another type: listed to
// copy, never sent (change-page-type D9, D10). It lives with the earlier
// edits, in the same record, under a key that is `t:` (or `u:`, with no name to
// go by) and its label, so all that decides how long an earlier edit lasts
// decides it here too.

import { rowName } from '../blocks/context'
import { blockInputs } from '../blocks/values'
import type { BlockInput, BlockValue } from '../pages/shapes'
import { PAGE, askKey, draftKey, inputKey, questionKey } from '../pages/stage'
import { type EarlierEdit, type EarlierEdits, withEdits } from './earlier'
import type { PageData, Staged } from './types'

/** Before a kept text's label in its key. An earlier edit of a draft has `d:`. */
const KEPT = 't:'
/** The same for a plain label, so an item that is itself called "Note" isn't taken for one. */
const UNNAMED = 'u:'
const DRAFT = draftKey('')

const PAGE_NOTE = `${KEPT}Page note`
/** The keys of texts whose version can't be read. A page note needs no more than its own. */
const PLAIN = {
  note: `${UNNAMED}Note`,
  other: `${UNNAMED}Other text`,
  draft: `${UNNAMED}Edited draft`,
  answer: `${UNNAMED}Answer`,
}

/** What each item you can type on is called, by its key. */
function namesIn(data: PageData | undefined): Map<string, string> {
  const names = new Map<string, string>()
  if (!data) return names
  if ('questions' in data) for (const q of data.questions) names.set(questionKey(q.id), q.title)
  if ('asks' in data) for (const a of data.asks) names.set(askKey(a.id), a.name)
  if ('drafts' in data) for (const d of data.drafts) names.set(draftKey(d.id), d.name)
  if ('blocks' in data) for (const i of blockInputs(data.blocks)) names.set(inputKey(i.id), i.label)
  return names
}

type Typed = [key: string, text: string]

const noteKey = (name: string | undefined) => (name === undefined ? PLAIN.note : `${KEPT}Note on ${name}`)
const editKey = (name: string | undefined) => (name === undefined ? PLAIN.draft : `${KEPT}Your edit of ${name}`)

/** The notes in a `rows` value, each named by `nameOf` its row. */
function rowNotes(value: BlockValue, nameOf: (row: string) => string | undefined): Typed[] {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) return []
  return Object.entries(value).map(([row, pick]) => [noteKey(nameOf(row)), pick.note ?? ''])
}

/** What you typed in `input`, whose value is `value`: a pick is none of it. */
function typedIn(input: BlockInput, value: BlockValue): Typed[] {
  switch (input.type) {
    case 'field':
    case 'number':
    case 'date':
      return typeof value === 'string' || typeof value === 'number' ? [[KEPT + input.label, String(value)]] : []
    case 'rows':
      return rowNotes(value, (id) => {
        const row = input.rows.find((r) => r.id === id)
        return row && `${input.label}: ${rowName(row.cells)}`
      })
    case 'choice':
    case 'multi':
    case 'toggle':
      return []
    default:
      // A new kind of input says here whether it is typed in.
      return input satisfies never
  }
}

/** The same with no input to tell: every text and number, an option's id too, since showing one too many beats losing words. */
function typedUnnamed(value: BlockValue): Typed[] {
  if (typeof value === 'string' || typeof value === 'number') return [[PLAIN.answer, String(value)]]
  return rowNotes(value, () => undefined)
}

/**
 * The text typed in `work`, keyed for the earlier edits, named from `data`,
 * its version's, or with plain labels without it. Text that was on its way
 * is marked with that send, so it goes if the answer was saved.
 */
export function keptText(work: Staged, data: PageData | undefined): EarlierEdits {
  const names = namesIn(data)
  const inputs = new Map(data && 'blocks' in data ? blockInputs(data.blocks).map((i) => [inputKey(i.id), i]) : [])
  const typed: Typed[] = []
  for (const [key, edit] of Object.entries(work.drafts)) {
    if (edit.text !== edit.base) typed.push([editKey(names.get(key)), edit.text])
  }
  for (const [key, text] of Object.entries(work.other)) {
    const name = names.get(key)
    typed.push([name === undefined ? PLAIN.other : `${KEPT}Other text for ${name}`, text])
  }
  for (const [key, value] of Object.entries(work.inputs ?? {})) {
    const input = inputs.get(key)
    typed.push(...(input ? typedIn(input, value) : typedUnnamed(value)))
  }
  for (const [key, text] of Object.entries(work.notes)) {
    typed.push([key === PAGE ? PAGE_NOTE : noteKey(names.get(key)), text])
  }
  const kept = new Map<string, EarlierEdit[]>()
  for (const [key, text] of typed) {
    const list = kept.get(key) ?? []
    if (text.trim() === '' || list.some((e) => e.text === text)) continue
    const edit: EarlierEdit = { version: work.version, text }
    if (work.sending !== undefined) edit.sent = work.sending
    kept.set(key, [...list, edit])
  }
  return Object.fromEntries(kept)
}

/** `edits` split by whether they are drafts' earlier edits (`d:`) or kept text (`t:` and `u:`). */
export function splitKept(edits: EarlierEdits): { drafts: EarlierEdits; kept: EarlierEdits } {
  const of = (...prefixes: string[]) =>
    Object.fromEntries(Object.entries(edits).filter(([key]) => prefixes.some((prefix) => key.startsWith(prefix))))
  return { drafts: of(DRAFT), kept: of(KEPT, UNNAMED) }
}

/**
 * The drafts' earlier edits in `edits` (`gone`), and the same as kept text,
 * since the drafts they belong to are gone: each named from its own
 * version's data, with its version and its send.
 */
export function movedDrafts(
  edits: EarlierEdits,
  dataOf: (version: number) => PageData | undefined,
): { gone: EarlierEdits; kept: EarlierEdits } {
  const gone = splitKept(edits).drafts
  let kept: EarlierEdits = {}
  for (const [key, list] of Object.entries(gone)) {
    for (const edit of list) kept = withKept(kept, { [editKey(namesIn(dataOf(edit.version)).get(key))]: [edit] })
  }
  return { gone, kept }
}

/**
 * `held` with `added`, the same text for the same thing once, whichever tab
 * kept it: of a plain label and a name for one text of one version, the name.
 */
export function withKept(held: EarlierEdits, added: EarlierEdits): EarlierEdits {
  const all = withEdits(held, added)
  const named = Object.entries(all)
    .filter(([key]) => key.startsWith(KEPT) && key !== PAGE_NOTE)
    .flatMap(([, edits]) => edits)
  const left = Object.entries(all).map(([key, edits]): [string, EarlierEdit[]] => {
    if (!key.startsWith(UNNAMED)) return [key, edits]
    return [key, edits.filter((e) => !named.some((n) => n.text === e.text && n.version === e.version))]
  })
  return Object.fromEntries(left.filter(([, edits]) => edits.length > 0))
}

/** The kept text in `edits` as it is listed, the newest version's first. */
export function keptEntries(edits: EarlierEdits): { label: string; edit: EarlierEdit }[] {
  return Object.entries(splitKept(edits).kept)
    .flatMap(([key, list]) => list.map((edit) => ({ label: key.slice(KEPT.length), edit })))
    .sort((a, b) => b.edit.version - a.edit.version)
}
