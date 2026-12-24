import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { ICONS } from '../icons/map'
import AgentMark from './AgentMark.vue'
import type { Indicator } from './indicator'

const draw = (state: Indicator) => mount(AgentMark, { props: { state } })
/** The paths an icon in the map draws. */
const paths = (name: keyof typeof ICONS) => ICONS[name].map(([, attrs]) => attrs.d)

describe('AgentMark', () => {
  it('agent_mark_draws_the_dot_the_icon_or_the_warning', () => {
    for (const state of ['running', 'working', 'idle'] as const) {
      const w = draw(state)
      expect(w.findAll('.dot'), state).toHaveLength(1)
      expect(w.findAll('svg'), state).toHaveLength(0)
    }

    const plain = draw('not-listening')
    expect(plain.findAll('.dot')).toHaveLength(0)
    expect(plain.findAll('svg').map((s) => s.attributes('width'))).toEqual(['16'])
    expect(plain.findAll('path').map((p) => p.attributes('d'))).toEqual(paths('not-listening'))

    // The warning is drawn after the icon, so it lies over it.
    const stuck = draw('undelivered')
    expect(stuck.findAll('.dot')).toHaveLength(0)
    expect(stuck.findAll('svg').map((s) => s.attributes('width'))).toEqual(['16', '12'])
    expect(stuck.findAll('path').map((p) => p.attributes('d'))).toEqual([...paths('not-listening'), ...paths('undelivered')])

    // Its words or its name are beside it: the mark itself says nothing.
    for (const state of ['running', 'working', 'idle', 'not-listening', 'undelivered'] as const) {
      expect(draw(state).element.getAttribute('aria-hidden'), state).toBe('true')
      expect(draw(state).text(), state).toBe('')
    }
  })
})
