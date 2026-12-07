// @vitest-environment node
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { blocksData } from '../pages/defaults'
import type { BlockValue } from '../pages/shapes'
import { visibleInputs } from './showIf'

const FIXTURE = fileURLToPath(new URL('../../../crates/ao-core/tests/fixtures/show_if_cases.json', import.meta.url))

interface Case {
  name: string
  blocks: unknown[]
  values: Record<string, BlockValue>
  other?: Record<string, string>
  visible: string[]
}

describe('show-if', () => {
  it('show_if_matches_shared_cases', () => {
    const fixture = JSON.parse(readFileSync(FIXTURE, 'utf8')) as { about: string; cases: Case[] }
    expect(typeof fixture.about).toBe('string')
    expect(fixture.cases.length).toBeGreaterThanOrEqual(40)
    for (const c of fixture.cases) {
      // The blocks are read as the page view reads them, defaults applied.
      const { blocks } = blocksData({ blocks: c.blocks })
      const visible = visibleInputs(blocks, c.values, c.other ?? {})
      expect([...visible].sort(), c.name).toEqual([...c.visible].sort())
    }
  })
})
