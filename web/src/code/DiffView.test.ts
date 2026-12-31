import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import CodeView from './CodeView.vue'
import DiffView from './DiffView.vue'
import { THREE_FILES } from './samples'

/** The text the anchor walker counts under `el`: every text node outside the view's parts. */
function walkerText(el: Element): string {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, (node) =>
    node instanceof Element
      ? ['data-ao-ui', 'data-ao-chart', 'data-ao-rendered'].some((name) => node.hasAttribute(name))
        ? NodeFilter.FILTER_REJECT
        : NodeFilter.FILTER_SKIP
      : NodeFilter.FILTER_ACCEPT,
  )
  let text = ''
  for (let node = walker.nextNode(); node; node = walker.nextNode()) text += node.nodeValue ?? ''
  return text
}

/** Whether `el` shows: neither it nor anything up to the view is `hidden`. */
const shown = (el: Element) => el.closest('[hidden]') === null

/** A git diff of one file `path` whose single hunk is `body`. */
function file(path: string, body: string[], oldStart = 1): string {
  const old = body.filter((l) => l[0] !== '+').length
  const now = body.filter((l) => l[0] !== '-').length
  const header = oldStart === 0 ? `@@ -0,0 +1,${now} @@` : `@@ -${oldStart},${old} +${oldStart},${now} @@`
  return [`diff --git a/${path} b/${path}`, `--- ${oldStart === 0 ? '/dev/null' : `a/${path}`}`, `+++ b/${path}`, header, ...body, ''].join('\n')
}

const context = (n: number) => Array.from({ length: n }, (_, i) => ` line ${i + 1}`)
const removed = (n: number) => Array.from({ length: n }, (_, i) => `-old ${i + 1}`)
const added = (n: number) => Array.from({ length: n }, (_, i) => `+new ${i + 1}`)

/** Seven small files, then the eighth with a 30-line run, so files 6 to 8 start collapsed. */
const MANY = [
  ...Array.from({ length: 7 }, (_, i) => file(`f${i + 1}.ts`, [' keep', `-was ${i}`, `+now ${i}`])),
  file('long.ts', [...context(10), ...removed(30), ...added(30)]),
].join('')

const draw = (patch: string, interactive = true) => mount(DiffView, { props: { patch, interactive }, attachTo: document.body })

