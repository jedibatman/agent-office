// A blocks page's items for carry-over (add-block-pages D7, Builder
// Decisions): each input is an item keyed `i:<id>`, its whole definition; each
// content block is one keyed `c:<id>`, or `c:<parent key>/<index>` without an
// id. A group is its own fields only, so an edit inside it marks only what
// changed.

import type { OutlineEntry } from '../answer/types'
import type { Block, ContentBlock } from '../pages/shapes'
import { inputKey } from '../pages/stage'

/** The parent key of the blocks at the top of a page. */
export const ROOT = 'root'

const isContent = (b: Block): b is ContentBlock =>
  b.type === 'text' || b.type === 'callout' || b.type === 'table' || b.type === 'group'

/** The item key of `block`, at `index` among the blocks of the group keyed `parent`. */
export function blockKey(block: Block, parent: string, index: number): string {
  if (!isContent(block)) return inputKey(block.id)
  return block.id === undefined ? `c:${parent}/${index}` : `c:${block.id}`
}

/** What a block's fingerprint covers: a group's own fields, any other block whole. */
function itemOf(block: Block): unknown {
  if (block.type !== 'group') return block
  return { type: block.type, title: block.title, folded: block.folded, showIf: block.showIf }
}

/** Every block of `blocks` in reading order, with its key, its parent's key and the item it stands for. */
function walk(blocks: readonly Block[], parent: string, out: (OutlineEntry & { item: unknown })[]): void {
  blocks.forEach((block, index) => {
    const key = blockKey(block, parent, index)
    out.push({ key, parent, item: itemOf(block) })
    if (block.type === 'group') walk(block.blocks, key, out)
  })
}

function entries(blocks: readonly Block[]): (OutlineEntry & { item: unknown })[] {
  const out: (OutlineEntry & { item: unknown })[] = []
  walk(blocks, ROOT, out)
  return out
}

/** Each block's item by key, in reading order. */
export function blockItems(blocks: readonly Block[]): Map<string, unknown> {
  return new Map(entries(blocks).map((e) => [e.key, e.item]))
}

/** Each block's key and its parent group's key, in reading order. */
export function blockOutline(blocks: readonly Block[]): OutlineEntry[] {
  return entries(blocks).map(({ key, parent }) => ({ key, parent }))
}
