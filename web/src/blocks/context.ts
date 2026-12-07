// What every block component of one blocks page reads: the staged work and
// what follows from it, the page's marks and state, element ids, and how to
// stage a change. `BlocksPage` provides it; groups pass it on unchanged.

import { type ComputedRef, type InjectionKey, inject } from 'vue'
import type { Marks, Staged } from '../answer/types'
import type { BlockInput, BlockValue, Cell } from '../pages/shapes'
import type { BlockWork } from './validate'

export interface BlocksContext {
  staged: ComputedRef<Staged>
  /** The work as Submit reads it: defaults applied, Other winning over an option. */
  work: ComputedRef<BlockWork>
  /** The inputs shown for that work. */
  visible: ComputedRef<Set<string>>
  marks: ComputedRef<Marks>
  /** Your answer to the version shown, read back: its values carry Submitted tags. */
  submitted: ComputedRef<Staged | undefined>
  /** Controls are drawn disabled: a closed or locked page, or a preview. */
  disabled: ComputedRef<boolean>
  /** False in a preview: no listeners at all. */
  interactive: boolean
  /** The message under `input`'s control, if any. */
  messageFor: (input: BlockInput) => string | undefined
  /** Whether the group with item key `key` is open; keyed by item, so a block added before it moves no state. */
  isOpen: (key: string, folded: boolean) => boolean
  toggle: (key: string, folded: boolean) => void
  /** An element id for the block at `path` (and a part of it): page-scoped, never the agent's id alone. */
  id: (path: string, part?: string) => string
  stage: (s: Staged) => void
}

export const BLOCKS: InjectionKey<BlocksContext> = Symbol('blocks')

export function useBlocks(): BlocksContext {
  const ctx = inject(BLOCKS)
  if (!ctx) throw new Error('a block drawn outside BlocksPage')
  return ctx
}

/** The value `input` is drawn with: what is staged, else its default. */
export function valueOf(ctx: BlocksContext, input: BlockInput): BlockValue | undefined {
  const values = ctx.work.value.values
  return Object.hasOwn(values, input.id) ? values[input.id] : undefined
}

/** A number as the page shows it: thousands grouped, every digit of the fraction kept. */
export function numberText(n: number): string {
  if (!Number.isFinite(n) || /e/i.test(String(n))) return String(n)
  const [whole = '', fraction] = String(Math.abs(n)).split('.')
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',')
  return `${n < 0 ? '-' : ''}${grouped}${fraction === undefined ? '' : `.${fraction}`}`
}

/** A table cell as text: a string as written, a number formatted, empty for `null`. */
export function cellText(cell: Cell): string {
  if (cell === null) return ''
  return typeof cell === 'number' ? numberText(cell) : cell
}

/** A row's name: its cells as text, joined. */
export const rowName = (cells: readonly Cell[]) => cells.map(cellText).join(' · ')
