import { mount } from '@vue/test-utils'
import { beforeAll, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { pinForTest } from '../top/pinForTest'
import ThreadCard from './ThreadCard.vue'
import type { CommentEntry, CommentThread } from './threads'

// The thread card's contents (add-comment-popover D5, D21, D29). jsdom has
// no top layer, so `showPopover` is a no-op here; placement is checked in
// the browser (`comments.spec.ts`).

beforeAll(() => {
  if (typeof HTMLElement.prototype.showPopover !== 'function') HTMLElement.prototype.showPopover = function () {}
})

function thread(entries: CommentEntry[], over: Partial<CommentThread> = {}): CommentThread {
  return {
    id: 'c1',
    clientId: 'k1',
    version: 1,
    anchor: { start: 0, end: 12, quote: 'cache key is' },
    entries,
    state: { kind: 'taken' },
    awaiting: true,
    hasReply: entries.some((e) => e.kind === 'reply'),
    ask: false,
    byPerson: true,
    ...over,
  }
}

function card(threads: CommentThread[], pinned = false) {
  return mount(ThreadCard, {
    props: { threads, pinned, anchorBoxes: [], column: new DOMRect(0, 0, 800, 600), sheet: false },
    attachTo: document.body,
  })
}

const MADE = Date.UTC(2026, 11, 17, 14, 14)

/** Pins the top bar in a window 1,000 px high, scrolled to 500, where a card is 400 by 200 px. */
function pinnedWindow() {
  const pinned = pinForTest(53)
  vi.stubGlobal('scrollY', 500)
  vi.stubGlobal('innerHeight', 1000)
  const size = (name: 'offsetWidth' | 'offsetHeight', px: number) => vi.spyOn(HTMLElement.prototype, name, 'get').mockReturnValue(px)
  size('offsetWidth', 400)
  size('offsetHeight', 200)
  vi.spyOn(document.documentElement, 'clientWidth', 'get').mockReturnValue(1280)
  vi.spyOn(document.documentElement, 'clientHeight', 'get').mockReturnValue(1000)
  return () => {
    vi.restoreAllMocks()
    pinned.stop()
  }
}

/** A card on words whose line boxes are `boxes`, given by their top and height on the page. */
function cardOn(boxes: [top: number, height: number][], pinned: boolean, sentFrom?: { x: number; y: number }) {
  return mount(ThreadCard, {
    props: {
      threads: [thread([])],
      pinned,
      sentFrom,
      anchorBoxes: boxes.map(([top, height]) => ({ left: 100, top, width: 200, height })),
      column: new DOMRect(100, 0, 1000, 3000),
      sheet: false,
    },
    attachTo: document.body,
  })
}

describe('ThreadCard', () => {
  it('cards_start_below_the_pinned_top_bar', async () => {
    const stop = pinnedWindow()
    const styleOf = async (w: ReturnType<typeof cardOn>) => {
      await nextTick()
      const { top, bottom, maxHeight } = (w.element as HTMLElement).style
      w.unmount()
      return { top, bottom, maxHeight }
    }
    // Words that start behind the bar and end below it: the window is 553 to 1,500 on the page there.
    expect(await styleOf(cardOn([[540, 20], [560, 20]], true))).toMatchObject({ top: '561px' })
    // Still so once it is placed again, as a resize does; one scrolled out of sight stays there.
    const again = cardOn([[540, 20], [560, 20]], true)
    await again.setProps({ anchorBoxes: [[540, 20], [560, 20]].map(([top, height]) => ({ left: 100, top: top!, width: 200, height: height! })) })
    expect((again.element as HTMLElement).style.top).toBe('561px')
    vi.stubGlobal('scrollY', 900)
    window.dispatchEvent(new Event('scroll'))
    vi.stubGlobal('scrollY', 500)
    await again.setProps({ anchorBoxes: [{ left: 100, top: 540, width: 200, height: 40 }] })
    expect((again.element as HTMLElement).style.top).toBe('540px')
    again.unmount()
    // So does one of which only a strip behind the bar was left in the window.
    const behind = cardOn([[540, 20], [560, 20]], true)
    await nextTick()
    vi.stubGlobal('scrollY', 561 + 200 - 30)
    window.dispatchEvent(new Event('scroll'))
    vi.stubGlobal('scrollY', 500)
    await behind.setProps({ anchorBoxes: [{ left: 100, top: 540, width: 200, height: 40 }] })
    expect((behind.element as HTMLElement).style.top).toBe('540px')
    behind.unmount()
    // Of which only the last few pixels show.
    expect(await styleOf(cardOn([[536, 20]], true))).toMatchObject({ top: '561px' })
    // Words that start below it: level with them.
    expect(await styleOf(cardOn([[700, 20]], true))).toMatchObject({ top: '700px' })
    // Words scrolled away, as when a wider window docks the sheet's thread: at them, wherever that is.
    expect(await styleOf(cardOn([[300, 20]], true))).toMatchObject({ top: '300px' })
    // Sent, and its words behind the bar: against the bar.
    expect(await styleOf(cardOn([[520, 20]], true, { x: 100, y: 540 }))).toMatchObject({ top: '561px' })
    // A hover card with no room under its words goes above them, no taller than up to the bar.
    vi.stubGlobal('innerHeight', 400)
    expect(await styleOf(cardOn([[760, 20]], false))).toMatchObject({ bottom: '244px', maxHeight: '195px' })
    stop()
  })

  it('pending_entries_show_their_state_not_a_time', () => {
    // A comment and a reply-back still in the outbox have no time yet (`madeMs` is Infinity).
    const pending = thread(
      [{ kind: 'comment', id: 'out:k1', text: 'Still sending.', madeMs: Number.POSITIVE_INFINITY, state: { kind: 'not_delivered' } }],
      { id: 'out:k1', state: { kind: 'not_delivered' } },
    )
    const w = card([pending])
    const entry = w.find('.thread-card-entry')
    expect(entry.find('.thread-card-state').text()).toBe('Not Delivered')
    expect(entry.find('time').exists()).toBe(false)
    expect(w.text()).not.toMatch(/Infinity|Invalid Date|NaN/)
    w.unmount()

    const back = thread(
      [
        { kind: 'comment', id: 'c1', text: 'Why?', madeMs: MADE, state: { kind: 'taken' } },
        { kind: 'reply', id: 'r1', text: 'Because.', madeMs: MADE + 1 },
        { kind: 'reply_back', id: 'out:k2', text: 'Thanks.', madeMs: Number.POSITIVE_INFINITY, state: { kind: 'not_sent', code: '400', clientId: 'k2' } },
      ],
      { state: { kind: 'not_sent', code: '400', clientId: 'k2' } },
    )
    const v = card([back], true)
    const last = v.findAll('.thread-card-entry').at(-1)
    expect(last?.find('.thread-card-state').text()).toBe('Not Sent (400)')
    expect(last?.find('time').exists()).toBe(false)
    expect(v.text()).not.toMatch(/Infinity|Invalid Date|NaN/)
    // A refused reply-back can be dismissed.
    const dismiss = last?.findAll('button').find((b) => b.text() === 'Dismiss')
    expect(dismiss).toBeDefined()
    // The stored comment shows when it was made.
    expect(v.find('.thread-card-entry time').exists()).toBe(true)
    v.unmount()
  })

  it('agent_replies_draw_as_markdown_with_their_ids', () => {
    const t = thread([
      { kind: 'comment', id: 'c1', text: 'Say **which**.', madeMs: MADE, state: { kind: 'taken' } },
      { kind: 'reply', id: 'r1', text: 'The **latency** panels. <b>x</b>', madeMs: MADE + 1 },
    ])
    const w = card([t], true)
    const reply = w.find('[data-reply-id="r1"]')
    expect(reply.find('.thread-agent').text()).toBe('Agent')
    expect(reply.find('strong').text()).toBe('latency')
    expect(reply.find('b').exists()).toBe(false)
    expect(reply.text()).toContain('<b>x</b>')
    // Your own text stays text.
    expect(w.find('.thread-card-entry').find('strong').exists()).toBe(false)
    expect(w.find('.thread-card-entry').text()).toContain('Say **which**.')
    w.unmount()
  })

  it('reply_shows_once_your_comment_is_stored', () => {
    // Still in the outbox: the service has no comment to reply to yet.
    const unstored = thread(
      [{ kind: 'comment', id: 'out:k1', text: 'Why?', madeMs: Number.POSITIVE_INFINITY, state: { kind: 'not_delivered' } }],
      { id: 'out:k1', state: { kind: 'not_delivered' } },
    )
    const u = card([unstored], true)
    expect(u.findAll('button').some((b) => b.text() === 'Reply')).toBe(false)
    expect(u.find('.thread-card-state').text()).toBe('Not Delivered')
    u.unmount()

    // Stored, before any agent reply: Reply, beside the comment's state.
    const taken = thread([{ kind: 'comment', id: 'c1', text: 'Why?', madeMs: MADE, state: { kind: 'taken' } }])
    const w = card([taken], true)
    expect(w.findAll('button').some((b) => b.text() === 'Reply')).toBe(true)
    expect(w.find('.thread-card-foot .thread-card-state').text()).toBe('Taken')
    w.unmount()

    const replied = thread(
      [
        { kind: 'comment', id: 'c1', text: 'Why?', madeMs: MADE, state: { kind: 'taken' } },
        { kind: 'reply', id: 'r1', text: 'Because.', madeMs: MADE + 1 },
      ],
      { state: { kind: 'replied' }, awaiting: false },
    )
    const v = card([replied], true)
    expect(v.findAll('button').some((b) => b.text() === 'Reply')).toBe(true)
    v.unmount()
  })

  it('no_reply_on_an_agents_comment', () => {
    // An agent's comment starts no thread: the service refuses a reply-back to it (add-comments-everywhere D13).
    const t = thread([{ kind: 'comment', id: 'c1', text: 'Noted.', madeMs: MADE, state: { kind: 'taken' } }], { byPerson: false })
    for (const pinned of [false, true]) {
      const w = card([t], pinned)
      expect(w.findAll('button').some((b) => b.text() === 'Reply')).toBe(false)
      expect(w.find('.thread-card-foot .thread-card-state').text()).toBe('Taken')
      // It says an agent made it, as a reply does, and never "You".
      expect(w.find('.thread-card-entry .tag.thread-agent').text()).toBe('Agent')
      expect(w.find('.thread-card-who').exists()).toBe(false)
      w.unmount()
    }
  })

  it('pinned_card_is_a_labelled_dialog_and_a_preview_is_not', () => {
    const t = thread([{ kind: 'comment', id: 'c1', text: 'Why?', madeMs: MADE, state: { kind: 'taken' } }])
    const preview = card([t, { ...t, id: 'c2', clientId: 'k2' }])
    expect(preview.attributes('role')).toBeUndefined()
    expect(preview.findAll('button[aria-label="Pin thread"]')).toHaveLength(2)
    preview.unmount()
    const pinned = card([t], true)
    expect(pinned.attributes('role')).toBe('dialog')
    expect(pinned.attributes('aria-label')).toBe('Thread: cache key is')
    expect(pinned.findAll('button[aria-label="Close thread"]')).toHaveLength(1)
    pinned.unmount()
  })

  it('a_card_in_the_sheet_leaves_the_dialog_and_close_to_the_sheet', () => {
    // In the bottom sheet the sheet is the dialog and holds the close button (D15).
    const t = thread([{ kind: 'comment', id: 'c1', text: 'Why?', madeMs: MADE, state: { kind: 'taken' } }])
    const w = mount(ThreadCard, {
      props: { threads: [t], pinned: true, anchorBoxes: [], column: new DOMRect(0, 0, 800, 600), sheet: true },
      attachTo: document.body,
    })
    expect(w.attributes('role')).toBeUndefined()
    expect(w.attributes('aria-label')).toBeUndefined()
    expect(w.attributes('popover')).toBeUndefined()
    expect(w.attributes('style')).toBeUndefined()
    expect(w.findAll('button[aria-label="Close thread"]')).toHaveLength(0)
    expect(w.find('.thread-card-quote').text()).toBe('On “cache key is”')
    w.unmount()
  })

  it('quote_is_a_button_only_when_cut', async () => {
    const t = thread([{ kind: 'comment', id: 'c1', text: 'Why?', madeMs: MADE, state: { kind: 'taken' } }])
    // jsdom lays nothing out: a line of 100 px, and the quote's own width.
    let width = 80
    const sizes = {
      clientWidth: Object.getOwnPropertyDescriptor(Element.prototype, 'clientWidth'),
      scrollWidth: Object.getOwnPropertyDescriptor(Element.prototype, 'scrollWidth'),
    }
    Object.defineProperty(Element.prototype, 'clientWidth', { configurable: true, get: () => 100 })
    Object.defineProperty(Element.prototype, 'scrollWidth', { configurable: true, get: () => width })
    try {
      const fits = card([t], true)
      await nextTick()
      expect(fits.find('.thread-card-quote button').exists()).toBe(false)
      fits.unmount()

      width = 300
      const w = card([t], true)
      await nextTick()
      const quote = w.find('.thread-card-quote button')
      expect(quote.text()).toBe('On “cache key is”')
      expect(quote.attributes('aria-expanded')).toBe('false')
      await quote.trigger('click')
      expect(quote.attributes('aria-expanded')).toBe('true')
      // A new version's thread list, the same thread in it, leaves it whole.
      await w.setProps({ threads: [{ ...t, version: 1, hasReply: true }] })
      expect(quote.attributes('aria-expanded')).toBe('true')
      await quote.trigger('click')
      expect(quote.attributes('aria-expanded')).toBe('false')
      w.unmount()
    } finally {
      for (const [name, was] of Object.entries(sizes)) if (was) Object.defineProperty(Element.prototype, name, was)
    }
  })
})
