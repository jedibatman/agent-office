import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import type { PageType } from '../types'
import { type Item, itemKey, itemsOf, nameOf, readItem } from './items'

// The items of a page as the browser reads them, against the cases the
// service is held to as well (add-comments-everywhere D11).

interface Case {
  type: PageType
  data: Record<string, unknown>
  state: Record<string, unknown>
  items: { item: Item; name: string; parts: Record<string, string> }[]
}

// Vitest runs in `web/`; under jsdom `import.meta.url` is not a file URL.
const FIXTURE = join(process.cwd(), '../crates/ao-core/tests/fixtures/comment_items.json')
const cases = JSON.parse(readFileSync(FIXTURE, 'utf8')) as Case[]
const infos = (c: Pick<Case, 'type' | 'data' | 'state'>) => itemsOf({ page_type: c.type, data: c.data, state: c.state })

describe('comment items', () => {
  it('items_match_the_shared_cases', () => {
    expect(cases.length).toBeGreaterThan(7)
    for (const c of cases) {
      const found = infos(c)
      // The same items in the same order, each with its name and its parts' text, in the table's order.
      expect(found.map((i) => ({ item: i.item, name: i.name, parts: Object.entries(i.parts) })), c.type).toEqual(
        c.items.map((i) => ({ item: i.item, name: i.name, parts: Object.entries(i.parts) })),
      )
      for (const i of found) {
        expect(i.key, i.name).toBe(itemKey(i.item))
        expect(i.live, i.key).toBe(i.item.kind === 'step' || i.item.kind === 'result')
      }
    }
  })

  it('item_keys_are_unique_and_stable', () => {
    for (const c of cases) {
      const keys = infos(c).map((i) => i.key)
      expect(new Set(keys).size, c.type).toBe(keys.length)
      // An anchor read back from the service names the same item, however its fields are ordered.
      for (const { item } of c.items) {
        const turned = Object.fromEntries(Object.entries(item).reverse())
        const read = readItem(turned)
        expect(read && itemKey(read)).toBe(itemKey(item))
      }
    }
    // The same id in another place is another item.
    const same: Item[] = [
      { kind: 'question', id: 'a' },
      { kind: 'draft', id: 'a' },
      { kind: 'input', id: 'a' },
      { kind: 'block', id: 'a' },
      { kind: 'step', id: 'a' },
      { kind: 'option', of: 'a', id: 'b/c' },
      { kind: 'option', of: 'a/b', id: 'c' },
      { kind: 'block', type: 'text', path: [1, 2] },
      { kind: 'block', type: 'text', path: [12] },
      { kind: 'section', index: 1, heading: 'a' },
      { kind: 'section', index: 2, heading: 'a' },
    ]
    expect(new Set(same.map(itemKey)).size).toBe(same.length)
    // What isn't an item reads as none.
    for (const bad of [null, 'summary', [], {}, { kind: 'status' }, { kind: 'question' }, { kind: 'option', id: 'a' }, { kind: 'block', type: 'text' }, { kind: 'section', index: '1', heading: 'a' }]) {
      expect(readItem(bad), JSON.stringify(bad)).toBeUndefined()
    }
  })

  it('name_cut_to_white_space_gives_way_to_the_stand_in', () => {
    const far = `${' '.repeat(500)}Far in`
    const [question, option] = infos({
      type: 'options',
      data: { questions: [{ id: 'q', title: far, options: [{ id: 'a', name: `${' '.repeat(499)}ab` }] }] },
      state: {},
    })
    // Its first 500 characters are blank, and a blank quote is refused.
    expect(question?.name).toBe('Far in')
    expect(nameOf(far, () => question)).toBe('Far in')
    // One character of it is enough of a name.
    expect(option?.name).toBe(`${' '.repeat(499)}a`)
  })

  it('markdown_names_and_parts_are_the_text_as_drawn', () => {
    // A name that stands in for a missing one is what you see, not its Markdown source.
    const [summary, block] = infos({
      type: 'blocks',
      data: {
        summary: 'Read **both** runs, see [the log](https://example.com/log).',
        blocks: [{ type: 'text', body: '## Results\n\n- One\n- `two`\n\n```sh\nrun --keep a\n```\n' }],
      },
      state: {},
    })
    expect(summary?.name).toBe('Read both runs, see the log.')
    expect(summary?.parts).toEqual({ summary: 'Read both runs, see the log.' })
    expect(block?.parts.body).toBe('ResultsOnetworun --keep a')
  })
})
