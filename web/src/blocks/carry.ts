// Carrying staged block values to a new version (add-block-pages D7). A value
// carries while its input is still there, unchanged (`showIf` included),
// and the value still fits it; a `rows` value carries whole or not at all.
// New or changed content clears the inputs after it in its group, nested
// groups included, and removed content those that followed it there, so
// you answer again against what is on screen. A group's own change clears
// nothing. Cleared and new inputs have no staged value, so they start at
// their default again.

import type { Marks, OutlineEntry, Staged } from '../answer/types'
import type { BlockInput, BlockValue, BlocksData } from '../pages/shapes'
import { inputKey } from '../pages/stage'
import { ROOT, blockOutline } from './items'
import { checkValue, isPendingRow } from './validate'
import { blockInputs } from './values'

export interface CarriedBlocks {
  /** The values that carry, keyed `i:<id>`. */
  inputs: Record<string, BlockValue>
  /** The Other text that carries, keyed `i:<id>`. */
  other: Record<string, string>
  /** The new version's outline. */
  outline: OutlineEntry[]
  /** The marks given, with each input whose staged value no longer fits it marked changed. */
  marks: Marks
}

/**
 * Whether `value` still fits `input`: it passes `checkValue`, short of being
 * complete (a `multi` under its `min`, a required `rows` missing rows or
 * holding notes still waiting for their row's pick), so work in progress on
 * an unchanged input carries, pending notes with it.
 */
export function fits(input: BlockInput, value: BlockValue): boolean {
  if (input.type === 'multi') return checkValue({ ...input, min: 0 }, value) === undefined
  if (input.type === 'rows') {
    const picked =
      value !== null && typeof value === 'object' && !Array.isArray(value)
        ? Object.fromEntries(Object.entries(value).filter(([, pick]) => !isPendingRow(pick)))
        : value
    return checkValue({ ...input, optional: true }, picked) === undefined
  }
  return checkValue(input, value) === undefined
}

/** Content keys that are groups: the parents in `outline`. */
const groupsIn = (outline: readonly OutlineEntry[]) => new Set(outline.map((e) => e.parent))

/** Whether the block keyed `key` sits in the group keyed `group` in `outline`, at any depth. */
function within(outline: readonly OutlineEntry[], key: string, group: string): boolean {
  if (group === ROOT) return outline.some((e) => e.key === key)
  const parentOf = new Map(outline.map((e) => [e.key, e.parent]))
  // A stored outline could loop: no real one is deeper than its length.
  let p = parentOf.get(key)
  for (let steps = 0; p !== undefined && p !== ROOT && steps <= outline.length; steps++) {
    if (p === group) return true
    p = parentOf.get(p)
  }
  return false
}

/** The input keys after position `at` of `outline` in the group of the block there. */
function inputsAfter(outline: readonly OutlineEntry[], at: number): string[] {
  const group = outline[at]!.parent
  return outline
    .slice(at + 1)
    .filter((e) => e.key.startsWith('i:') && within(outline, e.key, group))
    .map((e) => e.key)
}

/**
 * The input keys whose values the content changes between outline `from`
 * and `to` clear: after each new or changed (`marks`) content block in
 * `to`, in its group; after each content block gone from `from`, those
 * still in that group in `to`.
 */
function clearedForContext(from: readonly OutlineEntry[], to: readonly OutlineEntry[], marks: Marks): Set<string> {
  const cleared = new Set<string>()
  const groupsTo = groupsIn(to)
  to.forEach((e, at) => {
    if (e.key.startsWith('c:') && !groupsTo.has(e.key) && marks[e.key] !== undefined) {
      for (const key of inputsAfter(to, at)) cleared.add(key)
    }
  })
  const groupsFrom = groupsIn(from)
  const keysTo = new Set(to.map((e) => e.key))
  from.forEach((e, at) => {
    if (!e.key.startsWith('c:') || groupsFrom.has(e.key) || keysTo.has(e.key)) return
    for (const key of inputsAfter(from, at)) if (within(to, key, e.parent)) cleared.add(key)
  })
  return cleared
}

/**
 * The block values and Other text of `s` that carry to a version with data
 * `to`, given the `marks` its fingerprints gave. Without a stored outline
 * values carry by their input's own definition only: nothing is cleared
 * for context.
 */
export function carryBlocks(s: Staged, to: BlocksData, marks: Marks): CarriedBlocks {
  const outline = blockOutline(to.blocks)
  const inputsTo = new Map(blockInputs(to.blocks).map((input) => [inputKey(input.id), input]))
  const cleared = s.outline === undefined ? new Set<string>() : clearedForContext(s.outline, outline, marks)
  const carries = (key: string) => inputsTo.has(key) && marks[key] === undefined && !cleared.has(key)
  const out: Marks = { ...marks }

  const inputs: [string, BlockValue][] = []
  for (const [key, value] of Object.entries(s.inputs ?? {})) {
    if (!carries(key)) continue
    // `null` (left blank by you) fits any input.
    if (fits(inputsTo.get(key)!, value)) inputs.push([key, value])
    else out[key] = 'changed'
  }
  const other: [string, string][] = []
  for (const [key, text] of Object.entries(s.other)) {
    const input = inputsTo.get(key)
    if (carries(key) && input?.type === 'choice' && input.other) other.push([key, text])
  }
  return { inputs: Object.fromEntries(inputs), other: Object.fromEntries(other), outline, marks: out }
}
