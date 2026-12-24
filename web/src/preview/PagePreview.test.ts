import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h } from 'vue'
import CodeView from '../code/CodeView.vue'
import { Markdown } from '../text/Markdown'
import type { PagePreview as Preview } from '../types'
import PagePreview, { PREVIEW_SCALE, TILE_CANVAS_REM, TILE_PREVIEW_SCALE } from './PagePreview.vue'

const preview: Preview = {
  id: 'plan-a',
  page_type: 'checks',
  title: 'Plan A',
  session: 's1',
  version: 1,
  data: {},
  state: {},
  revision: 1,
  created_ms: 1,
  updated_ms: 1,
  closed: false,
  owner: { label: 'alpha', turn: 'idle', last_hook_ms: null, run_open: false, open_label: null, not_listening_since_ms: null },
  pinned_ms: null,
  held: 0,
  claimed: 0,
}

/** Draws the preview with the page body stubbed: only the frame and canvas are under test. */
function draw(props: Record<string, unknown>) {
  return mount(PagePreview, { props: { preview, failed: false, ...props }, global: { stubs: { Checks: true } } })
}

describe('PagePreview', () => {
  it('tile_preview_draws_at_forty_percent', () => {
    expect([TILE_PREVIEW_SCALE, TILE_CANVAS_REM, PREVIEW_SCALE]).toEqual([0.4, 48, 0.5])
    const tile = draw({ size: 'tile' })
    const frame = tile.find('.preview-frame')
    expect(frame.classes()).toContain('preview-frame-tile')
    expect(frame.attributes('inert')).toBeDefined()
    expect(frame.attributes('aria-hidden')).toBe('true')
    // Set through the CSSOM, never a style attribute written as a string.
    const canvas = tile.find('.preview-canvas').element as HTMLElement
    expect(canvas.style.width).toBe('48rem')
    expect(canvas.style.transform).toBe('scale(0.4)')
    expect(tile.find('.preview-heading').text()).toBe('Plan A')

    // The default is the page card's preview, as before: 24 rem drawn, at half size.
    for (const card of [draw({}), draw({ size: 'card' })]) {
      expect(card.find('.preview-frame').classes()).not.toContain('preview-frame-tile')
      const c = card.find('.preview-canvas').element as HTMLElement
      expect(c.style.width).toBe('48rem')
      expect(c.style.transform).toBe('scale(0.5)')
    }

    // A tile still shows the skeleton before the read, and says so when a read failed.
    const waiting = draw({ size: 'tile', preview: undefined })
    expect(waiting.find('.preview-frame-tile .preview-skeleton').exists()).toBe(true)
    const failed = draw({ size: 'tile', preview: undefined, failed: true })
    expect(failed.find('.preview-unavailable').text()).toBe('Preview unavailable')
  })

  it('preview_draws_markdown_code_still', async () => {
    // The page body's Markdown fields, wherever they sit, draw still code views in a preview.
    const Body = defineComponent({ setup: () => () => h('div', [h(Markdown, { text: '```ts\nconst a = 1\n```' })]) })
    const w = mount(PagePreview, { props: { preview, failed: false }, global: { stubs: { Checks: Body } } })
    const view = w.findComponent(CodeView)
    expect(view.exists()).toBe(true)
    expect(view.props('interactive')).toBe(false)
    expect(view.find('button.code-copy').attributes('tabindex')).toBe('-1')
    // Outside a preview the same field's code views are interactive.
    expect(mount(Body).findComponent(CodeView).props('interactive')).toBe(true)
  })
})
