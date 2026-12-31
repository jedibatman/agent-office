import { mount } from '@vue/test-utils'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { type Component, defineComponent, h, nextTick } from 'vue'
import { fresh } from '../answer/staged'
import type { PageData, Staged } from '../answer/types'
import BlocksPage from '../blocks/BlocksPage.vue'
import Checks from '../pages/Checks.vue'
import Decisions from '../pages/Decisions.vue'
import Draft from '../pages/Draft.vue'
import Options from '../pages/Options.vue'
import PageHeader from '../pages/PageHeader.vue'
import Plan from '../pages/Plan.vue'
import ResultBox from '../pages/ResultBox.vue'
import Work from '../pages/Work.vue'
import { answerData, questionState } from '../pages/defaults'
import type { PageType, PageWithAnswers } from '../types'
import { readTexts } from './anchor'
import { provideComments } from './context'
import { itemsOf } from './items'

// What a page marks (add-comments-everywhere D16): each part's text as drawn
// is its text in the page's data, or offsets and quotes would drift.

const BODIES: Partial<Record<PageType, Component>> = {
  options: Options,
  decisions: Decisions,
  plan: Plan,
  draft: Draft,
  checks: Checks,
  work: Work,
  blocks: BlocksPage,
}

function pageOf(type: PageType, data: Record<string, unknown>, state: Record<string, unknown> = {}): PageWithAnswers {
  return {
    id: 'p',
    page_type: type,
    title: 'A Page',
    session: 's1',
    version: 1,
    data,
    state,
    revision: 1,
    created_ms: 1,
    updated_ms: 1,
    answers: [],
    replies: [],
    unattended: { requested: false, setting_on: false, run: null },
    owner: { label: 'alpha', turn: 'idle', last_hook_ms: null, not_listening_since_ms: null, run_open: false, open_label: null },
  } as unknown as PageWithAnswers
}

const NOTHING: Staged = { type: 'report', version: 1, prints: {}, values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} }

/** The page's header, result and body, as the page view draws them, with comments on or (a preview) off. */
function draw(page: PageWithAnswers, comments = true, staged?: Partial<Staged>) {
  const data = answerData(page.page_type, page.data) as PageData | undefined
  const work = { ...(data ? fresh(page.page_type, data, 1) : NOTHING), ...staged }
  const View = defineComponent({
    setup() {
      if (comments) provideComments()
      const result = data ? questionState(page.state).result : undefined
      const body = BODIES[page.page_type]
      return () =>
        h('article', [
          h(PageHeader, { page }),
          result ? h(ResultBox, { result }) : undefined,
          body ? h(body, { page, staged: work, marks: {}, closed: false }) : undefined,
        ])
    },
  })
  return mount(View, { attachTo: document.body, global: { stubs: { RouterLink: true } } })
}

function textsOf(el: Element) {
  const node = el as HTMLElement
  return readTexts([{ node, host: node, body: false }])
}

/** Expects every part the data has to be drawn, marked, with the data's text. */
function expectDrawn(page: PageWithAnswers): void {
  const w = draw(page)
  const texts = textsOf(w.element)
  const missing: string[] = []
  for (const info of itemsOf(page)) {
    expect(texts.item(info.key), `${page.page_type} ${info.key}`).toBeDefined()
    for (const [part, text] of Object.entries(info.parts)) {
      const drawn = texts.part(info.key, part)
      if (drawn) expect(drawn.text, `${page.page_type} ${info.key} ${part}`).toBe(text)
      else missing.push(`${info.key} ${part}`)
    }
  }
  expect(missing, page.page_type).toEqual([])
  w.unmount()
}

afterEach(() => document.body.replaceChildren())

