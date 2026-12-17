import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import CodeView from '../code/CodeView.vue'
import DiffView from '../code/DiffView.vue'
import { Markdown } from './Markdown'

const draw = (text: string) => mount(Markdown, { props: { text } })

describe('Markdown', () => {
  it('renders_lists_tables_code_and_links', () => {
    const w = draw(
      [
        '## Heading',
        '',
        'Some **strong**, *em*, ~~gone~~ and `code <i>` text.',
        '',
        '- one',
        '  - nested',
        '- two',
        '',
        '3. three',
        '4. four',
        '',
        '> quoted',
        '',
        '| a | b |',
        '|:--|--:|',
        '| 1 | 2 |',
        '',
        '```sh',
        'echo "<b>hi</b>"',
        '```',
        '',
        '---',
        '',
        'See [the docs](https://example.com/docs "Docs") or <https://example.com/auto>.',
        'Line one  ',
        'line two',
      ].join('\n'),
    )
    expect(w.find('h2').text()).toBe('Heading')
    expect(w.find('strong').text()).toBe('strong')
    expect(w.find('em').text()).toBe('em')
    expect(w.find('del').text()).toBe('gone')
    expect(w.find('p code').text()).toBe('code <i>')
    expect(w.findAll('ul > li').length).toBe(3)
    expect(w.find('ul li ul li').text()).toBe('nested')
    const ol = w.find('ol')
    expect(ol.attributes('start')).toBe('3')
    expect(ol.findAll('li').map((li) => li.text())).toEqual(['three', 'four'])
    expect(w.find('blockquote').text()).toBe('quoted')
    expect(w.findAll('table thead th').map((th) => th.text())).toEqual(['a', 'b'])
    expect(w.findAll('table tbody td').map((td) => td.text())).toEqual(['1', '2'])
    expect(w.find('table th').classes()).toContain('align-left')
    expect(w.find('table td:last-child').classes()).toContain('align-right')
    expect(w.find('pre code').text()).toBe('echo "<b>hi</b>"')
    expect(w.find('hr').exists()).toBe(true)
    expect(w.find('br').exists()).toBe(true)
    const links = w.findAll('a')
    expect(links.map((a) => a.attributes('href'))).toEqual(['https://example.com/docs', 'https://example.com/auto'])
    for (const a of links) {
      expect(a.attributes('target')).toBe('_blank')
      expect(a.attributes('rel')).toBe('noopener noreferrer')
    }
    expect(links[0]?.text()).toBe('the docs')
    expect(links[0]?.attributes('title')).toBe('Docs')
    // Nothing but the elements drawn from tokens: no element came from agent text.
    expect(w.find('i').exists()).toBe(false)
    expect(w.find('b').exists()).toBe(false)
  })

  it('markdown_fence_draws_a_code_view', () => {
    const w = draw(['```ts title="x"', 'const a = 1', '```', '', '```', 'plain', '```', '', '    indented'].join('\n'))
    const views = w.findAllComponents(CodeView)
    expect(views.map((v) => v.props('language'))).toEqual(['ts', undefined, undefined])
    expect(views.map((v) => v.props('code'))).toEqual(['const a = 1', 'plain', 'indented'])
    for (const v of views) {
      expect(v.props('numbers')).toBe(false)
      expect(v.props('interactive')).toBe(true)
    }
    // Each is the field's own child, so it takes the whole column.
    expect(w.findAll('.md > .code-view')).toHaveLength(3)
    expect(w.findAll('.md > pre')).toHaveLength(0)
    // A still field (a preview) draws still views.
    const still = mount(Markdown, { props: { text: '```ts\nconst a = 1\n```', interactive: false } })
    expect(still.findComponent(CodeView).props('interactive')).toBe(false)
  })

  it('markdown_diff_fence_draws_the_diff_view', () => {
    const patch = ['diff --git a/a.ts b/a.ts', '--- a/a.ts', '+++ b/a.ts', '@@ -1 +1 @@', '-a', '+b'].join('\n')
    const w = draw(['```diff', patch, '```', '', '```Patch', patch, '```', '', '```ts', 'const a = 1', '```'].join('\n'))
    const diffs = w.findAllComponents(DiffView)
    expect(diffs.map((v) => v.props('patch'))).toEqual([patch, patch])
    for (const v of diffs) expect(v.props('interactive')).toBe(true)
    // The ts fence is a code view; a diff view draws no code view of its own when the patch parses.
    expect(w.findAllComponents(CodeView).map((v) => v.props('language'))).toEqual(['ts'])
    expect(w.findAll('.md > .diff-view')).toHaveLength(2)
    const still = mount(Markdown, { props: { text: '```diff\n' + patch + '\n```', interactive: false } })
    expect(still.findComponent(DiffView).props('interactive')).toBe(false)
  })

  it('raw_html_token_renders_as_text', () => {
    const w = draw('Hi <b>bold</b> <img src=x onerror=alert(1)>\n\n<div onclick="x()">block <script>alert(1)</script></div>\n')
    expect(w.text()).toContain('<b>bold</b>')
    expect(w.text()).toContain('<img src=x onerror=alert(1)>')
    expect(w.text()).toContain('<div onclick="x()">block <script>alert(1)</script></div>')
    for (const selector of ['b', 'img', '.md div', 'script', '[onerror]', '[onclick]']) {
      expect(w.find(selector).exists()).toBe(false)
    }
    expect(w.html()).not.toContain('<script')
  })

  it('image_renders_as_link', () => {
    const w = draw('![a chart](https://example.com/x.png) and ![bad](javascript:alert(1))')
    expect(w.find('img').exists()).toBe(false)
    const a = w.find('a')
    expect(a.attributes('href')).toBe('https://example.com/x.png')
    expect(a.attributes('target')).toBe('_blank')
    expect(a.attributes('rel')).toBe('noopener noreferrer')
    expect(a.text()).toContain('a chart')
    expect(w.findAll('a').length).toBe(1)
    expect(w.text()).toContain('bad')
  })

  it('unsafe_link_renders_as_plain_text', () => {
    const w = draw(
      '[click](javascript:alert(1)) [data](data:text/html,x) [rel](/api/pair) [sp]( javascript:alert(1)) [ok](mailto:a@example.com)',
    )
    const links = w.findAll('a')
    expect(links.map((a) => a.attributes('href'))).toEqual(['mailto:a@example.com'])
    expect(w.text()).toContain('click')
    expect(w.text()).toContain('data')
    expect(w.text()).toContain('rel')
    expect(w.html()).not.toContain('javascript:')
  })

  it('task_checkbox_stays_inline_text', () => {
    const w = draw('- [x] done\n- [ ] open')
    expect(w.findAll('li').map((li) => li.text())).toEqual(['[x] done', '[ ] open'])
    expect(w.find('li p').exists()).toBe(false)
    expect(w.find('input').exists()).toBe(false)
  })
})
