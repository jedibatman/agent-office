import { describe, expect, it } from 'vitest'
import { blocksData } from '../pages/defaults'
import { visibleInputs } from './showIf'
import { effectiveValues } from './values'

const opts = [
  { id: 'a', name: 'A', recommended: true },
  { id: 'b', name: 'B' },
]

const PAGE = blocksData({
  blocks: [
    { type: 'choice', id: 'pick', label: 'Pick', options: opts },
    { type: 'multi', id: 'tags', label: 'Tags', options: opts },
    { type: 'number', id: 'n', label: 'N', min: 1, max: 50, default: 10 },
    { type: 'date', id: 'd', label: 'D', default: '2026-12-06' },
    { type: 'toggle', id: 't', label: 'T', default: true, optional: true },
    { type: 'number', id: 'epochs', label: 'Epochs', showIf: { input: 't', equals: true } },
    {
      type: 'group',
      title: 'G',
      blocks: [{ type: 'field', id: 'f', label: 'F' }],
    },
  ],
})

describe('effective values', () => {
  it('effective_values_fill_defaults_only_where_unstaged', () => {
    // Nothing staged: number, date and toggle defaults, never choice or multi.
    expect(effectiveValues(PAGE.blocks, {})).toEqual({ n: 10, d: '2026-12-06', t: true })
    expect(effectiveValues(PAGE.blocks, undefined)).toEqual({ n: 10, d: '2026-12-06', t: true })

    // Staged values win, keyed `i:<id>` in, by input id out; keys for no input are left out.
    expect(
      effectiveValues(PAGE.blocks, { 'i:n': 20, 'i:t': false, 'i:f': 'x', 'i:pick': 'b', 'i:gone': 1, 'q:n': 5 }),
    ).toEqual({ n: 20, d: '2026-12-06', t: false, f: 'x', pick: 'b' })

    // An input you cleared, staged as null, stays blank: its default does not come back.
    const cleared = effectiveValues(PAGE.blocks, { 'i:t': null, 'i:n': null })
    expect(cleared).toEqual({ n: null, d: '2026-12-06', t: null })

    // A toggle default reveals the input its showIf names; clearing it hides that input.
    expect(visibleInputs(PAGE.blocks, effectiveValues(PAGE.blocks, {}), {}).has('epochs')).toBe(true)
    expect(visibleInputs(PAGE.blocks, cleared, {}).has('epochs')).toBe(false)
    expect(visibleInputs(PAGE.blocks, {}, {}).has('epochs')).toBe(false)
  })
})
