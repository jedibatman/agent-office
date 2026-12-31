import { describe, expect, it } from 'vitest'
import { fresh } from '../answer/staged'
import type { Staged } from '../answer/types'
import { blocksData } from '../pages/defaults'
import type { BlockInput, BlocksData } from '../pages/shapes'
import { checkValue, firstProblem } from './validate'

const opts = (...ids: string[]) => ids.map((id) => ({ id, name: id.toUpperCase() }))

/** One input, read as the page view reads it. */
const input = (raw: Record<string, unknown>) =>
  blocksData({ blocks: [{ id: 'x', label: 'X', ...raw }] }).blocks[0] as BlockInput

const staged = (data: BlocksData, inputs: Staged['inputs'], other: Record<string, string> = {}): Staged => ({
  ...fresh('blocks', data, 1),
  inputs,
  other,
})

describe('block checks', () => {
  it('check_value_follows_the_answer_rules', () => {
    // Blank counts as absent: no problem here, whatever the input.
    for (const type of ['choice', 'multi', 'field', 'number', 'date', 'toggle', 'rows']) {
      const i = input({ type, options: opts('a'), columns: ['C'], rows: [{ id: 'r', cells: ['c'] }], choices: ['Keep'] })
      for (const blank of [undefined, null, '', [], {}]) expect(checkValue(i, blank), `${type} ${JSON.stringify(blank)}`).toBeUndefined()
    }

    // choice: a listed option id.
    const choice = input({ type: 'choice', options: opts('a', 'b') })
    expect(checkValue(choice, 'a')).toBeUndefined()
    expect(checkValue(choice, 'c')).toBe('Pick one of the listed options.')
    expect(checkValue(choice, 1)).toBe('Pick one of the listed options.')

    // multi: distinct listed ids, min to max of them (max defaults to the option count).
    const multi = input({ type: 'multi', options: opts('a', 'b', 'c', 'd'), min: 2, max: 3 })
    expect(checkValue(multi, ['a', 'b'])).toBeUndefined()
    expect(checkValue(multi, ['a'])).toBe('Pick at least 2.')
    expect(checkValue(multi, ['a', 'b', 'c', 'd'])).toBe('Pick at most 3.')
    expect(checkValue(multi, ['a', 'a'])).toBe('Pick from the listed options.')
    expect(checkValue(multi, ['a', 'z'])).toBe('Pick from the listed options.')
    expect(checkValue(multi, 'a')).toBe('Pick from the listed options.')
    expect(checkValue(input({ type: 'multi', options: opts('a', 'b') }), ['a', 'b'])).toBeUndefined()

    // field: text of at most maxLength code points.
    const field = input({ type: 'field', maxLength: 3 })
    expect(checkValue(field, 'abc')).toBeUndefined()
    expect(checkValue(field, '😀😀😀')).toBeUndefined() // 3 code points, 6 UTF-16 units
    expect(checkValue(field, 'abcd')).toBe('Use at most 3 characters.')
    expect(checkValue(field, 7)).toBe('Enter text.')
    expect(checkValue(input({ type: 'field' }), 'x'.repeat(4001))).toBe('Use at most 4,000 characters.')

    // number: finite, within bounds, on a step from min (or 0); 10 and 10.0 alike.
    const num = input({ type: 'number', min: 1, max: 50, step: 1 })
    expect(checkValue(num, 10)).toBeUndefined()
    expect(checkValue(num, 10.0)).toBeUndefined()
    expect(checkValue(num, 60)).toBe('Use a number from 1 to 50.')
    expect(checkValue(num, 0)).toBe('Use a number from 1 to 50.')
    expect(checkValue(num, 2.5)).toBe('Use steps of 1 from 1.')
    expect(checkValue(num, '10')).toBe('Enter a number.')
    expect(checkValue(num, Number.NaN)).toBe('Enter a number.')
    expect(checkValue(input({ type: 'number', min: 0 }), -1)).toBe('Use a number of 0 or more.')
    expect(checkValue(input({ type: 'number', max: 0 }), 1)).toBe('Use a number of 0 or less.')
    // The step tolerance: 0.1 + 0.2 is on a 0.1 step.
    expect(checkValue(input({ type: 'number', step: 0.1 }), 0.1 + 0.2)).toBeUndefined()
    expect(checkValue(input({ type: 'number', step: 0.5 }), 0.75)).toBe('Use steps of 0.5 from 0.')
    // Steps count from min.
    const fromMin = input({ type: 'number', min: 1, step: 2 })
    expect(checkValue(fromMin, 3)).toBeUndefined()
    expect(checkValue(fromMin, 2)).toBe('Use steps of 2 from 1.')
    // Within ±1e15.
    expect(checkValue(input({ type: 'number' }), 1e15)).toBeUndefined()
    expect(checkValue(input({ type: 'number' }), 2e15)).toBe('That number is too large.')
    expect(checkValue(input({ type: 'number' }), -2e15)).toBe('That number is too large.')

    // date: a real calendar date within bounds.
    const date = input({ type: 'date', min: '2026-01-01', max: '2026-12-31' })
    expect(checkValue(date, '2026-02-28')).toBeUndefined()
    expect(checkValue(date, '2026-02-31')).toBe('Enter a real date.')
    expect(checkValue(date, '2026-2-3')).toBe('Enter a real date.')
    expect(checkValue(date, '2027-01-01')).toBe('Pick a date from 2026-01-01 to 2026-12-31.')
    expect(checkValue(input({ type: 'date' }), '2028-02-29')).toBeUndefined()
    expect(checkValue(input({ type: 'date' }), '2100-02-29')).toBe('Enter a real date.')
    expect(checkValue(input({ type: 'date', min: '2026-06-01' }), '2026-05-31')).toBe('Pick a date on or after 2026-06-01.')
    expect(checkValue(input({ type: 'date', max: '2026-06-01' }), '2026-06-02')).toBe('Pick a date on or before 2026-06-01.')

    // toggle: a boolean.
    const toggle = input({ type: 'toggle' })
    expect(checkValue(toggle, false)).toBeUndefined()
    expect(checkValue(toggle, 'yes')).toBe('Choose yes or no.')

    // rows: known rows, listed choices, notes only when on and within 4,000 code points.
    const rowsDef = {
      type: 'rows',
      columns: ['Step'],
      rows: [
        { id: 's1', cells: [1] },
        { id: 's2', cells: [2] },
      ],
      choices: ['Keep', 'Drop'],
    }
    const rows = input(rowsDef)
    const both = { s1: { choice: 'Keep' }, s2: { choice: 'Drop' } }
    expect(checkValue(rows, both)).toBeUndefined()
    // Required: a missing row is a value problem.
    expect(checkValue(rows, { s1: { choice: 'Keep' } })).toBe('Pick for every row.')
    expect(checkValue(input({ ...rowsDef, optional: true }), { s1: { choice: 'Keep' } })).toBeUndefined()
    // A note waiting for its row's pick is refused by name, optional or not.
    expect(checkValue(input({ ...rowsDef, optional: true }), { s1: { choice: '', note: 'later' } })).toBe('Pick for each row you noted.')
    expect(checkValue(rows, { ...both, s3: { choice: 'Keep' } })).toBe('Pick only for the rows listed.')
    expect(checkValue(rows, { ...both, s2: { choice: 'Maybe' } })).toBe('Pick one of the listed choices for each row.')
    expect(checkValue(rows, ['Keep'])).toBe('Pick for each row.')
    expect(checkValue(rows, { ...both, s1: { choice: 'Keep', note: 'why' } })).toBe('This takes no row notes.')
    const noted = input({ ...rowsDef, note: true })
    expect(checkValue(noted, { ...both, s1: { choice: 'Keep', note: 'why' } })).toBeUndefined()
    expect(checkValue(noted, { ...both, s1: { choice: 'Keep', note: '😀'.repeat(4001) } })).toBe(
      'Keep each row note to 4,000 characters.',
    )
    // A blank row note is left out, as the payload leaves it out.
    expect(checkValue(rows, { ...both, s1: { choice: 'Keep', note: '  ' } })).toBeUndefined()
  })

  it('first_problem_is_in_reading_order', () => {
    const page = blocksData({
      blocks: [
        { type: 'toggle', id: 'more', label: 'More?', default: false },
        // Hidden while More? is off: never counts, required or badly valued.
        { type: 'field', id: 'hidden', label: 'Hidden', showIf: { input: 'more', equals: true } },
        { type: 'number', id: 'epochs', label: 'Epochs', max: 50, showIf: { input: 'more', equals: false } },
        { type: 'group', title: 'Later', folded: true, blocks: [{ type: 'field', id: 'why', label: 'Why' }] },
        { type: 'choice', id: 'keep', label: 'Keep', other: true, options: opts('a', 'b') },
      ],
    })

    // A bad number before an unanswered required field inside a folded group gives the number.
    let s = staged(page, { 'i:epochs': 60 })
    let p = firstProblem(page.blocks, s)
    expect(p?.input.id).toBe('epochs')
    expect(p?.message).toBe('Use a number of 50 or less.')

    // Then the field in the folded group.
    s = staged(page, { 'i:epochs': 5 })
    p = firstProblem(page.blocks, s)
    expect(p?.input.id).toBe('why')
    expect(p?.message).toBe('Fill this in.')

    // A required choice with Other on asks for a pick or Other text; Other picked needs its text.
    s = staged(page, { 'i:epochs': 5, 'i:why': 'Because' }, { 'i:keep': '  ' })
    p = firstProblem(page.blocks, s)
    expect(p?.input.id).toBe('keep')
    expect(p?.message).toBe('Say what you want.')
    expect(firstProblem(page.blocks, staged(page, { 'i:epochs': 5, 'i:why': 'Because' }))?.message).toBe('Pick one, or say what you want.')
    expect(firstProblem(page.blocks, staged(page, { 'i:epochs': 5, 'i:why': 'Because' }, { 'i:keep': 'C' }))).toBeUndefined()
    expect(firstProblem(page.blocks, staged(page, { 'i:epochs': 5, 'i:why': 'B' }, { 'i:keep': 'x'.repeat(4001) }))?.message).toBe(
      'Keep it to 4,000 characters.',
    )

    // With More? on, the hidden field shows and is required; the bad number is hidden and never counts.
    s = staged(page, { 'i:more': true, 'i:epochs': 60, 'i:why': 'Because', 'i:keep': 'a' })
    p = firstProblem(page.blocks, s)
    expect(p?.input.id).toBe('hidden')

    // Everything answered: no problem. Staged values are read through the defaults (More? off by default).
    expect(firstProblem(page.blocks, staged(page, { 'i:why': 'Because', 'i:keep': 'a' }))?.input.id).toBe('epochs')
    expect(firstProblem(page.blocks, staged(page, { 'i:epochs': 5, 'i:why': 'Because', 'i:keep': 'a' }))).toBeUndefined()

    // A cleared required toggle (null) is named, not read as its default.
    expect(firstProblem(page.blocks, staged(page, { 'i:more': null, 'i:why': 'B', 'i:keep': 'a' }))).toMatchObject({
      input: { id: 'more' },
      message: 'Choose yes or no.',
    })
  })
})
