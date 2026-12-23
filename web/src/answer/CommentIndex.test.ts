import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import type { CommentState, CommentThread, Sits } from '../comment/threads'
import CommentIndex from './CommentIndex.vue'

// The Comments index (add-comment-popover D8, D9, D25): one row per comment,
// stored or in the outbox, in report order, then older versions.

const MADE = Date.UTC(2026, 11, 17, 14, 14)

function thread(id: string, quote: string, text: string, state: CommentState, over: Partial<CommentThread> = {}): CommentThread {
  return {
    id,
    clientId: `k-${id}`,
    version: 3,
    anchor: { start: 0, end: quote.length, quote },
    entries: [{ kind: 'comment', id, text, madeMs: MADE, state }],
    state,
    awaiting: state.kind === 'not_delivered' || state.kind === 'taken',
    hasReply: state.kind === 'replied',
    ask: false,
    byPerson: true,
    ...over,
  }
}

describe('CommentIndex', () => {
  it('index_rows_show_quote_text_state_and_show', async () => {
    const threads = [
      thread('c-old', 'an old line', 'From version 1.', { kind: 'taken' }, { version: 1 }),
      thread('c-replied', 'the cache key', 'Should it hold the version?', { kind: 'replied' }),
      thread('c-taken', 'the lock', 'How long is it held?', { kind: 'taken' }),
      thread('out:k9', 'a pending line', 'Still sending.', { kind: 'not_delivered' }, { clientId: 'k9' }),
      thread('c-aside', 'an aside', 'Set aside, this one.', { kind: 'set_aside', reason: 'Out of scope' }),
      thread('out:k8', 'a refused line', 'Refused.', { kind: 'not_sent', code: 'version_gone', clientId: 'k8' }, { clientId: 'k8' }),
      thread('c-gone', 'a gone line', 'Its text went.', { kind: 'taken' }),
    ]
    const places = new Map<string, Sits>([
      ['c-replied', 'placed'],
      ['c-taken', 'placed'],
      ['out:k9', 'placed'],
      ['c-aside', 'placed'],
      ['c-old', 'gone'],
      ['c-gone', 'outdated'],
    ])
    const w = mount(CommentIndex, {
      props: { threads, shown: 3, places, unseen: new Set(['c-replied']), ready: true },
      attachTo: document.body,
    })

    expect(w.find('h3').text()).toBe('Comments (7)')
    const rows = w.findAll('li')
    // Report order, then the rest: the version shown first (not located), then older versions.
    expect(rows.map((r) => r.attributes('data-comment-thread'))).toEqual([
      'c-replied',
      'c-taken',
      'out:k9',
      'c-aside',
      'out:k8',
      'c-gone',
      'c-old',
    ])
    const row = (id: string) => {
      const r = rows.find((x) => x.attributes('data-comment-thread') === id)
      if (!r) throw new Error(`no row ${id}`)
      return r
    }
    for (const r of rows) {
      expect(r.attributes('id')).toBe(`thread-${r.attributes('data-comment-thread')}`)
      expect(r.attributes('tabindex')).toBe('-1')
      // Show on every row, as mock-up 9 draws it (D25).
      const show = r.findAll('button').filter((b) => b.text() === 'Show')
      expect(show).toHaveLength(1)
    }

    // Quote and text, one line each.
    expect(row('c-replied').find('.comment-index-quote').text()).toBe('the cache key')
    expect(row('c-replied').find('.comment-index-quote').attributes('title')).toBe('the cache key')
    expect(row('c-replied').find('.comment-index-text').text()).toBe('Should it hold the version?')

    // States in words, with the dot for an unseen reply and the clock while awaiting.
    const state = (id: string) => row(id).find('.comment-index-state')
    // The unseen reply is said in words too, to screen readers only.
    expect(state('c-replied').text()).toBe('Replied, new reply')
    expect(state('c-replied').find('.comment-dot').exists()).toBe(true)
    expect(state('c-replied').find('.sr-only').text()).toBe(', new reply')
    expect(state('c-taken').find('.sr-only').exists()).toBe(false)
    expect(state('c-taken').text()).toBe('Taken')
    expect(state('c-taken').find('svg').exists()).toBe(true)
    expect(state('c-taken').find('.comment-dot').exists()).toBe(false)
    expect(state('out:k9').text()).toBe('Not Delivered')
    expect(state('out:k9').find('svg').exists()).toBe(true)
    expect(state('c-aside').text()).toBe('Set Aside: Out of scope')
    expect(state('c-aside').find('svg').exists()).toBe(false)
    expect(state('out:k8').text()).toBe('Not Sent (version_gone)')

    // Where there is no highlight, the note says why Show opens beside the row.
    expect(row('c-old').find('.comment-index-note').text()).toBe('Made on version 1 · Outdated')
    expect(row('c-gone').find('.comment-index-note').text()).toBe('Outdated')
    expect(row('c-taken').find('.comment-index-note').exists()).toBe(false)
    // A refused comment isn't painted, and says only its state.
    expect(row('out:k8').find('.comment-index-note').exists()).toBe(false)

    // Dismiss only on Not Sent, through its client id, named for its comment.
    expect(w.findAll('button').filter((b) => b.text() === 'Dismiss')).toHaveLength(1)
    expect(w.find('.comment-index-dismiss').attributes('aria-label')).toBe('Dismiss: a refused line')
    await row('out:k8')
      .findAll('button')
      .find((b) => b.text() === 'Dismiss')
      ?.trigger('click')
    expect(w.emitted('dismiss')).toEqual([['k8']])

    // Show names its thread and hands over the row.
    const show = row('c-taken')
      .findAll('button')
      .find((b) => b.text() === 'Show')
    expect(show?.attributes('aria-label')).toBe('Show: the lock')
    await show?.trigger('click')
    const shown = w.emitted('show')?.[0]
    expect(shown?.[0]).toBe('c-taken')
    expect(shown?.[1]).toBe(row('c-taken').element)

    // Placed by the stylesheet alone.
    expect(w.findAll('[style]')).toHaveLength(0)
    w.unmount()
  })

  it('index_says_outdated_only_once_the_page_is_drawn', async () => {
    // Before the page is drawn nothing is located yet: no row says it is Outdated.
    const threads = [
      thread('c-here', 'a line here', 'On this version.', { kind: 'taken' }),
      thread('c-old', 'an old line', 'From version 1.', { kind: 'taken' }, { version: 1 }),
    ]
    const none: [string, Sits][] = [
      ['c-here', 'outdated'],
      ['c-old', 'outdated'],
    ]
    const w = mount(CommentIndex, { props: { threads, shown: 3, places: new Map(none), unseen: new Set<string>(), ready: false } })
    const note = (id: string) => w.find(`[data-comment-thread="${id}"] .comment-index-note`)
    expect(note('c-here').exists()).toBe(false)
    expect(note('c-old').text()).toBe('Made on version 1')
    await w.setProps({ ready: true })
    expect(note('c-here').text()).toBe('Outdated')
    expect(note('c-old').text()).toBe('Made on version 1 · Outdated')
    await w.setProps({ places: new Map<string, Sits>([['c-here', 'placed']]) })
    expect(note('c-here').exists()).toBe(false)
    w.unmount()
  })

  it('index_says_where_a_comment_sits', () => {
    // One made on another version that sits here says only that; one whose item isn't drawn isn't Outdated.
    const threads = [
      thread('c-carried', 'kept words', 'Carried.', { kind: 'taken' }, { version: 1 }),
      thread('c-hidden', 'a hidden block', 'Behind a condition.', { kind: 'taken' }),
    ]
    const places = new Map<string, Sits>([
      ['c-carried', 'placed'],
      ['c-hidden', 'hidden'],
    ])
    const w = mount(CommentIndex, { props: { threads, shown: 3, places, unseen: new Set<string>(), ready: true } })
    expect(w.findAll('.comment-index-note').map((n) => n.text())).toEqual(['Made on version 1', 'Not shown now'])
    w.unmount()
  })

  it('index_orders_items_before_their_words', () => {
    // As the page hands them over: an item's own comment, then those on its words, one of them in a
    // folded group, which keeps its place; then the ones that sit nowhere, whatever order they were made in.
    const threads = [
      thread('c-words', 'clean-up job', 'On the con.', { kind: 'taken' }),
      thread('c-lost', 'old words', 'Outdated.', { kind: 'taken' }),
      thread('c-fold', 'in a fold', 'In a folded group.', { kind: 'taken' }),
      thread('c-item', 'On Disk', 'On the option.', { kind: 'taken' }),
    ]
    const places = new Map<string, Sits>([
      ['c-item', 'placed'],
      ['c-words', 'placed'],
      ['c-fold', 'folded'],
      ['c-lost', 'outdated'],
    ])
    const w = mount(CommentIndex, { props: { threads, shown: 3, places, unseen: new Set<string>(), ready: true } })
    expect(w.findAll('li').map((r) => r.attributes('data-comment-thread'))).toEqual(['c-item', 'c-words', 'c-fold', 'c-lost'])
    expect(w.findAll('li').map((r) => r.find('.comment-index-note').exists() && r.find('.comment-index-note').text())).toEqual([
      false,
      false,
      'Not shown now',
      'Outdated',
    ])
    w.unmount()
  })

  it('refused_reply_back_leaves_its_comment_note', () => {
    // A stored comment whose reply-back was refused: the thread says Not Sent, but the comment is
    // still the version shown's, so its note is the comment's own.
    const refused: CommentState = { kind: 'not_sent', code: 'version_gone', clientId: 'k-back' }
    const t = thread('c-back', 'a lost line', 'Asked.', refused, {
      entries: [
        { kind: 'comment', id: 'c-back', text: 'Asked.', madeMs: MADE, state: { kind: 'taken' } },
        { kind: 'reply', id: 'r1', text: 'Answered.', madeMs: MADE + 1 },
        { kind: 'reply_back', id: 'out:k-back', text: 'Refused.', madeMs: Number.POSITIVE_INFINITY, state: refused },
      ],
    })
    const w = mount(CommentIndex, { props: { threads: [t], shown: 3, places: new Map<string, Sits>([['c-back', 'outdated']]), unseen: new Set<string>(), ready: true } })
    expect(w.find('.comment-index-note').text()).toBe('Outdated')
    w.unmount()
  })
})
