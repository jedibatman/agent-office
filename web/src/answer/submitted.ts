// Your submitted answer, read back: which answer is yours, whether it locks
// the form, the form state it stands for, how it starts a new version, and
// the lines that say what it sent.

import { isBlank, visibleInputs } from '../blocks/showIf'
import { checkValue } from '../blocks/validate'
import { blockInputs } from '../blocks/values'
import type { BlockInput, BlockValue, BlocksData, DecisionsData, DraftData, OptionsData, QuestionState } from '../pages/shapes'
import { PAGE, askKey, draftKey, inputKey, questionKey } from '../pages/stage'
import type { AnswerView, PageType } from '../types'
import { type Carried, carryOver } from './carry'
import { buildAnswer } from './payloads'
import { fresh, isBlockValue, sortedJson } from './staged'
import type { PageData, Staged } from './types'

/** What picking your answer out of a page's answers needs to know of each. */
type Mine = Pick<AnswerView, 'kind' | 'version' | 'made_by_person' | 'made_ms'>

/** The latest of `answers` by time made that is a person-made answer and passes `on`. */
function latestMine<A extends Mine>(answers: readonly A[], on: (version: number) => boolean): A | undefined {
  let latest: A | undefined
  for (const a of answers) {
    if (a.kind !== 'answer' || !a.made_by_person || !on(a.version)) continue
    if (latest === undefined || a.made_ms >= latest.made_ms) latest = a
  }
  return latest
}

/** Your answer to `version`: the latest person-made answer to it, whatever its status. */
export function yourAnswer<A extends Mine>(answers: readonly A[], version: number): A | undefined {
  return latestMine(answers, (v) => v === version)
}

/** Your latest person-made answer to any version before `version`, whatever its status. */
export function earlierAnswer<A extends Mine>(answers: readonly A[], version: number): A | undefined {
  return latestMine(answers, (v) => v < version)
}

/**
 * Whether the form is read-only while the agent works on your answer: it is
 * standing (not set aside), you aren't changing it, the page is open, and
 * the agent hasn't replied with a `result`.
 */
export function isLocked(on: {
  answer: Pick<AnswerView, 'status'> | undefined
  changing: boolean
  closed: boolean
  state: Pick<QuestionState, 'result'>
}): boolean {
  const { answer, changing, closed, state } = on
  return answer !== undefined && answer.status !== 'set_aside' && !changing && !closed && state.result === undefined
}

/** An answer payload as sent, its fields checked; the ones a type doesn't send are empty. */
interface Sent {
  /** Question id to option id. */
  answers: Record<string, string>
  /** Question id to Other text. */
  other: Record<string, string>
  /** The page note. */
  note?: string
  /** Ask id to choice and note. */
  decisions: Record<string, { choice: string; note?: string }>
  /** A plan's verdict. */
  verdict?: string
  /** Draft id to review. */
  drafts: Record<string, { verdict: string; edited: boolean; text?: string; note?: string }>
  /** A blocks page's input id to value, as sent (each still to be checked against its input). */
  values: Record<string, unknown>
}

const isObject = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v)
const isStrings = (v: unknown): v is Record<string, string> =>
  isObject(v) && Object.values(v).every((x) => typeof x === 'string')
const optional = <T>(v: unknown, is: (v: unknown) => v is T): boolean => v === undefined || is(v)
const isString = (v: unknown): v is string => typeof v === 'string'
const isBoolean = (v: unknown): v is boolean => typeof v === 'boolean'

/** The picks of options, plan and draft payloads, if they are readable. */
function readPicks(o: Record<string, unknown>, required: boolean): Pick<Sent, 'answers' | 'other'> | undefined {
  if (required ? !isStrings(o.answers) : !optional(o.answers, isStrings)) return undefined
  if (!optional(o.other, isStrings)) return undefined
  const strings = (v: unknown) => (v as Record<string, string> | undefined) ?? {}
  return { answers: strings(o.answers), other: strings(o.other) }
}

