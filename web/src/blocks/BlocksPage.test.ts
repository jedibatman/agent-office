import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import type { Staged } from '../answer/types'
import { fresh } from '../answer/staged'
import { blocksData } from '../pages/defaults'
import { provideIdScope } from '../preview/scope'
import type { PageWithAnswers } from '../types'
import BlocksPage from './BlocksPage.vue'

// Vitest runs in `web/`; jsdom gives no file URL to resolve from.
const FIXTURE = join(process.cwd(), '../crates/ao-core/tests/fixtures/blocks.json')
const fixtureData = (JSON.parse(readFileSync(FIXTURE, 'utf8')) as { data: Record<string, unknown> }).data

/** A blocks page as the page view gets it. */
function pageOf(data: Record<string, unknown>, id = 'blocks'): PageWithAnswers {
  return {
    id,
    page_type: 'blocks',
    title: 'Blocks',
    session: 's1',
    version: 1,
    data,
    state: {},
    revision: 1,
    created_ms: 1,
    updated_ms: 1,
    answers: [],
    unattended: { requested: false, setting_on: false, run: null },
    owner: { label: 'alpha', turn: 'idle', last_hook_ms: null, run_open: false },
  } as unknown as PageWithAnswers
}

/** Nothing staged on `data`, with `inputs` (keyed `i:<id>`) staged over it. */
function stagedOn(data: Record<string, unknown>, inputs: Staged['inputs'] = {}): Staged {
  return { ...fresh(blocksData(data), 1), inputs }
}

function draw(data: Record<string, unknown>, props: Record<string, unknown> = {}) {
  return mount(BlocksPage, {
    props: { page: pageOf(data), staged: stagedOn(data), marks: {}, closed: false, ...props },
    attachTo: document.body,
  })
}

