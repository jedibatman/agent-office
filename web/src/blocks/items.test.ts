import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { blocksData } from '../pages/defaults'
import { isContentBlock } from './items'

const CONTENT = ['text', 'callout', 'table', 'code', 'diff', 'image']
const OTHERS = ['group', 'choice', 'multi', 'field', 'number', 'date', 'toggle', 'rows']

describe('content blocks', () => {
  it('content_blocks_are_one_list', () => {
    // One list (add-code-blocks D22): every content type, and nothing else.
    const raw = [
      { type: 'text', body: 'x' },
      { type: 'callout', tone: 'info', body: 'x' },
      { type: 'table', columns: ['A'], rows: [] },
      { type: 'code', language: 'rust', source: 'fn main() {}' },
      { type: 'diff', patch: '+a\n' },
      { type: 'image', images: [{ asset: 'a'.repeat(64), alt: 'x' }] },
      { type: 'group', title: 'G', blocks: [{ type: 'text', body: 'x' }] },
      { type: 'choice', id: 'c', label: 'C', options: [] },
      { type: 'multi', id: 'm', label: 'M', options: [] },
      { type: 'field', id: 'f', label: 'F' },
      { type: 'number', id: 'n', label: 'N' },
      { type: 'date', id: 'd', label: 'D' },
      { type: 'toggle', id: 't', label: 'T' },
      { type: 'rows', id: 'r', label: 'R', columns: ['A'], rows: [], choices: ['K'] },
    ]
    const blocks = blocksData({ blocks: raw }).blocks
    expect(blocks.map((b) => b.type)).toEqual([...CONTENT, ...OTHERS])
    expect(blocks.filter(isContentBlock).map((b) => b.type)).toEqual(CONTENT)
    // The places that once kept their own list read this one: no line names two content types.
    for (const file of ['showIf.ts', 'values.ts', 'BlocksPage.vue', 'BlockList.vue']) {
      const text = readFileSync(join(process.cwd(), 'src/blocks', file), 'utf8')
      for (const line of text.split('\n')) {
        const named = CONTENT.filter((t) => line.includes(`'${t}'`))
        expect(named.length, `${file}: ${line.trim()}`).toBeLessThan(2)
      }
    }
  })
})
