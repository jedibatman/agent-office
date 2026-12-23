import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { OwnerStatus } from '../types'
import AgentDot from './AgentDot.vue'

const NOW = 1_800_000_000_000
const HOUR = 3_600_000

/** An idle session with no wait for an hour, with `more` changed. */
const owner = (more: Partial<OwnerStatus> = {}): OwnerStatus => ({
  label: 'alpha',
  turn: 'idle',
  last_hook_ms: NOW - HOUR,
  run_open: false,
  open_label: null,
  not_listening_since_ms: NOW - HOUR,
  ...more,
})

describe('AgentDot', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.setSystemTime(NOW)
  })
  afterEach(() => {
    vi.useRealTimers()
    document.body.innerHTML = ''
  })

  it('agent_dot_names_the_page_indicator', async () => {
    const idle = 'Agent idle'
    const unheard = 'Agent idle, not listening'
    const stuck = 'Agent not listening, answer not delivered'
    // In a list: the name, repeated by the tooltip, and the mark.
    const listed: [Partial<OwnerStatus>, number, boolean, string, string][] = [
      [{}, 0, false, unheard, 'not-listening'],
      [{}, 1, false, stuck, 'undelivered'],
      [{}, 0, true, idle, 'idle'],
      [{}, 2, true, stuck, 'undelivered'],
      // A session that is listening, working or running reads the same on any page.
      [{ not_listening_since_ms: null }, 1, false, idle, 'idle'],
      [{ turn: 'busy', last_hook_ms: NOW }, 1, false, 'Agent working', 'working'],
      [{ run_open: true }, 1, true, 'Running unattended', 'running'],
    ]
    for (const [more, undelivered, closed, name, state] of listed) {
      const w = mount(AgentDot, { props: { owner: owner(more), undelivered, closed, bare: true }, attachTo: document.body })
      const mark = w.find('[role="img"]')
      expect(mark.attributes('aria-label')).toBe(name)
      expect(mark.classes()).toEqual(['agent-dot', state])
      expect(mark.text()).toBe('')
      await w.find('.tip-anchor').trigger('pointerenter')
      await w.find('.tip-anchor').trigger('pointermove', { screenX: 7, screenY: 7 })
      await vi.advanceTimersByTimeAsync(150)
      expect(w.find('.tip').text()).toBe(name)
      w.unmount()
      // The next one's pointer must move to somewhere new.
      document.dispatchEvent(new MouseEvent('pointermove', { screenX: 1, screenY: 1, bubbles: true }))
    }

    // In the page header: the words. It never gives `closed`, so a closed page says it too.
    const words = (more: Partial<OwnerStatus>, undelivered: number) =>
      mount(AgentDot, { props: { owner: owner(more), undelivered } }).text()
    expect(words({}, 0)).toBe('Idle, not listening')
    expect(words({}, 1)).toBe('Not listening, answer not delivered')
    expect(words({ not_listening_since_ms: null }, 1)).toBe('Idle')
    expect(words({ turn: 'busy', last_hook_ms: NOW }, 1)).toBe('Working')
  })
})
