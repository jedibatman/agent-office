import { Blob as NodeBlob } from 'node:buffer'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Highlighter, Load } from './highlight'
import { SAMPLES } from './samples'

// jsdom's Blob has no `stream()`, which Shiki's engine reads its inlined binary with.
globalThis.Blob = NodeBlob as unknown as typeof Blob

type Seam = typeof import('./highlight')
type View = (typeof import('./CodeView.vue'))['default']
type Colours = typeof import('./colours')

/** Fresh copies of the seam, the view and the sheet, so each test starts the highlighter once. */
async function fresh(): Promise<{ seam: Seam; CodeView: View; colours: Colours }> {
  vi.resetModules()
  return { seam: await import('./highlight'), CodeView: (await import('./CodeView.vue')).default, colours: await import('./colours') }
}

/** Busy-waits past one task's slice of the queue (highlight.ts SLICE_MS), as a large highlight does. */
function slowly(): void {
  const until = performance.now() + 10
  while (performance.now() < until);
}

/** A highlighter that knows `ts` and colours every non-empty line as one red token. */
function fakeHighlighter(prepared: Promise<boolean> = Promise.resolve(true)): Highlighter {
  return {
    language: (name) => (name && ['ts', 'typescript'].includes(name.trim().toLowerCase()) ? 'typescript' : undefined),
    languageForPath: () => undefined,
    prepare: () => prepared,
    highlight: (code) => code.split('\n').map((line) => (line ? [{ text: line, light: '#cf222e', dark: '#ff7b72' }] : [])),
  }
}

/** A load that waits until `release` is called. */
function heldLoad(h: Highlighter): { load: Load; release: () => void } {
  let release!: () => void
  const gate = new Promise<void>((resolve) => (release = resolve))
  return { load: async () => (await gate, h), release }
}

/**
 * Runs a chain of `setTimeout(0)` ticks until `done()` or 200 ticks, recording
 * `progress()` at each: what other macrotasks saw while views were colouring.
 */
async function ticks(progress: () => number, done: () => boolean): Promise<number[]> {
  const seen: number[] = []
  for (let i = 0; i < 200 && !done(); i++) {
    await new Promise((resolve) => setTimeout(resolve, 0))
    seen.push(progress())
  }
  return seen
}

