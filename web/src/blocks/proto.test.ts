import { afterEach, describe, expect, it } from 'vitest'
import { carryOver } from '../answer/carry'
import { buildAnswer } from '../answer/payloads'
import { fresh, loadStaged, stagedKey } from '../answer/staged'
import { readAnswer } from '../answer/submitted'
import type { Staged } from '../answer/types'
import { blocksData } from '../pages/defaults'
import { clearRow, setRowChoice, setRowNote } from '../pages/stage'
import { firstProblem } from './validate'

// A row id of `__proto__` is legal on both sides: it must stay a plain key
// everywhere a row map is built, copied, stored, carried or read back.

const PROTO = '__proto__'

const rowsData = (optional: boolean) =>
  blocksData({
    blocks: [
      {
        type: 'rows',
        id: 'r',
        label: 'Runs',
        columns: ['Run'],
        rows: [
          { id: PROTO, cells: ['P'] },
          { id: 'b', cells: ['B'] },
        ],
        choices: ['Keep', 'Drop'],
        note: true,
        optional,
      },
    ],
  })

const blank = (optional = false): Staged => fresh('blocks', rowsData(optional), 1)
const rows = (s: Staged) => s.inputs?.['i:r'] as Record<string, unknown>

afterEach(() => localStorage.clear())

describe('a __proto__ row id', () => {
  it('row_picks_keep_proto_as_a_key', () => {
    const picked = setRowChoice(blank(), 'i:r', PROTO, 'Keep')
    expect(Object.hasOwn(rows(picked), PROTO)).toBe(true)
    expect(Object.getPrototypeOf(rows(picked))).toBe(Object.prototype)
    expect(Object.keys(rows(picked))).toEqual([PROTO])
    const noted = setRowNote(picked, 'i:r', PROTO, 'Why')
    expect(JSON.parse(JSON.stringify(rows(noted)))).toEqual(JSON.parse('{"__proto__":{"choice":"Keep","note":"Why"}}'))
    // A note first waits for its pick; the pick keeps it.
    const early = setRowNote(blank(), 'i:r', PROTO, 'Later')
    expect(Object.hasOwn(rows(early), PROTO)).toBe(true)
    expect(rows(setRowChoice(early, 'i:r', PROTO, 'Drop'))[PROTO]).toEqual({ choice: 'Drop', note: 'Later' })
    // Cleared, the row goes, and with no row left the value too.
    expect(setRowNote(early, 'i:r', PROTO, '').inputs).toEqual({})
    expect(clearRow(noted, 'i:r', PROTO).inputs).toEqual({})
  })

  it('required_proto_row_submits', () => {
    const data = rowsData(false)
    const one = setRowChoice(blank(), 'i:r', 'b', 'Drop')
    expect(firstProblem(data.blocks, one)?.message).toBe('Pick for every row.')
    const both = setRowNote(setRowChoice(one, 'i:r', PROTO, 'Keep'), 'i:r', PROTO, ' Why ')
    expect(firstProblem(data.blocks, both)).toBeUndefined()
    const built = buildAnswer('blocks', data, both)
    expect(built.ok).toBe(true)
    const sent = JSON.stringify(built.ok ? built.payload : undefined)
    expect(JSON.parse(sent)).toEqual(JSON.parse('{"values":{"r":{"b":{"choice":"Drop"},"__proto__":{"choice":"Keep","note":"Why"}}}}'))
  })

  it('optional_proto_pick_is_sent', () => {
    const data = rowsData(true)
    const s = setRowChoice(blank(true), 'i:r', PROTO, 'Keep')
    const built = buildAnswer('blocks', data, s)
    expect(built.ok && JSON.stringify(built.payload)).toBe('{"values":{"r":{"__proto__":{"choice":"Keep"}}}}')
  })

  it('proto_row_survives_storage_carry_and_read_back', () => {
    const data = rowsData(false)
    const s = setRowNote(setRowChoice(setRowChoice(blank(), 'i:r', PROTO, 'Keep'), 'i:r', 'b', 'Drop'), 'i:r', PROTO, 'Why')
    // Stored and read again.
    localStorage.setItem(stagedKey('p'), JSON.stringify(s))
    const kept = loadStaged('p', 1, 'blocks')
    expect(Object.hasOwn(rows(kept!), PROTO)).toBe(true)
    expect(firstProblem(data.blocks, kept!)).toBeUndefined()
    // Carried to a new version with the same input.
    const carried = carryOver(kept!, data, 2).staged
    expect(Object.hasOwn(rows(carried), PROTO)).toBe(true)
    expect(rows(carried)[PROTO]).toEqual({ choice: 'Keep', note: 'Why' })
    // A pending note on it carries too.
    const pending = setRowNote(blank(true), 'i:r', PROTO, 'Later')
    expect(rows(carryOver(pending, rowsData(true), 2).staged)[PROTO]).toEqual({ choice: '', note: 'Later' })
    // Read back from the answer as sent.
    const built = buildAnswer('blocks', data, s)
    const payload = JSON.parse(JSON.stringify(built.ok ? built.payload : null)) as unknown
    const read = readAnswer('blocks', data, payload, 1)
    expect(Object.hasOwn(rows(read!), PROTO)).toBe(true)
    expect(firstProblem(data.blocks, read!)).toBeUndefined()
  })
})
