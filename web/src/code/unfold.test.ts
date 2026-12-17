import { describe, expect, it } from 'vitest'
import { UNFOLD_EVENT, unfoldTouched } from './unfold'

describe('unfold', () => {
  it('unfold_touched_reaches_only_the_folds_a_range_touches', () => {
    const root = document.createElement('div')
    const folds = ['one', 'two', 'three'].map((text) => {
      const p = document.createElement('p')
      const fold = document.createElement('span')
      fold.setAttribute('data-ao-fold', '')
      fold.append(text)
      p.append(`before ${text} `, fold)
      root.append(p)
      return fold
    })
    document.body.append(root)
    const heard: string[] = []
    for (const f of folds) f.addEventListener(UNFOLD_EVENT, () => heard.push(f.textContent ?? ''))
    const range = document.createRange()
    range.setStart(folds[1]!.firstChild!, 1)
    range.setEnd(folds[1]!.firstChild!, 2)
    unfoldTouched(root, [range])
    expect(heard).toEqual(['two'])
    // A range from before the first fold into the third touches all three.
    const wide = document.createRange()
    wide.setStart(root.firstChild!.firstChild!, 0)
    wide.setEnd(folds[2]!.firstChild!, 1)
    unfoldTouched(root, [wide])
    expect(heard).toEqual(['two', 'one', 'two', 'three'])
    expect(UNFOLD_EVENT).toBe('ao-unfold')
    root.remove()
  })

  it('range_ending_at_a_fold_leaves_it_closed', () => {
    // A range that only meets a fold at its edge, ending at offset 0 of its
    // first text or starting at the end of its last, covers none of its text.
    const root = document.createElement('div')
    const fold = document.createElement('span')
    fold.setAttribute('data-ao-fold', '')
    const row = document.createElement('span')
    row.append('line 21\n')
    fold.append(row)
    root.append('line 20\n', fold, 'after')
    document.body.append(root)
    let heard = 0
    fold.addEventListener(UNFOLD_EVENT, () => heard++)
    const before = document.createRange()
    before.setStart(root.firstChild!, 0)
    before.setEnd(row.firstChild!, 0)
    const after = document.createRange()
    after.setStart(row.firstChild!, 8)
    after.setEnd(root.lastChild!, 2)
    unfoldTouched(root, [before, after])
    expect(heard).toBe(0)
    // One character into the fold is enough.
    before.setEnd(row.firstChild!, 1)
    unfoldTouched(root, [before])
    expect(heard).toBe(1)
    root.remove()
  })
})
