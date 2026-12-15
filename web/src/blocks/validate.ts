// The browser's checks on a block page before Submit: each value against its
// input as add-block-pages D3 says (the service's `check_block_value` and
// `check_rows_value`: types, bounds, steps, calendar dates, lengths in code
// points), and the first visible input, in reading order, that is required
// and unanswered or holds a bad value. The service is still the judge.

import type { Staged } from '../answer/types'
import type { Block, BlockInput, BlockValue, DateInput, NumberInput, RowsInput } from '../pages/shapes'
import { inputKey } from '../pages/stage'
import { MAX_FIELD_CHARS, MAX_NUMBER, STEP_TOLERANCE } from './constants'
import { isBlank, visibleInputs } from './showIf'
import { blockInputs, effectiveValues } from './values'

export interface BlockProblem {
  input: BlockInput
  message: string
}

/** Text length as both sides count it: Unicode code points. */
const codePoints = (text: string) => [...text].length
const thousands = (n: number) => n.toLocaleString('en-US')
const isObject = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v)

/** `YYYY-MM-DD` naming a day that exists. */
export function isCalendarDate(s: string): boolean {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s)
  if (!m) return false
  const [year, month, day] = [Number(m[1]), Number(m[2]), Number(m[3])]
  if (month < 1 || month > 12 || day < 1) return false
  const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0)
  const days = month === 2 ? (leap ? 29 : 28) : [4, 6, 9, 11].includes(month) ? 30 : 31
  return day <= days
}

function checkNumber(input: NumberInput, v: unknown): string | undefined {
  if (typeof v !== 'number' || !Number.isFinite(v)) return 'Enter a number.'
  const { min, max, step } = input
  if ((min !== undefined && v < min) || (max !== undefined && v > max)) {
    if (min !== undefined && max !== undefined) return `Use a number from ${min} to ${max}.`
    return min !== undefined ? `Use a number of ${min} or more.` : `Use a number of ${max} or less.`
  }
  if (Math.abs(v) > MAX_NUMBER) return 'That number is too large.'
  if (step !== undefined) {
    const steps = (v - (min ?? 0)) / step
    if (Math.abs(steps - Math.round(steps)) > STEP_TOLERANCE) return `Use steps of ${step} from ${min ?? 0}.`
  }
  return undefined
}

function checkDate(input: DateInput, v: unknown): string | undefined {
  if (typeof v !== 'string' || !isCalendarDate(v)) return 'Enter a real date.'
  const { min, max } = input
  // `YYYY-MM-DD` text sorts as the dates do.
  if ((min !== undefined && v < min) || (max !== undefined && v > max)) {
    if (min !== undefined && max !== undefined) return `Pick a date from ${min} to ${max}.`
    return min !== undefined ? `Pick a date on or after ${min}.` : `Pick a date on or before ${max}.`
  }
  return undefined
}

/** A row note as sent: trimmed, or undefined when blank. */
const rowNote = (note: unknown) => (typeof note === 'string' && note.trim() !== '' ? note.trim() : undefined)

/** What is wrong with `row`'s pick in rows value `v`, if anything. */
function checkRow(input: RowsInput, row: string, v: Record<string, unknown>): string | undefined {
  if (!Object.hasOwn(v, row)) return input.optional ? undefined : 'Pick for every row.'
  const pick = v[row]
  // A note waiting for its row's pick: unfinished, like a missing row, but never sent.
  if (isObject(pick) && pick.choice === '') return 'Pick for each row you noted.'
  const fieldsOk = isObject(pick) && Object.keys(pick).every((k) => k === 'choice' || k === 'note')
  if (!fieldsOk || typeof pick.choice !== 'string' || !input.choices.includes(pick.choice)) {
    return 'Pick one of the listed choices for each row.'
  }
  if (pick.note !== undefined && pick.note !== null && typeof pick.note !== 'string') return 'Write each row note as text.'
  const note = rowNote(pick.note)
  if (note === undefined) return undefined
  if (!input.note) return 'This takes no row notes.'
  if (codePoints(note) > MAX_FIELD_CHARS) return `Keep each row note to ${thousands(MAX_FIELD_CHARS)} characters.`
  return undefined
}

function checkRows(input: RowsInput, v: unknown): string | undefined {
  if (!isObject(v)) return 'Pick for each row.'
  if (Object.keys(v).some((row) => !input.rows.some((r) => r.id === row))) return 'Pick only for the rows listed.'
  for (const row of input.rows) {
    const message = checkRow(input, row.id, v)
    if (message !== undefined) return message
  }
  return undefined
}

/**
 * The ids of the rows of `input` at fault in `value`: a required row with
 * no pick, a note waiting for its pick, or a pick the input refuses. A blank
 * value leaves every row of a required input unpicked.
 */
export function rowsAtFault(input: RowsInput, value: BlockValue | undefined): Set<string> {
  const v = isObject(value) ? value : {}
  return new Set(input.rows.filter((r) => checkRow(input, r.id, v) !== undefined).map((r) => r.id))
}

/**
 * What is wrong with `value` for `input`, as a short message to show under
 * the control, or undefined when nothing is. A blank value (`null`, `""`,
 * `[]`, `{}`) is no value, so nothing is wrong with it here; whether the
 * input needed one is `firstProblem`'s question.
 */
