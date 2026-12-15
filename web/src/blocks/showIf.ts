// Which inputs are shown for a set of values (add-block-pages D4), the same
// rule as the service's `visible_inputs` in `ao-core`'s `shapes.rs`; the
// shared cases in `crates/ao-core/tests/fixtures/show_if_cases.json` hold both
// to it.

import type { Block, BlockValue, Literal, ShowIf } from '../pages/shapes'

type Values = Readonly<Record<string, BlockValue | undefined>>

/** `null`, `""`, `[]` or `{}`: a value that means "left blank". */
export function isBlank(value: BlockValue | undefined): boolean {
  if (value === undefined || value === null) return true
  if (typeof value === 'string') return value === ''
  if (Array.isArray(value)) return value.length === 0
  if (typeof value === 'object') return Object.keys(value).length === 0
  return false
}

/** Equal by JSON type; numbers by value, so `10` is `10.0` and `0` is `-0`. */
const matches = (literal: Literal, value: BlockValue): boolean => typeof literal === typeof value && literal === value

/**
 * Whether condition `c` holds for `values` and Other text `other`, where
 * `shown` holds the inputs shown before it (or every shown input: a
 * condition only looks back, so the later ones change nothing).
 */
export function showIfHolds(
  c: ShowIf,
  values: Values,
  other: Readonly<Record<string, string>>,
  shown: ReadonlySet<string>,
): boolean {
  const seen = shown.has(c.input)
  const raw = Object.hasOwn(values, c.input) ? values[c.input] : undefined
  const value = seen && !isBlank(raw) ? (raw as BlockValue) : undefined
  const otherText = seen && Object.hasOwn(other, c.input) && other[c.input] !== '' ? other[c.input] : undefined
  if ('answered' in c) return (value !== undefined || otherText !== undefined) === c.answered
  if (value === undefined) return false
  if ('equals' in c) return matches(c.equals, value)
  if ('in' in c) return c.in.some((l) => matches(l, value))
  return Array.isArray(value) && value.includes(c.includes)
}

/**
 * The ids of the inputs shown for `values` and Other text `other`, both keyed
 * by input id. One pass in reading order: a block is shown when every group
 * around it is shown and its own `showIf` holds. A condition on an input that
 * is hidden, absent or blank sees no value; Other text answers a choice but
 * matches none of its options. No defaults are applied here: pass values
 * through `effectiveValues` first.
 */
export function visibleInputs(
  blocks: readonly Block[],
  values: Values,
  other: Readonly<Record<string, string>>,
): Set<string> {
  const shown = new Set<string>()
  const walk = (list: readonly Block[]) => {
    for (const block of list) {
      if (block.showIf && !showIfHolds(block.showIf, values, other, shown)) continue
      if (block.type === 'group') walk(block.blocks)
      else if (block.type !== 'text' && block.type !== 'callout' && block.type !== 'table') shown.add(block.id)
    }
  }
  walk(blocks)
  return shown
}