/** `raw` as an answer payload of `type`, or undefined when it isn't one. */
function readSent(type: PageType, raw: unknown): Sent | undefined {
  if (!isObject(raw)) return undefined
  const none: Sent = { answers: {}, other: {}, decisions: {}, drafts: {}, values: {} }
  switch (type) {
    case 'options': {
      const picks = readPicks(raw, true)
      if (!picks || !optional(raw.note, isString)) return undefined
      return { ...none, ...picks, note: raw.note as string | undefined }
    }
    case 'decisions': {
      if (!isObject(raw.decisions)) return undefined
      const decisions: Sent['decisions'] = {}
      for (const [id, d] of Object.entries(raw.decisions)) {
        if (!isObject(d) || !isString(d.choice) || !optional(d.note, isString)) return undefined
        decisions[id] = { choice: d.choice, note: d.note as string | undefined }
      }
      return { ...none, decisions }
    }
    case 'plan': {
      const picks = readPicks(raw, true)
      const verdict = raw.verdict
      if (!picks || (verdict !== 'approve' && verdict !== 'changes') || !optional(raw.note, isString)) return undefined
      return { ...none, ...picks, verdict, note: raw.note as string | undefined }
    }
    case 'draft': {
      const picks = readPicks(raw, false)
      if (!picks || !isObject(raw.drafts)) return undefined
      const drafts: Sent['drafts'] = {}
      for (const [id, r] of Object.entries(raw.drafts)) {
        if (!isObject(r) || !['approve', 'change', 'skip'].includes(r.verdict as string)) return undefined
        if (!optional(r.edited, isBoolean) || !optional(r.text, isString) || !optional(r.note, isString)) return undefined
        const [text, note] = [r.text as string | undefined, r.note as string | undefined]
        drafts[id] = { verdict: r.verdict as string, edited: r.edited === true, text, note }
      }
      return { ...none, ...picks, drafts }
    }
    case 'blocks': {
      if (!isObject(raw.values) || !optional(raw.other, isStrings) || !optional(raw.note, isString)) return undefined
      const other = (raw.other as Record<string, string> | undefined) ?? {}
      return { ...none, values: raw.values, other, note: raw.note as string | undefined }
    }
    default:
      return undefined
  }
}

const hasDefault = (input: BlockInput) =>
  (input.type === 'number' || input.type === 'date' || input.type === 'toggle') && input.default !== undefined

/**
 * A blocks answer `sent` as staged inputs and Other text on `s`, for a page
 * with `data`: values its inputs take, and Other text where a choice offers
 * it. A shown input with a default that the answer has no key for was left
 * blank, so it is staged cleared (`null`) and its default stays away.
 */
function readBlocks(s: Staged, data: BlocksData, sent: Sent): void {
  const inputs: Record<string, BlockValue> = {}
  // By input id, built with fromEntries so any id (`__proto__` too) is just a key.
  const values: [string, BlockValue][] = []
  const other: [string, string][] = []
  for (const input of blockInputs(data.blocks)) {
    const key = inputKey(input.id)
    if (input.type === 'choice' && input.other && Object.hasOwn(sent.other, input.id)) {
      const text = sent.other[input.id] ?? ''
      s.other[key] = text
      other.push([input.id, text])
      continue
    }
    const value = Object.hasOwn(sent.values, input.id) ? sent.values[input.id] : undefined
    if (isBlockValue(value) && !isBlank(value) && checkValue(input, value) === undefined) {
      inputs[key] = value
      values.push([input.id, value])
    }
  }
  // What was shown when it was sent, worked out from the answer as the service does.
  const shown = visibleInputs(data.blocks, Object.fromEntries(values), Object.fromEntries(other))
  for (const input of blockInputs(data.blocks)) {
    const key = inputKey(input.id)
    if (shown.has(input.id) && hasDefault(input) && !Object.hasOwn(sent.values, input.id) && !Object.hasOwn(inputs, key)) {
      inputs[key] = null
    }
  }
  s.inputs = inputs
}

/**
 * Your answer's payload `answerData` as form state on `version` of a page of
 * `type` with `data` and `title`, created at `created`: what you picked,
 * your Other text and notes, verdicts, and edited draft text (starting from
 * the agent's text of that version). Items and picks `data` doesn't offer
 * are left off. Undefined when the payload isn't one of the type's answers.
 */
