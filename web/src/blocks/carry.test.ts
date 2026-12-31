import { describe, expect, it } from 'vitest'
import { carryOver } from '../answer/carry'
import { fresh } from '../answer/staged'
import type { Staged } from '../answer/types'
import { blocksData } from '../pages/defaults'
import type { BlocksData } from '../pages/shapes'
import { clearInput, pickOther, setInput, setNote, setOther, setRowNote } from '../pages/stage'
import { effectiveValues } from './values'

const OPTS = [
  { id: 'a', name: 'A' },
  { id: 'b', name: 'B' },
]

/**
 * Version 1: an input before a group; in group `g` an input, a table, a
 * choice after it and a nested group; then another group, and inputs at the
 * end of the page. Each case edits a copy.
 */
const base = () => ({
  blocks: [
    { type: 'number', id: 'first', label: 'First', min: 0, max: 10, default: 5 },
    {
      type: 'group',
      id: 'g',
      title: 'Runs',
      blocks: [
        { type: 'field', id: 'before', label: 'Before' },
        { type: 'table', id: 'runs', columns: ['Run'], rows: [['a']] },
        { type: 'choice', id: 'after', label: 'After', options: OPTS, other: true },
        { type: 'group', id: 'inner', title: 'Inner', blocks: [{ type: 'toggle', id: 'nested', label: 'Nested', default: true }] },
      ],
    },
    {
      type: 'group',
      id: 'h',
      title: 'Later',
      blocks: [
        { type: 'text', body: 'Read this' },
        { type: 'field', id: 'elsewhere', label: 'Elsewhere' },
      ],
    },
    { type: 'toggle', id: 'more', label: 'More', optional: true },
    { type: 'number', id: 'hidden', label: 'Hidden', showIf: { input: 'more', equals: true } },
    {
      type: 'rows',
      id: 'rows',
      label: 'Rows',
      columns: ['Step'],
      rows: [
        { id: 'r1', cells: [1] },
        { id: 'r2', cells: [2] },
      ],
      choices: ['Keep', 'Drop'],
      note: true,
    },
  ],
})

type Raw = ReturnType<typeof base>
// Loosely typed access to the raw blocks a case edits.
type AnyBlock = Record<string, unknown> & { blocks: AnyBlock[] }
const at = (raw: Raw, ...path: number[]): AnyBlock =>
  path.reduce<AnyBlock>((b, i) => b.blocks[i]!, raw as unknown as AnyBlock)

/** Version 2: a copy of version 1 with `edit` applied. */
function v2(edit: (raw: Raw) => void): BlocksData {
  const raw = base()
  edit(raw)
  return blocksData(raw)
}

const V1 = blocksData(base())

/** A value on every input of version 1 but `more` (so `hidden` is hidden), and the page note. */
function staged(): Staged {
  let s = fresh('blocks', V1, 1)
  s = setInput(s, 'i:first', 7)
  s = setInput(s, 'i:before', 'Early')
  s = setInput(s, 'i:after', 'b')
  s = setInput(s, 'i:nested', false)
  s = setInput(s, 'i:elsewhere', 'Far')
  s = setInput(s, 'i:hidden', 3)
  s = setInput(s, 'i:rows', { r1: { choice: 'Keep', note: 'Good' } })
  return setNote(s, 'page', 'Thanks')
}

