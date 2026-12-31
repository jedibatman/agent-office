import { afterEach, describe, expect, it } from 'vitest'
import { blocksData, decisionsData, draftData, optionsData, planData } from '../pages/defaults'
import { pick, pickOther, setDraftText, setInput, setInputOther, setMulti, setNote, setOther, setRowChoice, setRowNote, setVerdict } from '../pages/stage'
import { type EarlierEdits, keepEarlier, loadEarlier } from './earlier'
import { keptEntries, keptText, movedDrafts, withKept } from './keptText'
import { fresh } from './staged'
import type { PageData } from './types'

const OPTS = [
  { id: 'a', name: 'A' },
  { id: 'b', name: 'B' },
]
const QUESTIONS = [
  { id: 'db', title: 'Database', options: OPTS },
  { id: 'host', title: 'Host', options: OPTS },
]
/** What is listed, as `label: text`. */
const lines = (edits: EarlierEdits) => keptEntries(edits).map((e) => `${e.label}: ${e.edit.text}`)

describe('kept text', () => {
  afterEach(() => localStorage.clear())

  it('keeps_an_options_pages_notes_and_other_text', () => {
    const data = optionsData({ questions: QUESTIONS })
    let s = setNote(setOther(pick(fresh('options', data, 3), 'q:host', 'a'), 'q:db', ' Two\nlines '), 'page', 'Thanks')
    expect(keptText(s, data)).toEqual({
      't:Other text for Database': [{ version: 3, text: ' Two\nlines ' }],
      't:Page note': [{ version: 3, text: 'Thanks' }],
    })
    // Without the version's data: the plain labels, and nothing lost.
    expect(lines(keptText(s, undefined))).toEqual(['Other text: Two\nlines '.replace(': ', ':  '), 'Page note: Thanks'])
    // Picks, Other with nothing typed and emptied boxes hold no words.
    s = setNote(pickOther(pick(fresh('options', data, 3), 'q:host', 'a'), 'q:db'), 'page', ' \n')
    expect(keptText(s, data)).toEqual({})
    expect(keptText(s, undefined)).toEqual({})
  })

  it('keeps_a_decisions_pages_notes', () => {
    // A choice's name is a pick, not text you typed.
    const named = [
      { name: 'Go', effect: 'It goes.', recommended: true, why: 'Now.' },
      { name: 'Stop', effect: 'It stops.' },
    ]
    const data = decisionsData({ asks: [{ id: 'x', name: 'Ship It', change: 'c', choices: named }] })
    const s = setNote(pick(fresh('decisions', data, 1), 'a:x', 'Stop'), 'a:x', 'Not yet')
    expect(lines(keptText(s, data))).toEqual(['Note on Ship It: Not yet'])
    expect(lines(keptText(s, undefined))).toEqual(['Note: Not yet'])
  })

  it('keeps_a_plans_note_and_other_text', () => {
    const data = planData({ sections: [{ heading: 'One', body: 'a' }], questions: QUESTIONS })
    const s = setNote(setVerdict(setOther(fresh('plan', data, 1), 'q:db', 'Both'), 'page', 'changes'), 'page', 'Split it')
    expect(lines(keptText(s, data))).toEqual(['Other text for Database: Both', 'Page note: Split it'])
  })

  it('keeps_a_draft_pages_edits_and_notes', () => {
    const data = draftData({
      drafts: [
        { id: 'pr', target: 'PR', name: 'The PR', text: 'Agent' },
        { id: 'n', target: 'S', name: 'News', text: 'Agent' },
      ],
    })
    let s = setDraftText(fresh('draft', data, 2), 'd:pr', '  Mine\n', 'Agent')
    // Typed back to the agent's text: no edit.
    s = setDraftText(s, 'd:n', 'Agent', 'Agent')
    s = setNote(setVerdict(s, 'd:n', 'change'), 'd:n', 'Shorter')
    expect(lines(keptText(s, data))).toEqual(['Your edit of The PR:   Mine\n', 'Note on News: Shorter'])
    expect(lines(keptText(s, undefined))).toEqual(['Edited draft:   Mine\n', 'Note: Shorter'])
  })

  it('keeps_every_typed_block_input', () => {
    const data = blocksData({
      blocks: [
        { type: 'choice', id: 'pick', label: 'Pick', options: OPTS, other: true },
        { type: 'choice', id: 'else', label: 'Else', options: OPTS, other: true },
        { type: 'multi', id: 'tags', label: 'Tags', options: OPTS },
        { type: 'toggle', id: 't', label: 'On' },
        {
          type: 'group',
          title: 'G',
          blocks: [
            { type: 'field', id: 'f', label: 'Name' },
            { type: 'number', id: 'n', label: 'Count' },
            { type: 'date', id: 'd', label: 'Day' },
          ],
        },
        {
          type: 'rows',
          id: 'r',
          label: 'Rows',
          columns: ['Step', 'Size'],
          rows: [
            { id: 'r1', cells: ['Build', 1200] },
            { id: '__proto__', cells: ['Ship', null] },
          ],
          choices: ['Keep', 'Drop'],
          note: true,
        },
      ],
    })
    let s = setInput(fresh('blocks', data, 1), 'i:pick', 'a')
    s = setInputOther(s, 'i:else', 'Neither')
    s = setMulti(s, 'i:tags', ['a', 'b'], 'b', true)
    s = setInput(s, 'i:t', true)
    s = setInput(s, 'i:f', 'Ada')
    s = setInput(s, 'i:n', 0)
    s = setInput(s, 'i:d', '2026-12-31')
    s = setRowNote(setRowChoice(s, 'i:r', 'r1', 'Keep'), 'i:r', 'r1', 'Why')
    // A note on a row not picked yet is typed all the same.
    s = setRowNote(s, 'i:r', '__proto__', 'Later')
    s = setNote(s, 'page', 'Done')
    expect(lines(keptText(s, data))).toEqual([
      'Other text for Else: Neither',
      'Name: Ada',
      'Count: 0',
      'Day: 2026-12-31',
      'Note on Rows: Build · 1,200: Why',
      'Note on Rows: Ship · : Later',
      'Page note: Done',
    ])
    // Without the data nothing tells an option's id from a text, so it is kept too; a list, a yes or no and a row's pick aren't.
    expect(lines(keptText(s, undefined)).sort()).toEqual(
      ['Answer: a', 'Answer: Ada', 'Answer: 0', 'Answer: 2026-12-31', 'Note: Why', 'Note: Later', 'Other text: Neither', 'Page note: Done'].sort(),
    )
    // An input you cleared holds nothing.
    expect(keptText(setInput(fresh('blocks', data, 1), 'i:n', null), data)).toEqual({})
  })

  it('text_on_its_way_is_marked_with_its_send', () => {
    const data = optionsData({ questions: QUESTIONS })
    const s = { ...setNote(fresh('options', data, 1), 'page', 'Hi'), sending: 'C1' }
    expect(keptText(s, data)).toEqual({ 't:Page note': [{ version: 1, text: 'Hi', sent: 'C1' }] })
  })

  it('items_of_one_name_keep_each_text', () => {
    const data = decisionsData({
      asks: ['x', 'y', 'z'].map((id) => ({ id, name: 'Same', change: 'c' })),
    })
    let s = setNote(fresh('decisions', data, 1), 'a:x', 'One')
    s = setNote(setNote(s, 'a:y', 'Two'), 'a:z', 'One')
    expect(lines(keptText(s, data)).sort()).toEqual(['Note on Same: One', 'Note on Same: Two'])
  })

  it('earlier_edits_move_named_from_their_own_versions', () => {
    const on = (name: string): PageData => draftData({ drafts: [{ id: 'pr', target: 'PR', name, text: 't' }] })
    const versions: Record<number, PageData> = { 1: on('First Name'), 2: on('Second Name') }
    const held: EarlierEdits = {
      'd:pr': [
        { version: 3, text: 'Three' },
        { version: 2, text: 'Two', sent: 'C1' },
        { version: 1, text: 'One' },
      ],
      't:Page note': [{ version: 1, text: 'Kept' }],
    }
    const moved = movedDrafts(held, (v) => versions[v])
    expect(moved.gone).toEqual({ 'd:pr': held['d:pr'] })
    expect(moved.kept).toEqual({
      'u:Edited draft': [{ version: 3, text: 'Three' }],
      't:Your edit of Second Name': [{ version: 2, text: 'Two', sent: 'C1' }],
      't:Your edit of First Name': [{ version: 1, text: 'One' }],
    })
    expect(movedDrafts({ 't:Page note': held['t:Page note']! }, () => undefined)).toEqual({ gone: {}, kept: {} })
  })

  it('a_name_takes_the_place_of_a_plain_label', () => {
    const plain: EarlierEdits = { 'u:Note': [{ version: 1, text: 'Same' }] }
    const named: EarlierEdits = { 't:Note on Ship It': [{ version: 1, text: 'Same' }] }
    expect(withKept(plain, named)).toEqual(named)
    expect(withKept(named, plain)).toEqual(named)
    // Another version, or another text, is another entry.
    expect(Object.keys(withKept(named, { 'u:Note': [{ version: 2, text: 'Same' }] }))).toHaveLength(2)
    expect(Object.keys(withKept(named, { 'u:Note': [{ version: 1, text: 'Other' }] }))).toHaveLength(2)
    // The page note's label is its name, and a draft's own earlier edit isn't listed here.
    const note: EarlierEdits = { 't:Page note': [{ version: 1, text: 'Same' }] }
    expect(Object.keys(withKept(named, note))).toHaveLength(2)
    expect(withKept(plain, note)).toEqual({ ...plain, ...note })
    expect(withKept({ 'd:pr': [{ version: 1, text: 'Same' }] }, plain)).toEqual({ 'd:pr': [{ version: 1, text: 'Same' }], ...plain })
    // In storage as here.
    keepEarlier('p', 1, plain, withKept)
    keepEarlier('p', 1, named, withKept)
    expect(loadEarlier('p', 1)).toEqual(named)
  })

  it('an_item_may_be_called_what_a_plain_label_says', () => {
    const data = blocksData({
      blocks: ['Note', 'Name'].map((label, i) => ({ type: 'field', id: `f${i}`, label, multiline: false, maxLength: 4000 })),
    })
    const s = setInput(setInput(fresh('blocks', data, 1), 'i:f0', 'Same'), 'i:f1', 'Same')
    const kept = keptText(s, data)
    expect(lines(withKept({}, kept))).toEqual(['Note: Same', 'Name: Same'])
    // The same text kept with no names, by a tab that couldn't read the version, still gives way.
    expect(withKept(kept, keptText(s, undefined))).toEqual(kept)
  })

  it('entries_are_listed_newest_version_first', () => {
    const held: EarlierEdits = {
      't:Page note': [{ version: 1, text: 'Old' }],
      'd:pr': [{ version: 4, text: 'Not here' }],
      't:Note on X': [{ version: 3, text: 'New' }, { version: 1, text: 'First' }],
    }
    expect(lines(held)).toEqual(['Note on X: New', 'Page note: Old', 'Note on X: First'])
  })
})