export function readAnswer(
  type: PageType,
  data: PageData,
  answerData: unknown,
  version: number,
  title?: string,
  created?: number,
): Staged | undefined {
  const sent = readSent(type, answerData)
  if (!sent) return undefined
  const s = fresh(type, data, version, title, created)
  for (const q of 'questions' in data ? data.questions : []) {
    const key = questionKey(q.id)
    const value = Object.hasOwn(sent.answers, q.id) ? sent.answers[q.id] : undefined
    if (q.other && Object.hasOwn(sent.other, q.id)) s.other[key] = sent.other[q.id] ?? ''
    else if (value !== undefined && q.options.some((o) => o.id === value)) s.values[key] = value
  }
  const takesNote =
    type === 'plan' ||
    (type === 'options' && (data as OptionsData).allowNote) ||
    (type === 'blocks' && (data as BlocksData).allowNote)
  if (sent.note !== undefined && takesNote) s.notes[PAGE] = sent.note
  if (type === 'blocks' && 'blocks' in data) readBlocks(s, data, sent)
  if (sent.verdict !== undefined) s.verdicts[PAGE] = sent.verdict
  if (type === 'decisions') {
    for (const a of (data as DecisionsData).asks) {
      const d = Object.hasOwn(sent.decisions, a.id) ? sent.decisions[a.id] : undefined
      if (d === undefined || !a.choices.includes(d.choice)) continue
      s.values[askKey(a.id)] = d.choice
      if (d.note !== undefined) s.notes[askKey(a.id)] = d.note
    }
  }
  if (type === 'draft') {
    for (const d of (data as DraftData).drafts) {
      const r = Object.hasOwn(sent.drafts, d.id) ? sent.drafts[d.id] : undefined
      if (r === undefined) continue
      const key = draftKey(d.id)
      s.verdicts[key] = r.verdict
      if (r.note !== undefined) s.notes[key] = r.note
      if (d.editable && r.edited && r.text !== undefined && r.text !== d.text) s.drafts[key] = { text: r.text, base: d.text }
    }
  }
  return s
}

/**
 * Your `answer` to an earlier version (with data `fromData`) as unsent work
 * on `toVersion` (with data `toData`) of the page with `title`, created at
 * `created`: read back, then carried over, so only picks on unchanged items
 * that still offer them carry. Notes are stricter than for unsent work: an
 * item's note carries only while the item is unchanged, and the page note
 * only when some pick carried (on a blocks page, a value or Other text; an
 * input left blank is no pick, and row notes travel inside their `rows`
 * value). Undefined when the answer can't be read.
 */
export function prefill(
  type: PageType,
  fromData: PageData,
  answer: Pick<AnswerView, 'version' | 'data'>,
  toData: PageData,
  toVersion: number,
  title?: string,
  created?: number,
): Carried | undefined {
  const read = readAnswer(type, fromData, answer.data, answer.version, title, created)
  if (!read) return undefined
  const carried = carryOver(read, toData, toVersion, title)
  const { staged, marks } = carried
  const picked =
    [staged.values, staged.other, staged.verdicts].some((m) => Object.keys(m).length > 0) ||
    Object.values(staged.inputs ?? {}).some((v) => !isBlank(v))
  const notes: Record<string, string> = {}
  for (const [key, text] of Object.entries(staged.notes)) {
    const keep = key === PAGE ? picked : Object.hasOwn(staged.prints, key) && marks[key] === undefined
    if (keep) notes[key] = text
  }
  return { ...carried, staged: { ...staged, notes } }
}

/**
 * Whether `work` would send exactly your answer's payload `answerData`:
 * its built payload and the answer are equal as JSON with sorted keys.
 * Work that can't be sent is never the same. A blocks page's payload reads
 * values with defaults applied (`blockAnswerMaps`), and numbers compare by
 * value: `10.0` as stored reads as `10`.
 */
export function sameAsAnswer(type: PageType, data: PageData, work: Staged, answerData: unknown): boolean {
  const built = buildAnswer(type, data, work)
  return built.ok && sortedJson(built.payload) === sortedJson(answerData)
}

/** The longest summary line, in characters. */
const MAX_LINE = 200

const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' })

/** `line` cut to `MAX_LINE` characters as seen (graphemes) with an ellipsis, never inside one. */
function cut(line: string): string {
  const chars = Array.from(graphemes.segment(line), (g) => g.segment)
  return chars.length > MAX_LINE ? `${chars.slice(0, MAX_LINE - 1).join('')}…` : line
}

/** `ids` in the order of `known`; ids it lacks after them, as they were. */
function inOrder(ids: string[], known: string[]): string[] {
  const at = (id: string) => (known.includes(id) ? known.indexOf(id) : known.length)
  return [...ids].sort((a, b) => at(a) - at(b))
}