/** Markdown of every kind the UI draws, with code and a diff in fences, raw HTML and odd white space. */
const RICH = [
  '# Heading *one*',
  '',
  'Some **bold**,  `code`, ~~gone~~ and [a link](https://example.com "title"), then [a bad one](javascript:x).',
  'A second line\\',
  'after a break, &amp; an entity, \\*escaped\\* 😀.',
  '',
  '1. First',
  '2. Second',
  '   - Nested',
  '',
  '- [x] Done',
  '- [ ] Not done',
  '',
  '> Quoted',
  '> twice',
  '',
  '| Left | Right |',
  '|:-----|------:|',
  '| a | `b` |',
  '',
  '![An image](https://example.com/i.png)',
  '',
  '<b>raw</b> html',
  '',
  '<div>block html</div>',
  '',
  '---',
  '',
  '```js',
  ...Array.from({ length: 30 }, (_, i) => `line(${i})`),
  '```',
  '',
  '```diff',
  '--- a/x.ts',
  '+++ b/x.ts',
  '@@ -1 +1 @@',
  '-const a = 1',
  '+const a = 2',
  '```',
  '',
  '    indented code',
].join('\n')

describe('marked text', () => {
  it('shared_cases_are_drawn_as_their_data', () => {
    const cases = JSON.parse(readFileSync(join(process.cwd(), '../crates/ao-core/tests/fixtures/comment_items.json'), 'utf8')) as {
      type: PageType
      data: Record<string, unknown>
      state: Record<string, unknown>
    }[]
    for (const c of cases) expectDrawn(pageOf(c.type, c.data, c.state))
  })

  it('markdown_is_drawn_as_its_data_on_every_page_type', async () => {
    const option = { id: 'o', name: 'An  option ', summary: RICH, pros: ['a ', ' b'], cons: ['*c*'], cost: ' 1  h ' }
    const question = { id: 'q', title: ' A question ', why: RICH, options: [option] }
    const result = { heading: 'Done  now', text: RICH, rows: [{ name: ' n ', url: 'https://example.com', outcome: 'ok', note: ' ' }, { name: 'm', outcome: 'x', note: 'y' }] }
    const patch = 'intro\ndiff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1,2 +1,2 @@\n one\n-two\n+three\n\\ No newline at end of file\n\n\n'
    const input = { label: ' A label ', help: RICH }
    const pages: PageWithAnswers[] = [
      pageOf('options', { summary: RICH, questions: [question] }, { result }),
      pageOf('decisions', { summary: RICH, asks: [{ id: 'a', name: ' An ask ', url: 'https://example.com', change: RICH, reason: RICH, risk: RICH }] }, { result }),
      pageOf('decisions', {
        asks: [
          { id: 'a', name: ' A yes or no ', change: RICH, reason: RICH, ifRejected: RICH, risk: RICH },
          {
            id: 'b',
            name: 'A choice',
            change: RICH,
            risk: RICH,
            choices: [{ name: ' Do  it ', effect: RICH, recommended: true, why: RICH }, { name: 'Leave it', effect: 'It *stays*. ' }],
          },
        ],
      }),
      pageOf('plan', { sections: [{ heading: ' One ', body: RICH, questions: ['q'] }], questions: [question, { ...question, id: 'r' }] }, { result }),
      pageOf(
        'draft',
        {
          drafts: [
            { id: 'd', target: 'PR', name: 'Md', text: RICH, why: RICH, markdown: true },
            { id: 'e', target: 'PR', name: 'Fixed', text: ' as  is\n\nand *more* ', editable: false, markdown: false },
          ],
          questions: [question],
        },
        { result },
      ),
      pageOf('checks', { summary: RICH }, { order: ['b'], steps: { a: { name: ' A ', state: 'pass', detail: RICH }, b: { name: 'B', state: 'fail', url: 'https://example.com' } } }),
      pageOf('work', { summary: RICH }, { items: {} }),
      pageOf('report', { summary: RICH, format: 'markdown', body: 'x' }),
      pageOf(
        'blocks',
        {
          summary: RICH,
          blocks: [
            { type: 'text', body: RICH },
            { type: 'callout', tone: 'risk', body: RICH },
            { type: 'table', caption: ' A caption ', columns: [' x ', 'y'], rows: [[' a ', -1234.56], [null, 'b']] },
            { type: 'code', id: 'c', language: 'js', title: 'T', source: `\n  ${Array.from({ length: 30 }, (_, i) => `l(${i})`).join('\n')}\n\n` },
            { type: 'diff', id: 'd', title: 'T', patch },
            { type: 'diff', id: 'e', patch: 'no patch\nat all' },
            {
              type: 'group',
              title: 'G',
              folded: true,
              blocks: [
                { type: 'choice', id: 'i', ...input, options: [option], other: true },
                { type: 'multi', id: 'j', ...input, options: [option] },
                { type: 'field', id: 'k', ...input },
                { type: 'number', id: 'l', ...input, unit: 'h' },
                { type: 'date', id: 'm', ...input },
                { type: 'toggle', id: 'n', ...input },
                { type: 'rows', id: 'o', ...input, columns: ['x', ' y'], rows: [{ id: 'r', cells: [1000, ' z '] }, { id: 's', cells: [null, 'w'] }], choices: ['Keep'], note: true },
              ],
            },
          ],
        },
        { result },
      ),
    ]
    for (const page of pages) {
      expectDrawn(page)
      await nextTick()
    }
  })

  it('nothing_is_marked_without_a_provider', () => {
    const page = pageOf('options', { summary: 'S', questions: [{ id: 'q', title: 'T', options: [{ id: 'o', name: 'N' }] }] })
    expect(draw(page, false).findAll('[data-ao-item], [data-ao-part]')).toHaveLength(0)
    expect(draw(page).findAll('[data-ao-item]').length).toBeGreaterThan(2)
  })

  it('named_choices_are_marked_as_their_asks', () => {
    const choices = [{ name: 'Go', effect: 'It goes.', recommended: true, why: 'It is ready.' }, { name: 'Wait', effect: 'It waits.' }]
    const w = draw(pageOf('decisions', { asks: [{ id: 'a', name: 'A', change: 'c', choices }, { id: 'b', name: 'B', change: 'c', choices: ['Right', 'Wrong'] }] }))
    // Only the asks are items: a choice is some of its ask's words.
    expect(w.findAll('[data-ao-item]').map((i) => i.attributes('data-ao-item'))).toEqual(['["ask","a"]', '["ask","b"]'])
    expect(w.findAll('.option [data-ao-part]').map((p) => [p.attributes('data-ao-part'), p.text()])).toEqual([
      ['choices', 'Go'],
      ['choices', 'It goes.'],
      ['choices', 'It is ready.'],
      ['choices', 'Wait'],
      ['choices', 'It waits.'],
    ])
    // Plain choices are only buttons, with nothing to comment on.
    expect(w.findAll('.choices.inline [data-ao-part]')).toHaveLength(0)
  })

  it('other_and_your_own_words_are_not_marked', async () => {
    const options = draw(pageOf('options', { questions: [{ id: 'q', title: 'T', options: [{ id: 'o', name: 'N' }] }] }))
    const other = options.find('.option.other')
    expect(other.exists()).toBe(true)
    expect(other.attributes('data-ao-item')).toBeUndefined()
    expect(other.findAll('[data-ao-part]')).toHaveLength(0)

    // A draft's text is the agent's only until you edit it.
    const page = pageOf('draft', { drafts: [{ id: 'd', target: 'PR', name: 'D', text: 'Agent *text*', markdown: true }], questions: [] })
    expect(draw(page).find('.draft-text').attributes('data-ao-part')).toBe('text')
    const edited = draw(page, true, { drafts: { 'd:d': { text: 'My text', base: 'x' } } as unknown as Staged['drafts'] })
    // An edit you haven't sent opens in its box.
    await edited.findAll('button').find((b) => b.text() === 'Show Rendered')?.trigger('click')
    expect(edited.find('.draft-text').text()).toBe('My text')
    expect(edited.find('.draft-text').attributes('data-ao-part')).toBeUndefined()
  })
})
