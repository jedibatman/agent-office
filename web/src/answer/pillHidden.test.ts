import { expect, it, vi } from 'vitest'
import { forgetPill, pageNotes, pillHidden } from './pillHidden'

/** What the module asks to hold a reload for. */
const holds = vi.hoisted(() => [] as { kind: string; fn: () => boolean }[])
vi.mock('../update/reload', () => ({ holdReload: (kind: string, fn: () => boolean) => holds.push({ kind, fn }) }))

it('forget_pill_drops_one_page_alone', () => {
  const notes = { known: new Set<string>(), candidates: [], waiting: [], arrivals: 0 }
  for (const key of ['plan:1', 'plan:2', 'plan-b:1']) {
    pageNotes.set(key, notes)
    pillHidden.set(key, 0)
  }
  forgetPill('plan')
  expect([...pageNotes.keys()]).toEqual(['plan-b:1'])
  expect([...pillHidden.keys()]).toEqual(['plan-b:1'])
})

it('a_page_with_an_ask_holds_the_reload', () => {
  pageNotes.clear()
  const [hold] = holds
  // Checked on a screen change too: the notes are what outlasts one.
  expect([holds.length, hold?.kind]).toEqual([1, 'unsent'])
  expect(hold?.fn()).toBe(false)
  pageNotes.set('plan:1', { known: new Set<string>(), candidates: [], waiting: [], arrivals: 0 })
  expect(hold?.fn()).toBe(true)
  forgetPill('plan')
  expect(hold?.fn()).toBe(false)
})
