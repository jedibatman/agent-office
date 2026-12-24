import { afterEach, describe, expect, it, vi } from 'vitest'
import { clearEarlier, dropEarlier, dropSent, earlierKey, keepEarlier, loadEarlier, markSent, withEdits, withoutEdits, withoutSent, withSent } from './earlier'

const edit = (version: number, text: string) => ({ version, text })

describe('earlier edits', () => {
  afterEach(() => {
    vi.restoreAllMocks()
    localStorage.clear()
  })

  it('keeps_every_edit_newest_first', () => {
    let held = withEdits({}, { 'd:pr': [edit(1, 'One')] })
    held = withEdits(held, { 'd:pr': [edit(3, 'Three')], 'd:n': [edit(3, 'Other')] })
    // Set aside late, by a pre-fill from an older answer.
    held = withEdits(held, { 'd:pr': [edit(2, 'Two')] })
    // Two on one version: the last one first.
    held = withEdits(held, { 'd:pr': [edit(3, 'Three again')] })
    expect(held['d:pr']!.map((e) => e.text)).toEqual(['Three again', 'Three', 'Two', 'One'])
    expect(held['d:n']).toEqual([edit(3, 'Other')])
  })

  it('same_text_is_kept_once', () => {
    const held = { 'd:pr': [edit(2, 'Mine')] }
    expect(withEdits(held, { 'd:pr': [edit(1, 'Mine')] })).toEqual(held)
    // On a later version again: that is the one it was last on.
    expect(withEdits(held, { 'd:pr': [edit(3, 'Mine')] })).toEqual({ 'd:pr': [edit(3, 'Mine')] })
    // Other white space is another text.
    expect(withEdits(held, { 'd:pr': [edit(1, 'Mine ')] })['d:pr']).toHaveLength(2)
  })

  it('emptied_box_is_not_kept', () => {
    expect(withEdits({}, { 'd:pr': [edit(1, '')] })).toEqual({})
  })

  it('only_listed_edits_are_taken_out', () => {
    const held = { 'd:pr': [edit(2, 'Two'), edit(1, 'One')], 'd:n': [edit(1, 'One')] }
    expect(withoutEdits(held, { 'd:pr': [edit(1, 'One')] })).toEqual({ 'd:pr': [edit(2, 'Two')], 'd:n': [edit(1, 'One')] })
    expect(withoutEdits(held, held)).toEqual({})
    expect(held['d:pr']).toHaveLength(2)
  })

  it('another_pages_record_is_not_loaded', () => {
    keepEarlier('p1', 10, { 'd:pr': [edit(1, 'Mine')] })
    expect(loadEarlier('p1', 10)).toEqual({ 'd:pr': [edit(1, 'Mine')] })
    // Deleted and published again under the id: another page.
    expect(loadEarlier('p1', 20)).toEqual({})
    expect(loadEarlier('p2', 10)).toEqual({})
    keepEarlier('p1', 20, { 'd:pr': [edit(1, 'New page')] })
    expect(loadEarlier('p1', 20)).toEqual({ 'd:pr': [edit(1, 'New page')] })
  })

  it('two_tabs_add_to_one_record', () => {
    keepEarlier('p1', 10, { 'd:pr': [edit(1, 'First tab')] })
    keepEarlier('p1', 10, { 'd:pr': [edit(1, 'Second tab')] })
    dropEarlier('p1', 10, { 'd:pr': [edit(1, 'First tab')] })
    expect(loadEarlier('p1', 10)).toEqual({ 'd:pr': [edit(1, 'Second tab')] })
    dropEarlier('p1', 10, { 'd:pr': [edit(1, 'Second tab')] })
    expect(localStorage.getItem(earlierKey('p1'))).toBeNull()
  })

  it('a_saved_answer_takes_out_what_it_was_sent_with', () => {
    const mine = { 'd:pr': [edit(1, 'Mine')] }
    keepEarlier('p1', 10, mine)
    keepEarlier('p1', 10, { 'd:pr': [edit(1, 'Another tab')] })
    // Sent from a view that lists only one of them; one more is set aside while it is on its way.
    markSent('p1', 10, mine, 'S1')
    keepEarlier('p1', 10, { 'd:pr': [edit(2, 'Later')] })
    dropSent('p1', ['S0'])
    expect(loadEarlier('p1', 10)['d:pr']).toHaveLength(3)
    dropSent('p1', ['S0', 'S1'])
    expect(loadEarlier('p1', 10)['d:pr']!.map((e) => e.text)).toEqual(['Later', 'Another tab'])
    // A second Submit, after the first was refused, is the one that counts.
    const twice = withSent(withSent(mine, mine, 'S1'), mine, 'S2')
    expect(withoutSent(twice, ['S1'])['d:pr']).toHaveLength(1)
    expect(withoutSent(twice, ['S2'])).toEqual({})
  })

  it('an_older_page_leaves_a_newer_ones_record', () => {
    // A view, or a late reply, of a page since deleted and published again under the id.
    const kept = { 'd:pr': [edit(1, 'New page')] }
    keepEarlier('p1', 20, kept)
    dropSent('p1', ['S1'])
    dropEarlier('p1', 10, kept)
    markSent('p1', 10, kept, 'S1')
    keepEarlier('p1', 10, { 'd:pr': [edit(1, 'Old page')] })
    expect(loadEarlier('p1', 20)).toEqual(kept)
  })

  it('unreadable_record_loads_nothing', () => {
    for (const raw of ['{', 'null', '[]', '{"created":10}', '{"created":10,"edits":{"d:pr":"Mine"}}']) {
      localStorage.setItem(earlierKey('p1'), raw)
      expect(loadEarlier('p1', 10), raw).toEqual({})
    }
    // A bad entry is left out, never the good ones beside it.
    localStorage.setItem(earlierKey('p1'), '{"created":10,"edits":{"d:pr":[{"text":"No version"},{"version":1,"text":"Mine"}]}}')
    expect(loadEarlier('p1', 10)).toEqual({ 'd:pr': [edit(1, 'Mine')] })
  })

  it('storage_that_refuses_is_no_error', () => {
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('full', 'QuotaExceededError')
    })
    expect(() => keepEarlier('p1', 10, { 'd:pr': [edit(1, 'Mine')] })).not.toThrow()
    expect(() => clearEarlier('p1')).not.toThrow()
  })
})
