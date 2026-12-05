import { afterEach, describe, expect, it, vi } from 'vitest'
import { LAYOUT_KEY, layout, readLayout, setLayout } from './layout'

afterEach(() => {
  vi.restoreAllMocks()
  setLayout('list')
  localStorage.clear()
})

describe('layout', () => {
  it('layout_reads_unknown_value_as_list', () => {
    expect(LAYOUT_KEY).toBe('ao-layout')
    localStorage.removeItem(LAYOUT_KEY)
    expect(readLayout()).toBe('list')
    for (const value of ['', 'grid', 'Cards', 'list']) {
      localStorage.setItem(LAYOUT_KEY, value)
      expect(readLayout(), value).toBe('list')
    }
    localStorage.setItem(LAYOUT_KEY, 'cards')
    expect(readLayout()).toBe('cards')
    // Private mode or a blocked storage: the first visit's layout.
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new DOMException('blocked', 'SecurityError')
    })
    expect(readLayout()).toBe('list')
  })

  it('layout_saves_choice', () => {
    expect(layout.value).toBe('list')
    setLayout('cards')
    expect(layout.value).toBe('cards')
    expect(localStorage.getItem(LAYOUT_KEY)).toBe('cards')
    setLayout('list')
    expect(localStorage.getItem(LAYOUT_KEY)).toBe('list')

    // A storage that won't take it keeps the choice in memory, without an error.
    const write = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('full', 'QuotaExceededError')
    })
    expect(() => setLayout('cards')).not.toThrow()
    expect(write).toHaveBeenCalledWith(LAYOUT_KEY, 'cards')
    expect(layout.value).toBe('cards')
  })
})
