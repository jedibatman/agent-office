// @vitest-environment node
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import * as C from './constants'

const SHAPES_RS = fileURLToPath(new URL('../../../crates/ao-core/src/shapes.rs', import.meta.url))

/** `pub const NAME: type = value;` in the Rust source, value read as a number. */
function rustConstants(): Map<string, number> {
  const found = new Map<string, number>()
  for (const m of readFileSync(SHAPES_RS, 'utf8').matchAll(/pub const ([A-Z_]+): \w+ = ([^;]+);/g)) {
    const value = Number(m[2]!.replaceAll('_', ''))
    if (!Number.isNaN(value)) found.set(m[1]!, value)
  }
  return found
}

describe('block constants', () => {
  it('block_constants_match_rust', () => {
    const rust = rustConstants()
    // Design Global Constraints, MAX_ID_CHARS (the BLOCK_ID length) included.
    const names = [
      'MAX_BLOCKS',
      'MAX_INPUTS',
      'MAX_GROUP_DEPTH',
      'MAX_OPTIONS',
      'MAX_TABLE_COLUMNS',
      'MAX_TABLE_ROWS',
      'MAX_INPUT_ROWS',
      'MAX_ROW_CHOICES',
      'MAX_FIELD_CHARS',
      'MAX_LABEL_CHARS',
      'MAX_UNIT_CHARS',
      'MAX_ID_CHARS',
      'STEP_TOLERANCE',
      'MAX_NUMBER',
    ]
    const ours = Object.entries(C).filter(([, v]) => typeof v === 'number')
    expect(ours.map(([k]) => k).sort()).toEqual([...names].sort())
    for (const [name, value] of ours) {
      expect(rust.get(name), `${name} in shapes.rs`).toBe(value)
    }
    // The id pattern is the Rust character check at its length.
    expect(C.BLOCK_ID.source).toBe(`^[a-z0-9_-]{1,${rust.get('MAX_ID_CHARS')}}$`)
    expect(C.BLOCK_ID.test('a'.repeat(64))).toBe(true)
    expect(C.BLOCK_ID.test('a'.repeat(65))).toBe(false)
    expect(C.BLOCK_ID.test('Run-1')).toBe(false)
  })
})