/** A line per question picked: its title and option name, or its Other text. */
function questionLines(data: PageData | undefined, sent: Sent): string[] {
  const questions = data && 'questions' in data ? data.questions : []
  const ids = [...new Set([...Object.keys(sent.answers), ...Object.keys(sent.other)])]
  return inOrder(ids, questions.map((q) => q.id)).map((id) => {
    const q = questions.find((x) => x.id === id)
    const title = q?.title ?? id
    if (Object.hasOwn(sent.other, id)) return `${title}: Other, "${sent.other[id]}"`
    const option = sent.answers[id] ?? ''
    return `${title}: ${q?.options.find((o) => o.id === option)?.name ?? option}`
  })
}

const withNote = (line: string, note: string | undefined) => (note === undefined ? line : `${line} · ${note}`)

/**
 * The lines for one block value: `label: value`, with option ids by their
 * names in `input` (when known), a number with its unit, Yes or No, and a
 * line per row picked, with its note.
 */
function valueLines(label: string, input: BlockInput | undefined, value: unknown): string[] {
  const name = (id: unknown) => {
    const options = input?.type === 'choice' || input?.type === 'multi' ? input.options : []
    return options.find((o) => o.id === id)?.name ?? String(id)
  }
  if (typeof value === 'boolean') return [`${label}: ${value ? 'Yes' : 'No'}`]
  if (typeof value === 'number') return [`${label}: ${value}${input?.type === 'number' && input.unit ? ` ${input.unit}` : ''}`]
  if (typeof value === 'string') return [`${label}: ${name(value)}`]
  if (Array.isArray(value)) return [`${label}: ${value.map(name).join(', ')}`]
  if (!isObject(value)) return []
  const rows = input?.type === 'rows' ? input.rows.map((r) => r.id) : []
  return inOrder(Object.keys(value), rows).flatMap((row) => {
    const pick = value[row]
    if (!isObject(pick) || !isString(pick.choice)) return []
    return [withNote(`${label}, ${row}: ${pick.choice}`, isString(pick.note) ? pick.note : undefined)]
  })
}

/** The lines of a blocks answer, in the reading order of `data`'s inputs; inputs it lacks after them, by id. */
function blockLines(data: PageData | undefined, sent: Sent): string[] {
  const inputs = data && 'blocks' in data ? blockInputs(data.blocks) : []
  const ids = [...new Set([...Object.keys(sent.values), ...Object.keys(sent.other)])]
  return inOrder(ids, inputs.map((i) => i.id)).flatMap((id) => {
    const input = inputs.find((i) => i.id === id)
    const label = input?.label ?? id
    if (Object.hasOwn(sent.other, id)) return [`${label}: Other, "${sent.other[id]}"`]
    return valueLines(label, input, sent.values[id])
  })
}

/**
 * What your answer's payload `answerData` sent, one plain-text line per
 * item, named from `data`, the version on screen: question picks, decisions,
 * a plan's verdict, each draft's verdict, a block page's values (label
 * first; a line per row picked), and the page note last. An item
 * that version lacks, or every item when there is no version data, is named
 * by its id. Text written over several lines is joined with spaces, and
 * each line is at most 200 characters as seen. No lines for data
 * that isn't an answer of `type`.
 */
export function answerLines(type: PageType, data: PageData | undefined, answerData: unknown): string[] {
  const sent = readSent(type, answerData)
  if (!sent) return []
  const lines = type === 'blocks' ? blockLines(data, sent) : questionLines(data, sent)
  if (type === 'decisions') {
    const asks = data && 'asks' in data ? data.asks : []
    for (const id of inOrder(Object.keys(sent.decisions), asks.map((a) => a.id))) {
      const d = sent.decisions[id]!
      lines.push(withNote(`${asks.find((a) => a.id === id)?.name ?? id}: ${d.choice}`, d.note))
    }
  }
  if (sent.verdict !== undefined) {
    lines.push(`Verdict: ${sent.verdict === 'approve' ? 'Approve Plan' : 'Request Changes'}`)
  }
  if (type === 'draft') {
    const drafts = data && 'drafts' in data ? data.drafts : []
    for (const id of inOrder(Object.keys(sent.drafts), drafts.map((d) => d.id))) {
      const r = sent.drafts[id]!
      const name = drafts.find((d) => d.id === id)?.name ?? id
      if (r.verdict === 'approve') lines.push(`${name}: Approve${r.edited ? ', edited' : ''}`)
      else if (r.verdict === 'change') lines.push(withNote(`${name}: Change`, r.note))
      else lines.push(`${name}: Skip`)
    }
  }
  if (sent.note !== undefined) lines.push(`Note: ${sent.note}`)
  return lines.map((line) => cut(line.replace(/\s*\n\s*/g, ' ')))
}
