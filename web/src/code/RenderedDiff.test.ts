import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import CodeView from './CodeView.vue'
import { RenderedDiff } from './RenderedDiff'
import { parsePatch } from './patch'

/** A git diff of `a.md` whose single hunk is `body`. */
function patchOf(body: string[], { status = 'modified', start = 1 } = {}): string {
  const old = body.filter((l) => l[0] !== '+').length
  const now = body.filter((l) => l[0] !== '-').length
  const mode = status === 'added' ? ['new file mode 100644'] : status === 'deleted' ? ['deleted file mode 100644'] : []
  const from = status === 'added' ? '-0,0' : `-${start},${old}`
  const to = status === 'deleted' ? '+0,0' : `+${start},${now}`
  return [
    'diff --git a/a.md b/a.md',
    ...mode,
    `--- ${status === 'added' ? '/dev/null' : 'a/a.md'}`,
    `+++ ${status === 'deleted' ? '/dev/null' : 'b/a.md'}`,
    `@@ ${from} ${to} @@`,
    ...body,
    '',
  ].join('\n')
}

function draw(patch: string, split = false, preamble = '') {
  const parsed = parsePatch(preamble + patch)!
  return mount(RenderedDiff, {
    props: { file: parsed.files[0]!, base: parsed.preamble.length, split, interactive: true },
    attachTo: document.body,
  })
}

/** Checks every placed leaf under `root` against `patch`, and says how many characters were placed and how many weren't. */
function checkLeaves(root: Element, patch: string): { placed: number; loose: number } {
  let placed = 0
  let loose = 0
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.nodeValue!
    const parent = node.parentElement!
    if (parent.closest('[data-ao-ui], [inert]')) continue
    const row = parent.closest('.code-row')
    const leaf = parent.closest('[data-ao-at], [data-ao-old]')
    if (row) {
      const starts = row.closest('[data-ao-lines]')!.getAttribute('data-ao-lines')!.split(' ').map(Number)
      const at = starts[Number(row.getAttribute('data-n')) - 1]!
      const line = row.textContent!.replace(/\n$/, '')
      if (at < 0) loose += text.length
      else {
        placed += text.length
        expect(patch.slice(at, at + line.length)).toBe(line)
      }
    } else if (leaf) {
      placed += text.length
      for (const name of ['data-ao-at', 'data-ao-old']) {
        const at = leaf.getAttribute(name)
        if (at !== null) expect(patch.slice(Number(at), Number(at) + text.length)).toBe(text)
      }
    } else if (text.trim() !== '') loose += text.length
  }
  return { placed, loose }
}

afterEach(() => document.body.replaceChildren())

const SAMPLE = [
  ' # Trial Terms',
  ' ',
  '-Lasts **30 days**, then ends. See [docs](docs) docs.',
  '+Lasts **14 days**, then ends. See [docs](docs) docs.',
  ' ',
  ' - apples',
  '-- pears are green',
  '+- pears are `yellow`',
  '+- plums',
  '+  - nested plums',
  ' ',
  ' > quoted',
  ' > words',
  ' ',
  ' | Name | Days |',
  ' |---|---|',
  '-| Trial | 30 |',
  '+| Trial | 14 |',
  ' ',
  ' ```sh',
  '-npm test',
  '+pnpm test',
  ' cd web',
  ' ```',
  ' ',
  '+    indented code',
  ' ',
  '-A paragraph that goes away.',
]