const lines = (n: number) => Array.from({ length: n }, (_, i) => `const line${i + 1} = ${i + 1}`).join('\n')

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('CodeView', () => {
  it('code_view_draws_plain_then_coloured', async () => {
    const { seam, CodeView } = await fresh()
    const { load, release } = heldLoad(fakeHighlighter())
    seam.startHighlighter(load)
    const onColoured = vi.fn()
    const code = 'const a = 1\n\nconst b = 2\n'
    const w = mount(CodeView, { props: { code, language: 'ts', numbers: true, interactive: true, onColoured } })
    const view = w.find('.code-view')
    expect(view.attributes('data-ao-colour')).toBe('pending')
    expect(w.find('pre code').element.textContent).toBe(code)
    expect(w.find('[class*="ao-tk-"]').exists()).toBe(false)
    expect(onColoured).not.toHaveBeenCalled()

    release()
    // Colouring runs in a task of its own (D21).
    await ticks(() => 0, () => view.attributes('data-ao-colour') === 'done')
    expect(view.attributes('data-ao-colour')).toBe('done')
    const tokens = w.findAll('.code-token')
    expect(tokens.map((t) => t.text())).toEqual(['const a = 1', 'const b = 2'])
    for (const t of tokens) expect(t.classes().some((c) => /^ao-tk-\d+$/.test(c))).toBe(true)
    expect(w.find('pre code').element.textContent).toBe(code)
    expect(onColoured).toHaveBeenCalledTimes(1)
  })

  it('views_colour_one_per_task', async () => {
    // D21: with the highlighter warm, five slow views colour in five tasks, so
    // other work (here a chain of setTimeout(0)) runs between them.
    const { seam, CodeView } = await fresh()
    const fake = fakeHighlighter()
    seam.startHighlighter(async () => ({ ...fake, highlight: (code, id) => (slowly(), fake.highlight(code, id)) }))
    await seam.whenSettled(1_000)
    const done: number[] = []
    for (let i = 0; i < 5; i++) {
      mount(CodeView, { props: { code: lines(3), language: 'ts', numbers: false, interactive: true, onColoured: () => done.push(i) } })
    }
    const seen = await ticks(() => done.length, () => done.length === 5)
    expect(done).toEqual([0, 1, 2, 3, 4])
    expect(seen.some((n) => n > 0 && n < 5), `progress seen by other tasks: ${seen}`).toBe(true)
  })

  it('colour_goes_pending_at_each_run', async () => {
    // A new run (here new code) marks the views pending until it is done, for code and diffs alike.
    vi.resetModules()
    const seam = await import('./highlight')
    const CodeView = (await import('./CodeView.vue')).default
    const DiffView = (await import('./DiffView.vue')).default
    seam.startHighlighter(async () => ({ ...fakeHighlighter(), languageForPath: () => 'typescript' }))
    await seam.whenSettled(1_000)
    const patch = (b: string) => ['diff --git a/a.ts b/a.ts', '--- a/a.ts', '+++ b/a.ts', '@@ -1 +1 @@', '-a', `+${b}`, ''].join('\n')
    const code = mount(CodeView, { props: { code: 'const a = 1', language: 'ts', numbers: false, interactive: true } })
    const diff = mount(DiffView, { props: { patch: patch('b'), interactive: true } })
    const state = () => [code.find('.code-view').attributes('data-ao-colour'), diff.find('.diff-view').attributes('data-ao-colour')]
    await ticks(() => 0, () => state().every((s) => s === 'done'))
    expect(state()).toEqual(['done', 'done'])
    await code.setProps({ code: 'const a = 2' })
    await diff.setProps({ patch: patch('c') })
    expect(state()).toEqual(['pending', 'pending'])
    await ticks(() => 0, () => state().every((s) => s === 'done'))
    expect(state()).toEqual(['done', 'done'])
  })

  it('diff_view_colours_one_file_per_task', async () => {
    // D21: a diff colours a file per job, and slow files take a task each, so a long patch doesn't hold the page either.
    vi.resetModules()
    const seam = await import('./highlight')
    const DiffView = (await import('./DiffView.vue')).default
    let calls = 0
    const h: Highlighter = {
      ...fakeHighlighter(),
      languageForPath: (path) => (path.endsWith('.ts') ? 'typescript' : undefined),
      highlight: (code, id) => (slowly(), calls++, fakeHighlighter().highlight(code, id)),
    }
    seam.startHighlighter(async () => h)
    await seam.whenSettled(1_000)
    const file = (n: number) => [`diff --git a/f${n}.ts b/f${n}.ts`, `--- a/f${n}.ts`, `+++ b/f${n}.ts`, '@@ -1 +1 @@', '-a', '+b', ''].join('\n')
    const onColoured = vi.fn()
    const w = mount(DiffView, { props: { patch: [1, 2, 3, 4].map(file).join(''), interactive: true, onColoured } })
    const seen = await ticks(() => calls, () => onColoured.mock.calls.length > 0)
    expect(onColoured).toHaveBeenCalledTimes(1)
    // Two sides per file, four files: eight calls, spread over several tasks.
    expect(calls).toBe(8)
    expect(seen.some((n) => n > 0 && n < 8), `progress seen by other tasks: ${seen}`).toBe(true)
    expect(w.find('.diff-view').attributes('data-ao-colour')).toBe('done')
  })

  it('code_view_stays_plain_when_it_cannot_colour', async () => {
    // An unknown language, a failed load, and a failed grammar each end plain and done.
    for (const [language, load] of [
      ['klingon', async () => fakeHighlighter()],
      ['ts', () => Promise.reject(new Error('no engine'))],
      ['ts', async () => fakeHighlighter(Promise.resolve(false))],
    ] as [string, Load][]) {
      const { seam, CodeView } = await fresh()
      const error = vi.spyOn(console, 'error').mockImplementation(() => undefined)
      seam.startHighlighter(load)
      const onColoured = vi.fn()
      const w = mount(CodeView, { props: { code: 'x = 1', language, numbers: false, interactive: true, onColoured } })
      await flushPromises()
      expect(w.find('.code-view').attributes('data-ao-colour'), language).toBe('done')
      expect(w.find('.code-token').exists()).toBe(false)
      expect(w.find('pre code').text()).toBe('x = 1')
      expect(onColoured).toHaveBeenCalledTimes(1)
      error.mockRestore()
    }
  })

  it('code_view_has_no_style_attribute', async () => {
    const { seam, CodeView, colours } = await fresh()
    seam.startHighlighter()
    expect(await seam.whenSettled(20_000)).toBeDefined()
    const rules = () => new Set([...colours.colourSheet().cssRules].map((r) => (r as CSSStyleRule).selectorText))
    for (const [id, code] of Object.entries(SAMPLES)) {
      const w = mount(CodeView, { props: { code, language: id, numbers: true, interactive: true } })
      await vi.waitFor(() => expect(w.find('.code-view').attributes('data-ao-colour')).toBe('done'), { timeout: 10_000 })
      expect(w.findAll('[style]'), id).toHaveLength(0)
      const tokens = w.findAll('.code-token')
      expect(tokens.length, id).toBeGreaterThan(0)
      for (const t of tokens) {
        const named = t.classes().filter((c) => c.startsWith('ao-tk-'))
        expect(named, id).toHaveLength(1)
        expect(rules().has(`.${named[0]}`), `${id}: ${named[0]}`).toBe(true)
      }
      expect(w.find('pre code').element.textContent, id).toBe(code)
      w.unmount()
    }
  }, 60_000)

  it('line_numbers_are_not_text', async () => {
    const { CodeView } = await fresh()
    const code = 'alpha\nbeta\ngamma'
    const w = mount(CodeView, { props: { code, numbers: true, interactive: true } })
    expect(w.find('.code-view').classes()).toContain('code-view-numbered')
    expect(w.findAll('.code-row').map((r) => r.attributes('data-n'))).toEqual(['1', '2', '3'])
    // The numbers are CSS: no digit in the view's text that isn't in the code.
    expect(w.element.textContent).not.toMatch(/\d/)
    // A fence's view numbers no lines.
    const fence = mount(CodeView, { props: { code, numbers: false, interactive: true } })
    expect(fence.find('.code-view').classes()).not.toContain('code-view-numbered')
  })

  it('code_box_takes_focus_and_a_name', async () => {
    // So a long line can be scrolled from the keyboard; a box that doesn't scroll
    // is no tab stop, and a still view stays out of the tab order.
    const { CodeView } = await fresh()
    const width = { scroll: 300, client: 300 }
    vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(() => width.scroll)
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(() => width.client)
    const w = mount(CodeView, { props: { code: 'x', numbers: false, interactive: true } })
    const pre = w.find('pre')
    expect(pre.attributes('tabindex')).toBeUndefined()
    width.scroll = 500
    await w.setProps({ code: 'a much longer line' })
    expect(pre.attributes('tabindex')).toBe('0')
    width.scroll = 300
    await w.setProps({ code: 'y' })
    expect(pre.attributes('tabindex')).toBeUndefined()
    width.scroll = 500
    expect(pre.attributes('role')).toBe('group')
    expect(pre.attributes('aria-label')).toBe('Code')
    const titled = mount(CodeView, { props: { code: 'x', title: 'main.ts', numbers: true, interactive: true } })
    expect(titled.find('pre').attributes('aria-label')).toBe('main.ts')
    const still = mount(CodeView, { props: { code: 'x', numbers: false, interactive: false } })
    expect(still.find('pre').attributes('tabindex')).toBeUndefined()
    vi.restoreAllMocks()
  })

  it('show_all_reveals_folded_lines', async () => {
    const { CodeView } = await fresh()
    const code = lines(45)
    const w = mount(CodeView, { props: { code, numbers: true, interactive: true }, attachTo: document.body })
    const fold = w.find('[data-ao-fold]')
    expect(fold.attributes('hidden')).toBe('until-found')
    expect(fold.findAll('.code-row')).toHaveLength(25)
    expect(fold.find('.code-row').attributes('data-n')).toBe('21')
    expect(w.findAll('pre code > .code-row')).toHaveLength(20)
    const toggle = w.find('button.code-show-all')
    expect(toggle.text()).toBe('Show all 45 lines')
    expect(toggle.attributes('aria-expanded')).toBe('false')
    // Out of comment anchors, like everything the view adds.
    expect(toggle.element.closest('[data-ao-ui]')).not.toBeNull()

    await toggle.trigger('click')
    expect(fold.attributes('hidden')).toBeUndefined()
    expect(toggle.text()).toBe('Show first 20 lines')
    expect(toggle.attributes('aria-expanded')).toBe('true')
    // Opening and closing changes no text.
    expect(w.find('pre code').element.textContent).toBe(code)

    await toggle.trigger('click')
    expect(fold.attributes('hidden')).toBe('until-found')
    expect(toggle.text()).toBe('Show all 45 lines')
    expect(w.findAll('.code-row')).toHaveLength(45)

    // Twenty lines fold nothing.
    const short = mount(CodeView, { props: { code: lines(20), numbers: true, interactive: true } })
    expect(short.find('[data-ao-fold]').exists()).toBe(false)
    expect(short.find('button.code-show-all').exists()).toBe(false)
    w.unmount()
  })

  it('unfold_event_opens_the_fold', async () => {
    const { CodeView } = await fresh()
    const w = mount(CodeView, { props: { code: lines(30), numbers: false, interactive: true } })
    const fold = w.find('[data-ao-fold]')
    fold.element.dispatchEvent(new Event('ao-unfold'))
    await w.vm.$nextTick()
    expect(fold.attributes('hidden')).toBeUndefined()
    expect(w.find('button.code-show-all').text()).toBe('Show first 20 lines')

    // Find in page's `beforematch` opens it too.
    const found = mount(CodeView, { props: { code: lines(30), numbers: false, interactive: true } })
    found.find('[data-ao-fold]').element.dispatchEvent(new Event('beforematch'))
    await found.vm.$nextTick()
    expect(found.find('[data-ao-fold]').attributes('hidden')).toBeUndefined()

    // A still view (a preview) listens to nothing, and its controls are out of reach.
    const still = mount(CodeView, { props: { code: lines(30), numbers: false, interactive: false } })
    const stillFold = still.find('[data-ao-fold]')
    stillFold.element.dispatchEvent(new Event('ao-unfold'))
    stillFold.element.dispatchEvent(new Event('beforematch'))
    await still.vm.$nextTick()
    expect(stillFold.attributes('hidden')).toBe('until-found')
    for (const b of still.findAll('button')) {
      expect(b.attributes()).toHaveProperty('disabled')
      expect(b.attributes('tabindex')).toBe('-1')
    }
    await still.find('button.code-show-all').trigger('click')
    expect(stillFold.attributes('hidden')).toBe('until-found')
  })

  it('copy_writes_the_source', async () => {
    const { CodeView } = await fresh()
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    const writeText = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } })
    const code = `${lines(45)}\n`
    const w = mount(CodeView, { props: { code, title: 'main.ts', numbers: true, interactive: true } })
    const copy = w.find('button.code-copy')
    expect(copy.text()).toBe('Copy')
    expect(w.find('.code-bar').attributes()).toHaveProperty('data-ao-ui')
    expect(w.find('.code-title').text()).toBe('main.ts')
    await copy.trigger('click')
    await flushPromises()
    // All of it, folded lines included.
    expect(writeText).toHaveBeenCalledWith(code)
    expect(copy.text()).toBe('Copied')
    const status = w.find('[role="status"]')
    expect(status.attributes('aria-live')).toBe('polite')
    expect(status.text()).toBe('Copied')
    vi.advanceTimersByTime(1_999)
    await w.vm.$nextTick()
    expect(copy.text()).toBe('Copied')
    vi.advanceTimersByTime(1)
    await w.vm.$nextTick()
    expect(copy.text()).toBe('Copy')
    expect(status.text()).toBe('')
  })

  it('copy_failure_says_so', async () => {
    const { CodeView } = await fresh()
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText: vi.fn().mockRejectedValue(new Error('denied')) } })
    const w = mount(CodeView, { props: { code: 'x', numbers: false, interactive: true } })
    const copy = w.find('button.code-copy')
    await copy.trigger('click')
    await flushPromises()
    expect(copy.text()).toBe('Copy failed')
    expect(w.find('[role="status"]').text()).toBe('Copy failed')
    vi.advanceTimersByTime(2_000)
    await w.vm.$nextTick()
    expect(copy.text()).toBe('Copy')
  })
})
