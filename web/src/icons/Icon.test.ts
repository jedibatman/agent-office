import { mount } from '@vue/test-utils'
import * as lucide from 'lucide'
import { describe, expect, it } from 'vitest'
import Icon from './Icon.vue'
import { ICONS, PAGE_TYPE_ICONS, pageTypeName } from './map'

/** Every Lucide export that is an icon node. */
const lucideNodes = new Set(Object.values(lucide).filter((v) => Array.isArray(v)))

describe('Icon', () => {
  it('icon_renders_svg_elements_from_lucide_nodes', () => {
    const w = mount(Icon, { props: { name: 'pin' } })
    const svg = w.find('svg')
    expect(svg.exists()).toBe(true)
    expect(svg.element.namespaceURI).toBe('http://www.w3.org/2000/svg')
    expect(svg.attributes()).toMatchObject({
      viewBox: '0 0 24 24',
      fill: 'none',
      stroke: 'currentColor',
      'stroke-width': '2',
      'stroke-linecap': 'round',
      'stroke-linejoin': 'round',
      width: '16',
      height: '16',
      'aria-hidden': 'true',
    })
    expect(svg.attributes('role')).toBeUndefined()
    expect(svg.attributes('aria-label')).toBeUndefined()
    // One child element per node entry, each an SVG element with the node's attributes.
    const children = [...svg.element.children]
    expect(children.map((c) => c.tagName)).toEqual(ICONS.pin.map(([tag]) => tag))
    expect(children.every((c) => c.namespaceURI === 'http://www.w3.org/2000/svg')).toBe(true)
    expect(svg.findAll('path').length).toBeGreaterThan(0)
    expect(children[0]?.getAttribute('d')).toBe(ICONS.pin[0]?.[1].d)
    // The size prop sets the drawn size.
    expect(mount(Icon, { props: { name: 'back', size: 20 } }).find('svg').attributes('width')).toBe('20')
  })

  it('icon_with_label_is_named_image', () => {
    const svg = mount(Icon, { props: { name: 'report', label: 'Report page' } }).find('svg')
    expect(svg.attributes('role')).toBe('img')
    expect(svg.attributes('aria-label')).toBe('Report page')
    expect(svg.attributes('aria-hidden')).toBeUndefined()
  })

  it('every_mapped_icon_exists', () => {
    // The names add-visual-identity D5 and add-card-layout D2 list, in one place.
    expect(Object.keys(ICONS).sort()).toEqual(
      [
        'options', 'decisions', 'plan', 'draft', 'checks', 'work', 'report', 'blocks',
        'allPages', 'waitingOnYou', 'settings', 'find', 'filter', 'sort', 'dropdown', 'back',
        'pin', 'unpin', 'delete', 'message', 'open', 'clearClosed', 'dismiss', 'stop',
        'waiting', 'closed', 'unattended', 'stale',
        'layoutList', 'layoutCards',
        // add-block-pages: callout tones, an invalid value, a folded group.
        'calloutInfo', 'calloutWarning', 'calloutRisk', 'invalid', 'expand',
        // add-comment-popover: the Comment control, a focused idle marker, the awaiting clock.
        'comment', 'comment-idle', 'awaiting-reply',
        // add-option-mockups: a mock-up in a preview.
        'mockup',
        // fix-narrow-nav: the Reconnecting status in a narrow window.
        'reconnecting',
        // add-listening-display: an idle session nothing listens for, and an answer stuck because of it.
        'not-listening', 'undelivered',
        // change-page-type: what you had typed, to copy, and just copied.
        'copy', 'copied',
      ].sort(),
    )
    for (const [name, node] of Object.entries(ICONS)) {
      expect(lucideNodes.has(node), `${name} is a Lucide node`).toBe(true)
      expect(node.length, `${name} has elements`).toBeGreaterThan(0)
      for (const [tag, attrs] of node) {
        expect(typeof tag).toBe('string')
        expect(typeof attrs).toBe('object')
      }
    }
    // Every page type has its icon.
    for (const type of ['options', 'decisions', 'plan', 'draft', 'checks', 'work', 'report', 'blocks'] as const) {
      expect(ICONS[PAGE_TYPE_ICONS[type]]).toBeDefined()
    }
  })

  it('listening_icons_are_mapped', () => {
    // add-listening-display's Global Constraints.
    expect(ICONS['not-listening']).toBe(lucide.Unplug)
    expect(ICONS.undelivered).toBe(lucide.TriangleAlert)
  })

  it('comment_icons_are_mapped', () => {
    // add-comment-popover D7 and the Global Constraints' icons.
    expect(ICONS.comment).toBe(lucide.MessageSquarePlus)
    expect(ICONS['comment-idle']).toBe(lucide.MessageSquare)
    expect(ICONS['awaiting-reply']).toBe(lucide.Clock3)
  })

  it('layout_icons_are_mapped', () => {
    // The Layout switch's two buttons (add-card-layout D2).
    expect(ICONS.layoutList).toBe(lucide.List)
    expect(ICONS.layoutCards).toBe(lucide.LayoutGrid)
  })

  it('blocks_type_has_its_icon', () => {
    expect(lucideNodes.has(ICONS[PAGE_TYPE_ICONS.blocks])).toBe(true)
    // Its own picture, not another type's or the card layout's.
    const others = Object.entries(PAGE_TYPE_ICONS).filter(([type]) => type !== 'blocks')
    for (const [, name] of others) expect(ICONS[name]).not.toBe(ICONS[PAGE_TYPE_ICONS.blocks])
    expect(ICONS[PAGE_TYPE_ICONS.blocks]).not.toBe(ICONS.layoutCards)
    expect(pageTypeName('blocks')).toBe('Blocks page')
  })
})