describe('block carry-over', () => {
  it('pending_row_note_carries_with_its_rows_value', () => {
    // A note typed before its row's pick waits in the value; an unchanged version keeps both rows, unmarked.
    let s = setInput(fresh('blocks', V1, 1), 'i:rows', { r1: { choice: 'Keep' } })
    s = setRowNote(s, 'i:rows', 'r2', 'later')
    const carried = carryOver(s, blocksData(base()), 2)
    expect(carried.staged.inputs?.['i:rows']).toEqual({ r1: { choice: 'Keep' }, r2: { choice: '', note: 'later' } })
    expect(carried.marks).toEqual({})
  })

  it('carry_blocks_follows_the_rule', () => {
    const s = staged()
    // Nothing changed: every value carries, hidden ones too (`hidden` is hidden: `more` is unset),
    // and the outline is the new version's.
    const same = carryOver(s, V1, 2)
    expect(same.marks).toEqual({})
    expect(same.staged.inputs).toEqual(s.inputs)
    expect(same.staged.notes).toEqual({ page: 'Thanks' })
    expect(same.staged.outline).toEqual(fresh('blocks', V1, 2).outline)
    expect(same.staged.version).toBe(2)

    // A changed input's bounds: its value is cleared, it is marked Changed and is back at its default.
    const bounds = carryOver(s, v2((r) => (at(r, 0).max = 20)), 2)
    expect(bounds.marks).toEqual({ 'i:first': 'changed' })
    expect(Object.keys(bounds.staged.inputs!)).not.toContain('i:first')
    expect(effectiveValues(v2((r) => (at(r, 0).max = 20)).blocks, bounds.staged.inputs).first).toBe(5)
    expect(bounds.staged.inputs!['i:before']).toBe('Early')

    // A changed showIf is a changed input.
    const shown = carryOver(s, v2((r) => (at(r, 4).showIf = { input: 'more', equals: false })), 2)
    expect(shown.marks).toEqual({ 'i:hidden': 'changed' })
    expect(Object.keys(shown.staged.inputs!)).not.toContain('i:hidden')

    // A group's own title is marked, and clears nothing.
    const titled = carryOver(s, v2((r) => (at(r, 1).title = 'All runs')), 2)
    expect(titled.marks).toEqual({ 'c:g': 'changed' })
    expect(titled.staged.inputs).toEqual(s.inputs)

    // A changed table clears the inputs after it in its group, nested groups included,
    // but not those before it or in other groups.
    const table = carryOver(s, v2((r) => (at(r, 1, 1).rows = [['a'], ['b']])), 2)
    expect(table.marks).toEqual({ 'c:runs': 'changed' })
    expect(Object.keys(table.staged.inputs!).sort()).toEqual(['i:before', 'i:elsewhere', 'i:first', 'i:hidden', 'i:rows'])
    // Cleared inputs are back at their default.
    const tableData = v2((r) => (at(r, 1, 1).rows = [['a'], ['b']]))
    expect(effectiveValues(tableData.blocks, table.staged.inputs).nested).toBe(true)
    // Other text on a cleared input goes with it; the page note stays.
    const withOther = setOther(pickOther(s, 'i:after'), 'i:after', 'Neither')
    expect(carryOver(withOther, tableData, 2).staged.other).toEqual({})
    expect(carryOver(withOther, V1, 2).staged.other).toEqual({ 'i:after': 'Neither' })
    expect(table.staged.notes).toEqual({ page: 'Thanks' })

    // A removed content block clears what followed it in the old version, in the same group.
    const removed = carryOver(s, v2((r) => at(r, 1).blocks.splice(1, 1)), 2)
    expect(removed.marks).toEqual({})
    expect(Object.keys(removed.staged.inputs!).sort()).toEqual(['i:before', 'i:elsewhere', 'i:first', 'i:hidden', 'i:rows'])
    // A removed unnamed text in another group clears only what followed it there.
    const untexted = carryOver(s, v2((r) => at(r, 2).blocks.splice(0, 1)), 2)
    expect(Object.keys(untexted.staged.inputs!)).not.toContain('i:elsewhere')
    expect(Object.keys(untexted.staged.inputs!)).toContain('i:after')

    // A new input is marked New and has no value: it starts at its default.
    const added = v2((r) => r.blocks.push({ type: 'number', id: 'extra', label: 'Extra', default: 2 } as never))
    const add = carryOver(s, added, 2)
    expect(add.marks).toEqual({ 'i:extra': 'new' })
    expect(add.staged.inputs).toEqual(s.inputs)
    expect(effectiveValues(added.blocks, add.staged.inputs).extra).toBe(2)

    // A rows input that drops a row loses its value whole, even when the dropped row had no pick.
    const dropped = carryOver(s, v2((r) => (at(r, 5).rows as unknown[]).splice(1, 1)), 2)
    expect(dropped.marks).toEqual({ 'i:rows': 'changed' })
    expect(Object.keys(dropped.staged.inputs!)).not.toContain('i:rows')

    // A value no longer valid for its unchanged input (here a stored one) is cleared, and its input marked Changed.
    const bad = carryOver(setInput(setInput(s, 'i:first', 'ten'), 'i:rows', { r9: { choice: 'Keep' } }), V1, 2)
    expect(bad.marks).toEqual({ 'i:first': 'changed', 'i:rows': 'changed' })
    expect(Object.keys(bad.staged.inputs!)).not.toContain('i:first')
    // Work in progress is still valid: a required rows input with some rows picked carries.
    const required = v2((r) => (at(r, 5).optional = false))
    const oneRow = setInput(fresh('blocks', required, 1), 'i:rows', { r1: { choice: 'Drop' } })
    expect(carryOver(oneRow, required, 2).staged.inputs).toEqual({ 'i:rows': { r1: { choice: 'Drop' } } })

    // A cleared input (null) carries while its input is unchanged, so its default stays away…
    const cleared = clearInput(s, 'i:first')
    expect(carryOver(cleared, V1, 2).staged.inputs!['i:first']).toBeNull()
    // …but not onto a changed input, which starts at its default again.
    const clearedChanged = carryOver(cleared, v2((r) => (at(r, 0).max = 20)), 2)
    expect(Object.keys(clearedChanged.staged.inputs!)).not.toContain('i:first')

    // Without an outline, values carry by their input's definition only: nothing is cleared for context.
    const noOutline = { ...s }
    delete noOutline.outline
    expect(carryOver(noOutline, tableData, 2).staged.inputs).toEqual(s.inputs)
  })

  it('changed_code_block_clears_following_inputs', () => {
    // A code block is content: a changed source clears the values after it, as a changed table does.
    const withCode = (source: string) => {
      const raw = base() as unknown as { blocks: AnyBlock[] }
      raw.blocks[1]!.blocks.splice(2, 0, { type: 'code', id: 'cmd', language: 'sh', source } as unknown as AnyBlock)
      return blocksData(raw)
    }
    let s = fresh('blocks', withCode('make test\n'), 1)
    s = setInput(s, 'i:before', 'Early')
    s = setInput(s, 'i:after', 'b')
    s = setInput(s, 'i:elsewhere', 'Far')
    const same = carryOver(s, withCode('make test\n'), 2)
    expect(same.staged.inputs).toEqual(s.inputs)
    expect(same.marks).toEqual({})
    const changed = carryOver(s, withCode('make check\n'), 2)
    expect(changed.staged.inputs).toEqual({ 'i:before': 'Early', 'i:elsewhere': 'Far' })
    expect(changed.marks['c:cmd']).toBe('changed')
  })

  it('changed_image_block_clears_following_inputs', () => {
    // An image block is content too: another picture under the same words asks again.
    const withImage = (asset: string, caption?: string) => {
      const raw = base() as unknown as { blocks: AnyBlock[] }
      const block = { type: 'image', id: 'shot', caption, images: [{ asset: asset.repeat(64), alt: 'The panel' }] }
      raw.blocks[1]!.blocks.splice(2, 0, block as unknown as AnyBlock)
      return blocksData(raw)
    }
    let s = fresh('blocks', withImage('a'), 1)
    s = setInput(s, 'i:before', 'Early')
    s = setInput(s, 'i:after', 'b')
    s = setInput(s, 'i:elsewhere', 'Far')
    const same = carryOver(s, withImage('a'), 2)
    expect(same.staged.inputs).toEqual(s.inputs)
    expect(same.marks).toEqual({})
    for (const next of [withImage('b'), withImage('a', 'A caption')]) {
      const changed = carryOver(s, next, 2)
      expect(changed.staged.inputs).toEqual({ 'i:before': 'Early', 'i:elsewhere': 'Far' })
      expect(changed.marks).toEqual({ 'c:shot': 'changed' })
    }
  })

  it('block_changes_are_marked', () => {
    const s = staged()
    const next = v2((r) => {
      at(r, 2, 0).body = 'Read this first'
      r.blocks.push({ type: 'field', id: 'added', label: 'Added' } as never)
    })
    const out = carryOver(s, next, 2)
    // The new input is New, the reworded text Changed, and nothing else is marked.
    expect(out.marks).toEqual({ 'i:added': 'new', 'c:c:h/0': 'changed' })
    // The reworded text clears the input after it in its group, and only that one.
    expect(Object.keys(out.staged.inputs!).sort()).toEqual(['i:after', 'i:before', 'i:first', 'i:hidden', 'i:nested', 'i:rows'])
  })
})