afterEach(() => {
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

describe('BlocksPage', () => {
  it('block_markup_has_no_style_attribute', () => {
    // Every block on screen: the toggle reveals the group, a pick and a tag reveal the rest.
    const staged = stagedOn(fixtureData, { 'i:more': true, 'i:keep': 'a', 'i:tags': ['gpu'] })
    const w = draw(fixtureData, { staged })
    expect(w.find('input[type="range"]').exists()).toBe(true)
    expect(w.find('table').exists()).toBe(true)
    expect(w.findAll('[style]')).toHaveLength(0)
    expect(w.html()).not.toMatch(/\sstyle=/)
  })

  it('block_ids_are_scoped', () => {
    const data = {
      blocks: [
        { type: 'choice', id: 'app', label: 'App', help: 'Pick one.', options: [{ id: 'a', name: 'A' }] },
        { type: 'field', id: 'name', label: 'Name', help: 'Say it.' },
        { type: 'toggle', id: 'on', label: 'On?' },
        { type: 'group', id: 'g', title: 'Group', folded: true, blocks: [{ type: 'field', id: 'deep', label: 'Deep' }] },
        { type: 'rows', id: 'rows', label: 'Rows', columns: ['Row'], rows: [{ id: 'r1', cells: ['One'] }], choices: ['Keep', 'Drop'], note: true },
      ],
    }
    // The page as the page view draws it, and the same page as a preview draws it beside it.
    const Scoped = defineComponent({
      setup(_, { slots }) {
        provideIdScope('preview-x')
        return () => slots.default?.()
      },
    })
    const props = { page: pageOf(data), staged: stagedOn(data), marks: {}, closed: false }
    const w = mount(
      defineComponent({
        render: () => h('div', [h(BlocksPage, props), h(Scoped, () => h(BlocksPage, { ...props, interactive: false }))]),
      }),
      { attachTo: document.body },
    )
    const ids = w.findAll('[id]').map((e) => e.attributes('id') ?? '')
    expect(ids.length).toBeGreaterThan(5)
    expect(ids.filter((id, i) => ids.indexOf(id) !== i)).toEqual([])
    // No agent id alone becomes an element id.
    for (const agentId of ['app', 'name', 'on', 'g', 'deep', 'rows', 'r1']) expect(ids).not.toContain(agentId)
    // Every reference names an element of the same page.
    for (const el of w.findAll('[aria-describedby], [aria-labelledby], [aria-controls], label[for]')) {
      const refs = ['aria-describedby', 'aria-labelledby', 'aria-controls', 'for'].flatMap((a) => (el.attributes(a) ?? '').split(' '))
      for (const ref of refs.filter((r) => r !== '')) expect(document.getElementById(ref), ref).not.toBeNull()
    }
  })

  it('slider_shows_value_unit_and_ends', async () => {
    const staged = stagedOn(fixtureData, { 'i:more': true })
    const w = draw(fixtureData, { staged })
    const slider = w.find<HTMLInputElement>('input[type="range"]')
    expect(slider.element.value).toBe('10')
    expect(slider.attributes('min')).toBe('1')
    expect(slider.attributes('max')).toBe('50')
    expect(slider.attributes('aria-valuetext')).toBe('10 epochs')
    const box = w.find('.block-slider')
    expect(box.find('.slider-value').text()).toBe('10 epochs')
    expect(box.findAll('.slider-end').map((e) => e.text())).toEqual(['1', '50'])
    await slider.setValue('25')
    const sent = w.emitted<[Staged]>('stage')?.at(-1)?.[0]
    expect(sent?.inputs?.['i:epochs']).toBe(25)
  })

  it('folded_group_counts_unanswered_required', async () => {
    const data = {
      blocks: [
        { type: 'toggle', id: 'extra', label: 'Extra?', optional: true },
        {
          type: 'group',
          id: 'more',
          title: 'More',
          folded: true,
          blocks: [
            { type: 'field', id: 'one', label: 'One' },
            { type: 'field', id: 'two', label: 'Two' },
            { type: 'field', id: 'three', label: 'Three', optional: true },
            { type: 'field', id: 'four', label: 'Four', showIf: { input: 'extra', equals: true } },
          ],
        },
      ],
    }
    const w = draw(data)
    const head = w.find('.block-group-head')
    const button = head.find('button')
    expect(button.attributes('aria-expanded')).toBe('false')
    expect(head.text()).toContain('More')
    expect(head.find('.group-count').text()).toBe('2 unanswered')
    const groupBody = w.find('.block-group-body')
    expect(groupBody.attributes('hidden')).toBeDefined()

    // One answered: one left. A hidden input never counts; one shown does.
    await w.setProps({ staged: stagedOn(data, { 'i:one': 'Yes' }) })
    expect(w.find('.group-count').text()).toBe('1 unanswered')
    await w.setProps({ staged: stagedOn(data, { 'i:one': 'Yes', 'i:extra': true }) })
    expect(w.find('.group-count').text()).toBe('2 unanswered')
    await w.setProps({ staged: stagedOn(data, { 'i:one': 'Yes', 'i:two': 'Too', 'i:extra': false }) })
    expect(w.find('.group-count').exists()).toBe(false)

    // Opening it shows its inputs.
    await button.trigger('click')
    expect(button.attributes('aria-expanded')).toBe('true')
    expect(groupBody.attributes('hidden')).toBeUndefined()
    expect(button.attributes('aria-controls')).toBe(groupBody.attributes('id'))
  })

  it('still_blocks_page_is_inert', async () => {
    const added: EventTarget[] = []
    const real = EventTarget.prototype.addEventListener
    vi.spyOn(EventTarget.prototype, 'addEventListener').mockImplementation(function (this: EventTarget, ...args) {
      added.push(this)
      return real.apply(this, args as Parameters<typeof real>)
    })
    const staged = stagedOn(fixtureData, { 'i:more': true, 'i:keep': 'a', 'i:tags': ['gpu'] })
    const w = draw(fixtureData, { staged, interactive: false })
    const root = w.element as HTMLElement
    // No listener on anything it draws (Vue Test Utils listens on the root itself, to record events).
    expect(added.filter((t) => t instanceof Node && t !== root && root.contains(t))).toEqual([])
    // Every control is disabled.
    const controls = [...root.querySelectorAll<HTMLElement>('input, textarea, select, button')]
    expect(controls.length).toBeGreaterThan(10)
    expect(controls.filter((c) => !c.matches(':disabled')).map((c) => c.outerHTML.slice(0, 80))).toEqual([])
    // Clicking does nothing.
    await w.find('.option').trigger('click')
    await w.find('input[type="checkbox"]').trigger('change')
    expect(w.emitted('stage')).toBeUndefined()
    // A folded group stays closed.
    expect(w.find('.block-group-head button').attributes('aria-expanded')).toBe('false')
  })
})