export function checkValue(input: BlockInput, value: BlockValue | undefined): string | undefined {
  if (isBlank(value)) return undefined
  switch (input.type) {
    case 'choice':
      return typeof value === 'string' && input.options.some((o) => o.id === value) ? undefined : 'Pick one of the listed options.'
    case 'multi': {
      if (!Array.isArray(value)) return 'Pick from the listed options.'
      const listed = value.every((id) => typeof id === 'string' && input.options.some((o) => o.id === id))
      if (!listed || new Set(value).size !== value.length) return 'Pick from the listed options.'
      if (value.length < input.min) return `Pick at least ${input.min}.`
      if (value.length > input.max) return `Pick at most ${input.max}.`
      return undefined
    }
    case 'field':
      if (typeof value !== 'string') return 'Enter text.'
      return codePoints(value) > input.maxLength ? `Use at most ${thousands(input.maxLength)} characters.` : undefined
    case 'number':
      return checkNumber(input, value)
    case 'date':
      return checkDate(input, value)
    case 'toggle':
      return typeof value === 'boolean' ? undefined : 'Choose yes or no.'
    case 'rows':
      return checkRows(input, value)
  }
}

/** A `rows` row pick with no choice yet: a note typed first waits for it (`setRowNote`). */
export const isPendingRow = (pick: unknown) => isObject(pick) && pick.choice === ''

/**
 * Whether `value` answers `input`: not blank, and for `rows` at least one
 * row picked (rows holding only a note waiting for its pick answer nothing).
 */
export function isAnswered(input: BlockInput, value: BlockValue | undefined): boolean {
  if (isBlank(value)) return false
  if (input.type === 'rows' && isObject(value)) return Object.values(value).some((pick) => !isPendingRow(pick))
  return true
}

/** What an unanswered required input asks for. */
export function unanswered(input: BlockInput): string {
  switch (input.type) {
    case 'choice':
      return input.other ? 'Pick one, or say what you want.' : 'Pick one.'
    case 'multi':
      return `Pick at least ${input.min}.`
    case 'field':
      return 'Fill this in.'
    case 'number':
      return 'Enter a number.'
    case 'date':
      return 'Pick a date.'
    case 'toggle':
      return 'Choose yes or no.'
    case 'rows':
      return 'Pick for every row.'
  }
}

/** The work a Submit reads before visibility, each map keyed by input id. */
export interface BlockWork {
  /** Values with defaults applied (`effectiveValues`); none for a choice with Other picked. */
  values: Record<string, BlockValue>
  /** Other text as typed, for each `choice` with `other` on and Other picked. */
  other: Record<string, string>
}

/**
 * The values and Other text staged on a block page, as Submit and visibility
 * read them: defaults applied, Other picked (a key in `other`) winning over
 * a staged option, and Other text only for a choice that offers it.
 */
export function blockWork(blocks: readonly Block[], staged: Pick<Staged, 'inputs' | 'other'>): BlockWork {
  const values = effectiveValues(blocks, staged.inputs)
  const other: [string, string][] = []
  for (const input of blockInputs(blocks)) {
    const key = inputKey(input.id)
    if (input.type === 'choice' && input.other && Object.hasOwn(staged.other, key)) {
      other.push([input.id, staged.other[key] ?? ''])
      delete values[input.id]
    }
  }
  return { values, other: Object.fromEntries(other) }
}

/**
 * The first visible input, in reading order (folded groups included), that
 * is required and unanswered or holds a value `checkValue` refuses, with its
 * message; undefined when Submit may send. Other picked needs its text.
 */
export function firstProblem(blocks: readonly Block[], staged: Pick<Staged, 'inputs' | 'other'>): BlockProblem | undefined {
  const { values, other } = blockWork(blocks, staged)
  const visible = visibleInputs(blocks, values, other)
  for (const input of blockInputs(blocks)) {
    if (!visible.has(input.id)) continue
    if (Object.hasOwn(other, input.id)) {
      const text = (other[input.id] ?? '').trim()
      if (text === '') return { input, message: 'Say what you want.' }
      if (codePoints(text) > MAX_FIELD_CHARS) return { input, message: `Keep it to ${thousands(MAX_FIELD_CHARS)} characters.` }
      continue
    }
    const value = Object.hasOwn(values, input.id) ? values[input.id] : undefined
    if (isBlank(value)) {
      if (!input.optional) return { input, message: unanswered(input) }
      continue
    }
    const message = checkValue(input, value)
    if (message !== undefined) return { input, message }
  }
  return undefined
}

/**
 * The `values` and `other` maps a Submit sends: visible inputs only, blank
 * ones left out, Other text and row notes trimmed, blank row notes left out.
 * Call after `firstProblem` finds nothing.
 */
export function blockAnswerMaps(
  blocks: readonly Block[],
  staged: Pick<Staged, 'inputs' | 'other'>,
): { values: Record<string, BlockValue>; other: Record<string, string> } {
  const work = blockWork(blocks, staged)
  const visible = visibleInputs(blocks, work.values, work.other)
  const values: [string, BlockValue][] = []
  const other: [string, string][] = []
  for (const input of blockInputs(blocks)) {
    if (!visible.has(input.id)) continue
    if (Object.hasOwn(work.other, input.id)) {
      const text = (work.other[input.id] ?? '').trim()
      if (text !== '') other.push([input.id, text])
      continue
    }
    const value = Object.hasOwn(work.values, input.id) ? work.values[input.id] : undefined
    if (value === undefined || isBlank(value)) continue
    if (input.type === 'rows' && isObject(value)) {
      const rows = Object.entries(value).map(([row, pick]): [string, unknown] => {
        if (!isObject(pick)) return [row, pick]
        const note = rowNote(pick.note)
        return [row, { choice: pick.choice, ...(note === undefined ? {} : { note }) }]
      })
      values.push([input.id, Object.fromEntries(rows) as BlockValue])
    } else {
      values.push([input.id, value])
    }
  }
  return { values: Object.fromEntries(values), other: Object.fromEntries(other) }
}
