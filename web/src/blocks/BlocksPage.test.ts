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

// Vitest runs in `web/`. Under jsdom `import.meta.url` is not a file URL (`fileURLToPath` throws), so the path is built from the working folder.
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
    replies: [],
    unattended: { requested: false, setting_on: false, run: null },
    owner: { label: 'alpha', turn: 'idle', last_hook_ms: null, run_open: false, open_label: null, not_listening_since_ms: null },
  } as unknown as PageWithAnswers
}

/** Nothing staged on `data`, with `inputs` (keyed `i:<id>`) staged over it. */
function stagedOn(data: Record<string, unknown>, inputs: Staged['inputs'] = {}): Staged {
  return { ...fresh('blocks', blocksData(data), 1), inputs }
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
        { type: 'choice', id: 'app', label: 'App', help: 'Pick one.', options: [{ id: 'a', name: 'A', recommended: true, why: 'It is safer.' }] },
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
    // The page's Recommended tag and the preview's each describe their own radio.
    const tagged = w.findAll('input[type="radio"]').filter((r) => r.element.closest('.option'))
    expect(tagged).toHaveLength(2)
    for (const r of tagged) expect(r.element.closest('.option')?.querySelector('.tag.recommended')?.id).toBe(r.attributes('aria-describedby'))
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

  it('pending_row_note_waits_for_submit', async () => {
    const data = {
      blocks: [
        {
          type: 'group',
          id: 'g',
          title: 'Rows',
          folded: true,
          blocks: [
            { type: 'rows', id: 'r', label: 'Runs', columns: ['Run'], rows: [{ id: 'a', cells: ['A'] }, { id: 'b', cells: ['B'] }], choices: ['Keep'], note: true },
          ],
        },
      ],
    }
    const pending = stagedOn(data, { 'i:r': { b: { choice: '', note: 'later' } } })
    const w = draw(data, { staged: pending })
    // No message and nothing invalid yet; the folded group still counts the rows as unanswered.
    expect(w.find('.block-message').exists()).toBe(false)
    expect(w.find('[role="radiogroup"]').attributes('aria-invalid')).toBe('false')
    expect(w.find('.group-count').text()).toBe('1 unanswered')
    // With a row picked the rows count as answered, the note still waiting.
    await w.setProps({ staged: stagedOn(data, { 'i:r': { a: { choice: 'Keep' }, b: { choice: '', note: 'later' } } }) })
    expect(w.find('.group-count').exists()).toBe(false)
    expect(w.find('.block-message').exists()).toBe(false)
    // After a Submit, the noted row is named (and brought into view: jsdom has no scrolling).
    const scrolled = vi.fn()
    Element.prototype.scrollIntoView = scrolled
    await w.setProps({ problem: { input: 'r', seq: 1 } })
    expect(w.find('.block-message').text()).toBe('Pick for each row you noted.')
    await vi.waitFor(() => expect(scrolled).toHaveBeenCalled())
    expect(w.find('.block-group-head button').attributes('aria-expanded')).toBe('true')
  })

  it('unset_slider_takes_min_from_the_keyboard', async () => {
    const data = { blocks: [{ type: 'number', id: 'level', label: 'Level', control: 'slider', min: 2, max: 9, unit: 'steps' }] }
    const w = draw(data)
    const slider = w.find<HTMLInputElement>('input[type="range"]')
    expect(slider.attributes('aria-valuetext')).toBe('Not set')
    // Home on a thumb already at `min` moves nothing, so no input event comes: the key itself picks it.
    await slider.trigger('keydown', { key: 'Home' })
    expect(w.emitted<[Staged]>('stage')?.at(-1)?.[0].inputs?.['i:level']).toBe(2)
    // Other keys don't.
    const before = w.emitted('stage')?.length
    await slider.trigger('keydown', { key: 'Tab' })
    expect(w.emitted('stage')?.length).toBe(before)
  })

  it('number_unit_describes_the_box', () => {
    const data = { blocks: [{ type: 'number', id: 'count', label: 'Count', help: 'Up to ten.', unit: 'items' }] }
    const w = draw(data)
    const box = w.find('input[type="number"]')
    const ids = (box.attributes('aria-describedby') ?? '').split(' ')
    expect(ids.map((id) => document.getElementById(id)?.textContent)).toEqual(['Up to ten.', 'items'])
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

  it('optional_inputs_clear_back_to_blank', async () => {
    const data = {
      blocks: [
        { type: 'choice', id: 'c', label: 'Pick', optional: true, other: true, options: [{ id: 'a', name: 'A' }, { id: 'b', name: 'B' }] },
        { type: 'field', id: 'why', label: 'Why none?', showIf: { input: 'c', answered: false } },
        { type: 'choice', id: 'must', label: 'Must', options: [{ id: 'a', name: 'A' }] },
        { type: 'toggle', id: 't', label: 'Flag', optional: true },
        { type: 'toggle', id: 'd', label: 'Defaulted', optional: true, default: true },
        { type: 'rows', id: 'r', label: 'Runs', optional: true, columns: ['Run'], rows: [{ id: 'x', cells: ['X'] }, { id: 'y', cells: ['Y'] }], choices: ['Keep'], note: true },
      ],
    }
    const last = (w: ReturnType<typeof draw>) => w.emitted<[Staged]>('stage')?.at(-1)?.[0]
    const clear = (w: ReturnType<typeof draw>, name: string) => w.find(`button[aria-label="Clear ${name}"]`)
    // Nothing staged: only the defaulted toggle holds a value, so only it can be cleared.
    const w = draw(data)
    expect(w.findAll('button.block-clear').map((b) => b.attributes('aria-label'))).toEqual(['Clear Defaulted'])
    await clear(w, 'Defaulted').trigger('click')
    expect(last(w)?.inputs).toEqual({ 'i:d': null })

    // A pick hides the `answered: false` field; Clear takes it away and the field shows again.
    await w.setProps({ staged: stagedOn(data, { 'i:c': 'a', 'i:must': 'a', 'i:t': false, 'i:r': { x: { choice: 'Keep' }, y: { choice: '', note: 'later' } } }) })
    expect(w.text()).not.toContain('Why none?')
    expect(clear(w, 'Must').exists()).toBe(false)
    await clear(w, 'Pick').trigger('click')
    const cleared = last(w)!
    expect(Object.hasOwn(cleared.inputs ?? {}, 'i:c')).toBe(false)
    await w.setProps({ staged: cleared })
    expect(w.text()).toContain('Why none?')
    await vi.waitFor(() => expect(document.activeElement).toBe(w.find('input[type="radio"]').element))

    // Other picked clears too, its text with it.
    await w.setProps({ staged: { ...cleared, other: { 'i:c': 'Neither' } } })
    await clear(w, 'Pick').trigger('click')
    expect(last(w)?.other).toEqual({})

    // A toggle with no default goes back to unset.
    await clear(w, 'Flag').trigger('click')
    expect(Object.hasOwn(last(w)?.inputs ?? {}, 'i:t')).toBe(false)

    // Each row clears on its own, a waiting note too.
    await clear(w, 'Runs: Y').trigger('click')
    expect(last(w)?.inputs?.['i:r']).toEqual({ x: { choice: 'Keep' } })
    await clear(w, 'Runs: X').trigger('click')
    expect(last(w)?.inputs?.['i:r']).toEqual({ y: { choice: '', note: 'later' } })
  })

  it('no_clear_on_a_still_or_closed_form', () => {
    const data = { blocks: [{ type: 'toggle', id: 't', label: 'Flag', optional: true }] }
    const staged = stagedOn(data, { 'i:t': true })
    expect(draw(data, { staged, closed: true }).find('button.block-clear').exists()).toBe(false)
    expect(draw(data, { staged, interactive: false }).find('button.block-clear').exists()).toBe(false)
    expect(draw(data, { staged }).find('button.block-clear').exists()).toBe(true)
  })

  it('submit_problem_focuses_the_right_control', async () => {
    Element.prototype.scrollIntoView = vi.fn()
    const data = {
      blocks: [
        { type: 'choice', id: 'c', label: 'Pick', other: true, options: [{ id: 'a', name: 'A' }] },
        { type: 'rows', id: 'r', label: 'Runs', columns: ['Run'], rows: [{ id: 'x', cells: ['X'] }, { id: 'y', cells: ['Y'] }, { id: 'z', cells: ['Z'] }], choices: ['Keep', 'Drop'], note: true },
      ],
    }
    // Other picked with no text: its text box, not the first option.
    const staged = { ...stagedOn(data, { 'i:r': { x: { choice: 'Keep' }, z: { choice: '', note: 'later' } } }), other: { 'i:c': '' } }
    const w = draw(data, { staged })
    await w.setProps({ problem: { input: 'c', seq: 1 } })
    await vi.waitFor(() => expect(document.activeElement).toBe(w.find('textarea').element))
    // Rows: the first choice of the first row with no pick.
    const bodies = w.findAll('.rows-table tbody')
    await w.setProps({ problem: { input: 'r', seq: 2 } })
    await vi.waitFor(() => expect(document.activeElement).toBe(bodies[1]!.find('input[type="radio"]').element))
    // Only the rows at fault are invalid and described by the message.
    const groups = w.findAll('.rows-table [role="radiogroup"]')
    const message = w.findAll('.block-message').at(-1)!
    expect(message.text()).toBe('Pick for every row.')
    expect(groups.map((g) => g.attributes('aria-invalid'))).toEqual(['false', 'true', 'true'])
    expect(groups.map((g) => g.attributes('aria-describedby'))).toEqual([undefined, message.attributes('id'), message.attributes('id')])
    expect(bodies.map((b) => b.classes('row-invalid'))).toEqual([false, true, true])
    // A pending note alone (y picked): that row.
    await w.setProps({ staged: { ...staged, inputs: { 'i:r': { x: { choice: 'Keep' }, y: { choice: 'Drop' }, z: { choice: '', note: 'later' } } } } })
    await w.setProps({ problem: { input: 'r', seq: 3 } })
    await vi.waitFor(() => expect(document.activeElement).toBe(bodies[2]!.find('input[type="radio"]').element))
    expect(groups.map((g) => g.attributes('aria-invalid'))).toEqual(['false', 'false', 'true'])
  })

  it('group_count_describes_its_button', async () => {
    const data = { blocks: [{ type: 'group', id: 'g', title: 'More', folded: true, blocks: [{ type: 'field', id: 'one', label: 'One' }] }] }
    const w = draw(data)
    const count = w.find('.group-count')
    expect(count.text()).toBe('1 unanswered')
    expect(w.find('.block-group-head button').attributes('aria-describedby')).toBe(count.attributes('id'))
    await w.setProps({ staged: stagedOn(data, { 'i:one': 'Yes' }) })
    expect(w.find('.block-group-head button').attributes('aria-describedby')).toBeUndefined()
  })

  it('required_multi_says_so_in_its_description', () => {
    const options = [{ id: 'x', name: 'Ex' }, { id: 'y', name: 'Why' }, { id: 'z', name: 'Zed' }]
    const data = {
      blocks: [
        { type: 'multi', id: 'a', label: 'A', max: 2, options },
        { type: 'multi', id: 'b', label: 'B', options },
        { type: 'multi', id: 'c', label: 'C', min: 2, options },
        { type: 'multi', id: 'd', label: 'D', optional: true, options },
      ],
    }
    const w = draw(data)
    const described = w.findAll('fieldset').map((f) =>
      (f.attributes('aria-describedby') ?? '').split(' ').map((id) => document.getElementById(id)?.textContent?.replace(/\s+/g, ' ').trim()),
    )
    expect(described).toEqual([['Pick up to 2. Required. Pick at least 1.'], ['Required. Pick at least 1.'], ['Pick at least 2. Required.'], [undefined]])
    expect(w.findAll('input[type="checkbox"][aria-required]')).toHaveLength(0)
  })
})
