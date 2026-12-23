import { expect, it } from 'vitest'
import { forgetPill, pageNotes, pillHidden } from './pillHidden'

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