afterEach(() => {
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

describe('DiffView', () => {
  it('diff_view_dom_order_is_the_patch_order', async () => {
    const preamble = 'commit 0123abc\n\n    A message\n\n'
    const blanks = `${THREE_FILES.replace('diff --git a/old.txt', '\n \ndiff --git a/old.txt')}\n\n  \n`
    const emptyContext = ['diff --git a/a.py b/a.py', '--- a/a.py', '+++ b/a.py', '@@ -1,3 +1,3 @@', ' def f():', '', '-    return 1', '+    return 2', ''].join('\n')
    for (const patch of [THREE_FILES, preamble + THREE_FILES, MANY, file('one.ts', [...context(10), ...removed(30), ...added(30)]), blanks, emptyContext]) {
      const w = draw(patch)
      const view = w.find('.diff-view').element
      expect(walkerText(view)).toBe(patch)
      // Split on every file: only a class changes, so the text is the same.
      for (const button of w.findAll('button[aria-pressed]')) await button.trigger('click')
      expect(w.findAll('.diff-file.diff-split').length).toBe(w.findAll('.diff-file').length)
      expect(walkerText(view)).toBe(patch)
      // Folds opened and every file expanded: still the same.
      for (const button of w.findAll('.diff-toggle[aria-expanded="false"], .code-show-all[aria-expanded="false"]')) await button.trigger('click')
      expect(walkerText(view)).toBe(patch)
      w.unmount()
    }
  })

  it('files_after_the_fifth_start_collapsed', async () => {
    const w = draw(MANY)
    const files = w.findAll('.diff-file')
    expect(files).toHaveLength(8)
    const toggles = files.map((f) => f.find('.diff-toggle'))
    expect(toggles.map((t) => t.attributes('aria-expanded'))).toEqual(['true', 'true', 'true', 'true', 'true', 'false', 'false', 'false'])
    expect(files.map((f) => shown(f.find('.diff-body').element))).toEqual([true, true, true, true, true, false, false, false])
    // A collapsed body is a fold too, so a comment inside it can open it.
    expect(files[5]!.find('.diff-body').attributes('data-ao-fold')).toBe('')
    await toggles[5]!.trigger('click')
    expect(toggles[5]!.attributes('aria-expanded')).toBe('true')
    expect(shown(files[5]!.find('.diff-body').element)).toBe(true)
    await toggles[0]!.trigger('click')
    expect(shown(files[0]!.find('.diff-body').element)).toBe(false)
    // The unfold event opens a collapsed file.
    files[6]!.find('.diff-body').element.dispatchEvent(new Event('ao-unfold'))
    await flushPromises()
    expect(toggles[6]!.attributes('aria-expanded')).toBe('true')
    // Five files or fewer: all open.
    const few = draw(THREE_FILES)
    expect(few.findAll('.diff-toggle').map((t) => t.attributes('aria-expanded'))).toEqual(['true', 'true', 'true'])
  })

  it('new_file_of_300_lines_folds_at_line_20', async () => {
    const w = draw(file('big.ts', added(300), 0))
    const rows = w.findAll('.diff-row.diff-added')
    expect(rows).toHaveLength(300)
    expect(rows.filter((r) => shown(r.element))).toHaveLength(20)
    const more = w.find('.code-show-all')
    expect(more.text()).toBe('Show all 300 lines')
    expect(more.attributes('aria-expanded')).toBe('false')
    expect(more.element.closest('[data-ao-ui]')).not.toBeNull()
    await more.trigger('click')
    expect(rows.filter((r) => shown(r.element))).toHaveLength(300)
    expect(more.text()).toBe('Show first 20 lines')
    expect(more.attributes('aria-expanded')).toBe('true')
    // A file of 20 lines or fewer has no Show All.
    expect(draw(file('small.ts', added(20), 0)).find('.code-show-all').exists()).toBe(false)
  })

  it('mixed_run_folds_at_the_same_pair_on_both_sides', async () => {
    const w = draw(file('mixed.ts', [...context(10), ...removed(30), ...added(30)]))
    const visible = (selector: string) => w.findAll(selector).filter((r) => shown(r.element)).map((r) => r.element.textContent)
    expect(visible('.diff-old .diff-row')).toEqual(removed(5).map((l) => `${l}\n`))
    expect(visible('.diff-new .diff-row')).toEqual(added(5).map((l) => `${l}\n`))
    expect(w.findAll('.diff-old .diff-row')).toHaveLength(30)
    expect(w.findAll('.diff-new .diff-row')).toHaveLength(30)
    // Every folded part opens together, and the file's folds carry `data-ao-fold`.
    const folds = w.findAll('.diff-body [data-ao-fold]')
    expect(folds.length).toBeGreaterThanOrEqual(2)
    folds.at(-1)!.element.dispatchEvent(new Event('beforematch'))
    await flushPromises()
    expect(visible('.diff-old .diff-row')).toHaveLength(30)
    expect(visible('.diff-new .diff-row')).toHaveLength(30)
  })

  it('mixed_run_fold_shows_a_short_side_whole', () => {
    const w = draw(file('short.ts', [...context(10), ...removed(2), ...added(30)]))
    const visible = (selector: string) => w.findAll(selector).filter((r) => shown(r.element))
    expect(visible('.diff-old .diff-row')).toHaveLength(2)
    expect(visible('.diff-new .diff-row')).toHaveLength(5)
    expect(w.find('.diff-more-removed').exists()).toBe(false)
  })

  it('mixed_run_fold_marks_hidden_removed_lines', async () => {
    const patch = file('mixed.ts', [...context(10), ...removed(30), ...added(30)])
    const w = draw(patch)
    const marker = w.find('.diff-more-removed')
    expect(marker.text()).toBe('25 more removed lines')
    expect(marker.attributes('data-ao-ui')).toBe('')
    // It stands right after the fifth removed line, inside the old side.
    const old = w.find('.diff-old').element
    expect(old.contains(marker.element)).toBe(true)
    const fifth = w.findAll('.diff-old .diff-row')[4]!.element
    expect(fifth.compareDocumentPosition(marker.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(walkerText(w.find('.diff-view').element)).toBe(patch)
    await w.find('.code-show-all').trigger('click')
    expect(w.find('.diff-more-removed').exists()).toBe(false)
    expect(walkerText(w.find('.diff-view').element)).toBe(patch)
    // One line: singular.
    const one = draw(file('one.ts', [...context(19), ...removed(2), ...added(3)]))
    expect(one.find('.diff-more-removed').text()).toBe('1 more removed line')
  })

  it('diff_marks_are_page_text', () => {
    const w = draw(THREE_FILES)
    const marks = { 'diff-added': '+', 'diff-removed': '-', 'diff-context': ' ' } as const
    for (const [kind, mark] of Object.entries(marks)) {
      const rows = w.findAll(`.diff-row.${kind}:not([data-ao-ui])`)
      expect(rows.length, kind).toBeGreaterThan(0)
      for (const row of rows) {
        expect(row.element.textContent!.startsWith(mark), row.element.textContent!).toBe(true)
        expect(row.find('.diff-mark').element.textContent).toBe(mark)
      }
    }
    // No mark comes from CSS, and no minus sign stands in for a hyphen.
    expect(w.html()).not.toContain('−')
    // Line numbers are attributes, drawn by CSS.
    const rs = w.findAll('.diff-file')[2]!.findAll('.diff-row:not([data-ao-ui])')
    expect(rs.map((r) => [r.attributes('data-o'), r.attributes('data-n')])).toEqual([
      ['1', '1'],
      ['2', undefined],
      [undefined, '2'],
      ['3', '3'],
    ])
  })

  it('diff_header_shows_paths_counts_and_gaps', () => {
    const rename = [
      'diff --git a/old.ts b/new.ts',
      'similarity index 90%',
      'rename from old.ts',
      'rename to new.ts',
      '--- a/old.ts',
      '+++ b/new.ts',
      '@@ -1,2 +1,2 @@',
      ' a',
      '-b',
      '+c',
      '@@ -21,2 +21,2 @@',
      ' d',
      '-e',
      '+f',
      'diff --git a/logo.png b/logo.png',
      'Binary files a/logo.png and b/logo.png differ',
      '',
    ].join('\n')
    const w = draw(rename)
    const [first, second] = w.findAll('.diff-file')
    expect(first!.find('.diff-head').attributes('data-ao-ui')).toBe('')
    expect(first!.find('.diff-path').text()).toBe('old.ts → new.ts')
    expect(first!.find('.diff-counts').text()).toBe('+2 -2')
    expect(first!.findAll('.diff-gap').map((g) => g.text())).toEqual(['18 unchanged lines'])
    expect(first!.find('.diff-gap').attributes('data-ao-ui')).toBe('')
    expect(second!.find('.diff-note').text()).toBe('Binary file not shown')
    // A first hunk after line 1 has a marker above it; one line is singular.
    const late = draw(file('late.ts', [' x', '-y', '+z'], 2))
    expect(late.findAll('.diff-gap').map((g) => g.text())).toEqual(['1 unchanged line'])
  })

  it('header_only_files_say_what_changed', () => {
    const text = [
      'diff --git a/a.ts b/b.ts',
      'similarity index 100%',
      'copy from a.ts',
      'copy to b.ts',
      'diff --git a/empty.txt b/empty.txt',
      'new file mode 100644',
      'index 0000000..e69de29',
      'diff --git a/gone.txt b/gone.txt',
      'deleted file mode 100644',
      'index e69de29..0000000',
      '',
    ].join('\n')
    const w = draw(text)
    expect(w.findAll('.diff-file').map((f) => f.find('.diff-note').text())).toEqual([
      'Copied without changes',
      'Empty file added',
      'Empty file deleted',
    ])
    for (const note of w.findAll('.diff-note')) expect(note.attributes('data-ao-ui')).toBe('')
    expect(walkerText(w.find('.diff-view').element)).toBe(text)
  })

  it('diff_files_are_named_groups', () => {
    const one = draw(THREE_FILES)
    const two = draw(THREE_FILES)
    const ids = new Set<string>()
    for (const w of [one, two]) {
      for (const f of w.findAll('.diff-file')) {
        expect(f.attributes('role')).toBe('group')
        const id = f.attributes('aria-labelledby')!
        const path = f.find('.diff-path')
        expect(path.attributes('id')).toBe(id)
        expect(ids.has(id), id).toBe(false)
        ids.add(id)
        expect(f.find('pre').attributes('aria-label')).toBe(`Diff of ${path.text()}`)
      }
    }
  })

  it('file_without_a_path_is_named_unnamed', () => {
    // A plain unified diff whose `---` and `+++` lines name nothing still parses; its group and code get a name.
    const w = draw(['--- ', '+++ ', '@@ -1 +1 @@', '-a', '+b', ''].join('\n'))
    const f = w.find('.diff-file')
    expect(f.find('.diff-path').text()).toBe('unnamed file')
    expect(f.find('pre').attributes('aria-label')).toBe('Diff of unnamed file')
  })

  it('git_file_without_paths_shows_as_code', () => {
    // A `diff --git` line whose paths can't be read, with no `---`/`+++` lines, isn't taken for an added file.
    const text = ['diff --git nothing-to-split', 'new file mode 100644', ''].join('\n')
    const w = draw(text)
    expect(w.find('.diff-file').exists()).toBe(false)
    expect(w.findComponent(CodeView).props('code')).toBe(text)
  })

  it('unparseable_patch_shows_as_code', () => {
    const errors = vi.spyOn(console, 'error')
    const fragment = '+added line\n-removed line\n'
    const w = draw(fragment)
    const code = w.findComponent(CodeView)
    expect(code.exists()).toBe(true)
    expect(code.props('code')).toBe(fragment)
    expect(code.props('language')).toBe('diff')
    expect(code.props('interactive')).toBe(true)
    expect(w.find('.code-copy').exists()).toBe(true)
    expect(w.find('.diff-file').exists()).toBe(false)
    expect(errors).not.toHaveBeenCalled()
  })

  it('diff_box_is_a_tab_stop_only_when_it_scrolls', async () => {
    const width = { scroll: 300, client: 300 }
    vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(() => width.scroll)
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(() => width.client)
    // jsdom has no ResizeObserver: a stand-in whose callbacks the test calls.
    const resized: (() => void)[] = []
    const observed: Element[] = []
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(cb: () => void) {
          resized.push(cb)
        }
        observe(el: Element) {
          observed.push(el)
        }
        disconnect() {}
      },
    )
    const w = draw(THREE_FILES)
    const tabStops = () => w.findAll('pre.diff-pre').map((p) => p.attributes('tabindex'))
    expect(tabStops()).toEqual([undefined, undefined, undefined])
    // Each box and its `<code>` are watched: Split widens only the code, not the box.
    for (const pre of w.findAll('pre.diff-pre')) {
      expect(observed).toContain(pre.element)
      expect(observed).toContain(pre.element.firstElementChild)
    }
    // Each file's box is rechecked when it or its code changes size, as in a narrower window or Split.
    width.scroll = 500
    for (const cb of resized) cb()
    expect(tabStops()).toEqual(['0', '0', '0'])
    width.scroll = 300
    for (const cb of resized) cb()
    expect(tabStops()).toEqual([undefined, undefined, undefined])
    for (const pre of w.findAll('pre.diff-pre')) expect(pre.attributes('role')).toBe('group')
    vi.restoreAllMocks()
  })

  it('diff_view_has_no_style_attribute', async () => {
    const w = draw(MANY)
    for (const button of w.findAll('button[aria-pressed]')) await button.trigger('click')
    expect(w.findAll('[style]')).toHaveLength(0)
    // A still view: controls out of reach, no listeners.
    const still = draw(MANY, false)
    for (const button of still.findAll('button')) {
      expect(button.attributes('disabled')).toBeDefined()
      expect(button.attributes('tabindex')).toBe('-1')
    }
    expect(still.findAll('[tabindex="0"]')).toHaveLength(0)
  })

  it('gutters_fit_line_numbers_past_99999', () => {
    // The widest number is the last line a hunk shows: 100,000 here, six digits.
    const w = draw(['diff --git a/big.ts b/big.ts', '--- a/big.ts', '+++ b/big.ts', '@@ -99998,3 +99998,3 @@', ' a', '-b', '+c', ' d', ''].join('\n'))
    expect(w.find('.diff-view').attributes('data-digits')).toBe('6')
    expect(w.find('.diff-row[data-n="100000"]').exists()).toBe(true)
    // 99,999 is still five.
    const five = draw(['diff --git a/big.ts b/big.ts', '--- a/big.ts', '+++ b/big.ts', '@@ -99997,3 +99997,3 @@', ' a', '-b', '+c', ' d', ''].join('\n'))
    expect(five.find('.diff-view').attributes('data-digits')).toBe('5')
    const css = readFileSync(join(process.cwd(), 'src/code/code.css'), 'utf8')
    for (const n of [3, 4, 5, 6, 7]) expect(css, `data-digits ${n}`).toContain(`.diff-view[data-digits='${n}']`)
  })

  it('collapsed_files_say_so_on_the_file', async () => {
    // A collapsed file carries a class, so the last one's header can round its bottom corners.
    const w = draw(MANY)
    const files = w.findAll('.diff-file')
    expect(files.map((f) => f.classes('diff-collapsed'))).toEqual([false, false, false, false, false, true, true, true])
    await files[7]!.find('.diff-toggle').trigger('click')
    expect(files[7]!.classes('diff-collapsed')).toBe(false)
    const css = readFileSync(join(process.cwd(), 'src/code/code.css'), 'utf8')
    expect(css).toContain('.diff-file.diff-collapsed:last-of-type .diff-head')
  })

  it('copied_patch_ends_in_a_line_break', async () => {
    // A Markdown fence's text loses its final line break; Copy puts it back, so `git apply` takes the copy.
    const writeText = vi.fn((_: string) => Promise.resolve())
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    const patch = ['diff --git a/a.txt b/a.txt', '--- a/a.txt', '+++ b/a.txt', '@@ -1,2 +1,2 @@', ' keep', '-old', '+new'].join('\n')
    const w = draw(patch)
    await w.find('.code-copy').trigger('click')
    await flushPromises()
    const copied = writeText.mock.calls[0]![0]
    expect(copied).toBe(`${patch}\n`)
    // The page text is unchanged: the anchor walker still counts the patch as written.
    expect(walkerText(w.find('.diff-view').element)).toBe(patch)
    // `git apply --check` takes the copy.
    const dir = mkdtempSync(join(tmpdir(), 'ao-apply-'))
    try {
      execFileSync('git', ['init', '-q'], { cwd: dir })
      writeFileSync(join(dir, 'a.txt'), 'keep\nold\n')
      writeFileSync(join(dir, 'change.patch'), copied)
      execFileSync('git', ['apply', '--check', 'change.patch'], { cwd: dir })
      writeFileSync(join(dir, 'change.patch'), patch)
      expect(() => execFileSync('git', ['apply', '--check', 'change.patch'], { cwd: dir, stdio: 'pipe' })).toThrow()
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('diff_copy_writes_the_file_patch', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    const w = draw(THREE_FILES)
    await w.findAll('.diff-file')[1]!.find('.code-copy').trigger('click')
    await flushPromises()
    expect(writeText).toHaveBeenCalledWith(
      'diff --git a/old.txt b/old.txt\ndeleted file mode 100644\nindex 1111111..0000000\n--- a/old.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-gone\n',
    )
    expect(w.findAll('.diff-file')[1]!.find('.code-copy').text()).toBe('Copied')
    expect(w.findAll('.diff-file')[0]!.find('.code-copy').text()).toBe('Copy')
  })

  it('rendered_button_only_on_markdown_files', () => {
    const renamed = 'diff --git a/c.md b/d.md\nsimilarity index 100%\nrename from c.md\nrename to d.md\n'
    const w = draw([file('docs/a.md', ['+a']), file('B.MARKDOWN', ['+b']), file('web/app.ts', ['+c']), renamed].join(''))
    expect(w.findAll('.diff-file').map((f) => f.find('.diff-rendered-toggle').exists())).toEqual([true, true, false, false])
    w.unmount()
    // A preview stays still.
    const still = draw(file('a.md', ['+a']), false)
    const button = still.find('.diff-rendered-toggle')
    expect(button.attributes()).toMatchObject({ disabled: '', tabindex: '-1', 'aria-pressed': 'false' })
  })

  it('rendered_keeps_the_patch_text', async () => {
    const write = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', { clipboard: { writeText: write } })
    const two = ['diff --git a/a.md b/a.md', '--- a/a.md', '+++ b/a.md', '@@ -3,2 +3,2 @@', ' # Title', '-old words', '+new words', '@@ -40 +40 @@', '-x', '+y', ''].join('\n')
    const other = file('b.md', ['+# Second', '+- item'])
    const patch = `commit 0123abc\n\n${file('one.ts', [' keep', '+more'])}${two}\n${other}`
    const w = draw(patch)
    const view = w.find('.diff-view').element
    const target = w.findAll('.diff-file')[1]!
    const press = (name: string) => target.find(`.diff-${name}-toggle`).trigger('click')
    expect(target.find('.diff-rendered').exists()).toBe(false)
    await press('rendered')
    expect(target.find('.diff-rendered-toggle').attributes('aria-pressed')).toBe('true')
    expect(shown(target.find('.diff-pre').element)).toBe(false)
    expect(target.find('.diff-rendered h1').text()).toBe('Title')
    expect(target.findAll('.diff-rendered .diff-gap').map((g) => g.text())).toEqual(['2 unchanged lines', '35 unchanged lines'])
    expect(w.findAll('.diff-rendered')).toHaveLength(1)
    expect(walkerText(view)).toBe(patch)
    const title = target.find('.diff-rendered h1 [data-ao-at]')
    expect(patch.slice(Number(title.attributes('data-ao-at'))).startsWith('Title\n-old words')).toBe(true)
    await press('split')
    expect(target.find('.rendered-split').exists()).toBe(true)
    expect(walkerText(view)).toBe(patch)
    await target.find('.code-copy').trigger('click')
    expect(write).toHaveBeenCalledWith(`${two}\n`)
    // The third file's offsets count the blank line between the files.
    const last = w.findAll('.diff-file')[2]!
    await last.find('.diff-rendered-toggle').trigger('click')
    expect(patch.slice(Number(last.find('h1 [data-ao-at]').attributes('data-ao-at'))).startsWith('Second')).toBe(true)
    await press('rendered')
    expect(target.find('.diff-rendered').exists()).toBe(false)
    expect(shown(target.find('.diff-pre').element)).toBe(true)
    expect(walkerText(view)).toBe(patch)
  })

  it('hidden rows return when a comment asks for them', async () => {
    const w = draw(file('a.md', ['-| a |', '+| b |']))
    await w.find('.diff-rendered-toggle').trigger('click')
    w.find('.diff-raw').element.dispatchEvent(new Event('ao-unfold'))
    await flushPromises()
    expect(w.find('.diff-rendered').exists()).toBe(false)
  })
})