describe('RenderedDiff', () => {
  it('rendered_words_are_marked', () => {
    const w = draw(patchOf(['-Lasts **30 days**, then ends.', '+Lasts **14 days**, then ends.']))
    expect(w.findAll('p')).toHaveLength(1)
    expect(w.findAll('del').map((d) => d.text())).toEqual(['30'])
    expect(w.findAll('ins').map((d) => d.text())).toEqual(['14'])
    expect(w.findAll('strong')).toHaveLength(1)
    expect(w.find('strong').text()).toBe('30 14 days')
  })

  it('rendered_leaves_hold_the_patch_text_at_their_offsets', () => {
    const preamble = 'commit 0123abc\n\n    A message\n\n'
    for (const split of [false, true]) {
      const patch = patchOf(SAMPLE)
      const w = draw(patch, split, preamble)
      const { placed, loose } = checkLeaves(w.element, preamble + patch)
      expect(placed).toBeGreaterThan(150)
      expect(loose).toBe(0)
      w.unmount()
    }
  })

  it('leaves of a later hunk are at their offsets too', () => {
    const patch = ['--- a/a.md', '+++ b/a.md', '@@ -1 +1 @@ # Top', '-one old', '+one new', '@@ -40,3 +40,3 @@', ' # Later', ' ', '-two old', '\\ No newline at end of file', '+two new', '\\ No newline at end of file', ''].join('\n')
    const w = draw(patch)
    expect(w.findAll('.rendered-hunk')).toHaveLength(2)
    expect(checkLeaves(w.element, patch)).toMatchObject({ loose: 0 })
    expect(Number(w.find('h1 [data-ao-at]').attributes('data-ao-at'))).toBe(patch.indexOf('Later'))
    expect(Number(w.findAll('ins [data-ao-at]').at(-1)!.attributes('data-ao-at'))).toBe(patch.indexOf('two new') + 4)
  })

  it('rendered_repeated_text_has_its_own_offset', () => {
    const patch = patchOf(['+[docs](docs) docs', '+', '+1. 1 apple', '+', '+| a | a |', '+|---|---|'])
    const w = draw(patch)
    const at = (selector: string) => w.findAll(selector).map((s) => Number(s.attributes('data-ao-at')))
    const line = patch.indexOf('+[docs]')
    expect(at('p [data-ao-at]')).toEqual([line + 2, line + 13])
    expect(at('li [data-ao-at]')).toEqual([patch.indexOf('+1. 1') + 4])
    const head = patch.indexOf('+| a | a |')
    expect(at('th [data-ao-at]')).toEqual([head + 3, head + 7])
  })

  it('an unchanged word of a changed line has a place on both lines', () => {
    const patch = patchOf(['-one two three', '+one two four'])
    const w = draw(patch)
    const first = w.find('p > span')
    expect(first.text()).toBe('one two')
    expect(Number(first.attributes('data-ao-at'))).toBe(patch.indexOf('+one') + 1)
    expect(Number(first.attributes('data-ao-old'))).toBe(patch.indexOf('-one') + 1)
    expect(w.find('del span').attributes('data-ao-at')).toBeUndefined()
    expect(w.find('ins span').attributes('data-ao-old')).toBeUndefined()
  })

  it('rendered_strikethrough_is_not_a_removal', () => {
    const w = draw(patchOf([' Keep ~~old~~ text.', ' ', '+New.']))
    expect(w.find('s').text()).toBe('old')
    expect(w.find('del').exists()).toBe(false)
  })

  it('rendered_draws_no_agent_markup', () => {
    const tag = '<img src=x onerror=alert(1)>'
    const w = draw(patchOf([`+${tag}`, '+', '+[bad](javascript:alert(1)) and ![pic](https://a.test/x.png) <script>alert(1)</script>']))
    expect(w.find('img, script').exists()).toBe(false)
    expect(w.text()).toContain(tag)
    expect(w.text()).toContain('bad and pic')
    expect(w.findAll('a').map((a) => [a.text(), a.attributes('href')])).toEqual([['pic', 'https://a.test/x.png']])
  })

  it('rendered_new_file_draws_clean', () => {
    const added = draw(patchOf(['+# New', '+', '+- [ ] task'], { status: 'added' }))
    expect(added.find('.diff-note').text()).toBe('New file')
    expect(added.find('ins, del, .rendered-new').exists()).toBe(false)
    expect(added.find('h1').text()).toBe('New')
    expect(added.find('h1 [data-ao-at]').exists()).toBe(true)
    added.unmount()
    for (const split of [false, true]) {
      const gone = draw(patchOf(['-# Old', '-', '-Text.'], { status: 'deleted' }), split)
      expect(gone.find('.diff-note').text()).toBe('Deleted file')
      expect(gone.find('ins, del, .rendered-old').exists()).toBe(false)
      expect(gone.find('h1 [data-ao-old]').exists()).toBe(true)
      gone.unmount()
    }
  })

  it('rendered_says_when_nothing_shows', () => {
    const w = draw(patchOf(['-one two', '-three four', '+one two three', '+four']))
    expect(w.find('.diff-note').text()).toBe('No visible changes when rendered')
    expect(w.find('ins, del').exists()).toBe(false)
    expect(w.find('p').text()).toBe('one two three\nfour')
  })

  it('whole blocks, items, rows and boxes say what became of them', () => {
    const w = draw(patchOf([...SAMPLE, ' ', '-- [ ] ship the thing', '+- [x] ship the thing']))
    expect(w.findAll('li.rendered-new').map((l) => l.find('ins').exists())).toEqual([true])
    expect(w.findAll('del.rendered-old').map((d) => d.text())).toEqual(['A paragraph that goes away.'])
    expect(w.findAll('td del').map((d) => d.text())).toEqual(['30'])
    const lines = w.findAll('.rendered-line')
    expect(lines.map((l) => [l.element.localName, l.text()])).toEqual([
      ['del', 'npm test'],
      ['ins', 'pnpm test'],
      ['span', 'cd web'],
    ])
    const task = w.findAll('li').at(-1)!
    expect(task.find('del').text()).toBe('[ ]')
    expect(task.find('ins').text()).toBe('[x]')
    expect(task.text()).toContain('ship the thing')
  })

  it('numbered items keep their numbers', () => {
    const w = draw(patchOf(['-3. first', '-4. second', '+3. zeroth', '+4. first', '+5. second'], { start: 9 }))
    expect(w.findAll('ol')).toHaveLength(1)
    expect(w.findAll('li').map((l) => l.attributes('value'))).toEqual(['3', '4', '5'])
  })

  it('a word and its replacement are two words, whatever their formatting', () => {
    const w = draw(patchOf(['-See [the guide](https://a.test) and foo now.', '+See [the guide](https://b.test) and `foo` now.', ' ', ' | a | n |', ' |---|---|', '-| kept words | 5 |', '+| kept words | 10 |']))
    expect(w.find('p').text()).toBe('See the guide the guide and foo foo now.')
    // The space is in neither link, and words that have one between them get no other.
    expect(w.findAll('p a').map((a) => a.element.textContent)).toEqual(['the guide', 'the guide'])
    expect(draw(patchOf(['-Codes work once.', '+Codes work twice a day.'])).find('p').element.textContent).not.toContain('  ')
    expect(w.findAll('td').map((c) => c.text())).toEqual(['kept words', '5 10'])
    // One element still holds what both words are in.
    const bold = draw(patchOf(['-Lasts **30 days** now.', '+Lasts **14 days** now.']))
    expect(bold.findAll('strong').map((s) => s.text())).toEqual(['30 14 days'])
  })

  it('makes room beside long list numbers', () => {
    const wide = draw(patchOf([' 99. a', ' 100. b', '+101. c']))
    expect(wide.find('ol').classes()).toContain('rendered-long-numbers')
    expect(draw(patchOf([' 98. a', '+99. b'])).find('ol').classes()).toEqual([])
  })

  it('marks a changed address that is not opened', () => {
    for (const [a, b] of [['[here](docs/a.md)', '[here](docs/b.md)'], ['[here](#one)', '[here](#two)'], ['![here](img/a.png)', '![here](img/b.png)'], ['[![here](a.png)](b.md)', '[![here](c.png)](b.md)']]) {
      const w = draw(patchOf([`-Read ${a} first.`, `+Read ${b} first.`]))
      expect(w.find('.diff-note').exists(), a).toBe(false)
      expect([w.find('del').text(), w.find('ins').text()], a).toEqual(['here', 'here'])
    }
    const w = draw(patchOf([' Read [here][g] first.', ' ', '-[g]: docs/a.md', '+[g]: docs/b.md']))
    expect([w.find('del').text(), w.find('ins').text()]).toEqual(['here', 'here'])
  })

  it('says so when only a table is aligned anew', () => {
    const w = draw(patchOf([' | a | b |', '-|---|---|', '+|:-:|--:|', ' | 1 | 2 |']))
    expect(w.find('.diff-note').text()).toBe('Only list numbers or table alignment changed')
  })

  it('says so when only list numbers changed', () => {
    const w = draw(patchOf(['-3. one', '-4. two', '+1. one', '+2. two']))
    expect(w.find('.diff-note').text()).toBe('Only list numbers or table alignment changed')
    expect(w.findAll('li').map((l) => l.attributes('value'))).toEqual(['1', '2'])
  })

  it('split draws the old document beside the new one', () => {
    const w = draw(patchOf(SAMPLE), true)
    const cells = w.findAll('.rendered-cell')
    const olds = cells.filter((c) => c.classes('rendered-cell-old'))
    const news = cells.filter((c) => c.classes('rendered-cell-new'))
    // The old column comes first in the page.
    expect(cells.slice(0, olds.length).every((c) => c.classes('rendered-cell-old'))).toBe(true)
    const row = (c: (typeof cells)[number]) => (c.element as HTMLElement).style.gridRow
    const words = (list: typeof cells, text: string) => list.find((c) => c.text().includes(text))!
    expect(row(words(olds, 'Lasts'))).toBe(row(words(news, 'Lasts')))
    expect(words(olds, 'Lasts').text()).toBe('Lasts 30 days, then ends. See docs docs.')
    expect(words(news, 'Lasts').text()).toBe('Lasts 14 days, then ends. See docs docs.')
    expect(words(olds, 'Lasts').find('[data-ao-at]').exists()).toBe(false)
    expect(words(news, 'Lasts').find('[data-ao-old]').exists()).toBe(false)
    // An unchanged block's old copy can't be read, reached or commented on.
    const copy = words(olds, 'quoted')
    expect(copy.attributes('inert')).toBeDefined()
    expect(copy.find('[data-ao-at], [data-ao-old]').exists()).toBe(false)
    expect(words(news, 'quoted').attributes('inert')).toBeUndefined()
    // A removed and an added block between two matching ones share a row.
    const side = draw(patchOf([' Same.', ' ', '-Gone entirely now.', '+Something new instead here.', ' ', ' End.']), true)
    const rows = side.findAll('.rendered-cell').map((c) => [c.text(), row(c)])
    expect(rows).toEqual([
      ['Same.', '1'],
      ['Gone entirely now.', '2'],
      ['End.', '3'],
      ['Same.', '1'],
      ['Something new instead here.', '2'],
      ['End.', '3'],
    ])
  })

  it('Split reads an unchanged item or row once', () => {
    const w = draw(patchOf(SAMPLE), true)
    const inOld = (selector: string, text: string) => w.findAll(`.rendered-cell-old ${selector}`).find((e) => e.text().includes(text))!
    const inNew = (selector: string, text: string) => w.findAll(`.rendered-cell-new ${selector}`).find((e) => e.text().includes(text))!
    expect(inOld('li', 'apples').attributes('inert')).toBeDefined()
    expect(inOld('li', 'apples').find('[data-ao-at], [data-ao-old]').exists()).toBe(false)
    expect(inNew('li', 'apples').attributes('inert')).toBeUndefined()
    expect(inOld('li', 'pears').attributes('inert')).toBeUndefined()
    // Nor are parts of a changed quote or item read twice.
    const quote = draw(patchOf([' > Kept [here](https://a.test).', ' >', '-> Gone words now.', '+> Went words now.', ' ', ' - item', '-  - one two', '+  - one three', '+', '+  more']), true)
    const old = quote.findAll('.rendered-cell-old a, .rendered-cell-old p')
    expect(old.filter((e) => e.text().includes('here')).every((e) => e.element.closest('[inert]') !== null)).toBe(true)
    // A header names its column on each side.
    expect(inOld('tr', 'Name').attributes('inert')).toBeUndefined()
    // Unified draws it once, with nothing inert.
    expect(draw(patchOf(SAMPLE)).find('[inert]').exists()).toBe(false)
  })

  it('a diff fence draws as code, never a diff view', () => {
    const w = draw(patchOf(['+~~~diff', '+--- a/x', '++++ b/x', '+@@ -1 +1 @@', '+-a', '++b', '+~~~']))
    expect(w.find('.diff-view').exists()).toBe(false)
    expect(w.findComponent(CodeView).props('language')).toBe('diff')
  })
})
