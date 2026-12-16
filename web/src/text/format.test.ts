import { describe, expect, it } from 'vitest'
import { clockTime, localDate, shortDate, shortTime } from './format'

describe('format', () => {
  it('dates_are_m_d_yyyy', () => {
    expect(shortDate('2026-12-09')).toBe('12/9/2026')
    expect(shortDate('soon')).toBe('soon')
  })

  it('local_dates_are_m_d_yyyy', () => {
    expect(localDate(new Date(2026, 11, 3, 0, 5).getTime())).toBe('12/3/2026')
    expect(localDate(new Date(2026, 0, 31, 23, 59).getTime())).toBe('1/31/2026')
  })

  it('times_use_am_and_pm', () => {
    expect(shortTime(new Date(2026, 11, 3, 0, 5).getTime())).toBe('12/3/2026 12:05 am')
    expect(shortTime(new Date(2026, 11, 3, 9, 30).getTime())).toBe('12/3/2026 9:30 am')
    expect(shortTime(new Date(2026, 11, 3, 12, 0).getTime())).toBe('12/3/2026 12:00 pm')
    expect(shortTime(new Date(2026, 11, 3, 16, 10).toISOString())).toBe('12/3/2026 4:10 pm')
    expect(shortTime('not a time')).toBe('not a time')
  })

  it('clock_times_are_h_mm_am_pm', () => {
    expect(clockTime(new Date(2026, 11, 3, 0, 5).getTime())).toBe('12:05 am')
    expect(clockTime(new Date(2026, 11, 3, 9, 30).getTime())).toBe('9:30 am')
    expect(clockTime(new Date(2026, 11, 3, 12, 0).getTime())).toBe('12:00 pm')
    expect(clockTime(new Date(2026, 11, 3, 16, 10).getTime())).toBe('4:10 pm')
  })
})
