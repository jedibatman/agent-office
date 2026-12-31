// A Markdown file's hunks drawn as a document with its changes marked
// (add-rendered-diff D5, D11 to D14). `renderedModel.ts` says what changed;
// this file draws it, in elements that only come from Markdown tokens
// (`tokens.ts`). Removed text is in `del` and added text in `ins`.
//
// Text that knows its place in the patch sits in spans that carry it:
// `data-ao-at` in the new version, `data-ao-old` on a removed line. A code
// view's host carries one offset per line in `data-ao-lines`. Comments use
// these to move between this view and the diff's rows (`comment/rendered.ts`).

import type { Token, Tokens } from 'marked'
import { type PropType, type VNode, computed, defineComponent, h, withDirectives } from 'vue'
import { type Child, type Draw, alignClass, drawBlocks, drawInline, fenceLanguage, headingTag, nest } from '../text/tokens'
import CodeView from './CodeView.vue'
import type { Hunk, PatchFile } from './patch'
import { type Block, type CodeLine, type Part, type RenderedHunk, type State, type Word, renderHunk } from './renderedModel'
import { vScrollFocus } from './scrollFocus'

/** Which version a part is drawn for: Split's columns, or one document with both. */
type View = 'both' | 'old' | 'new'

const NONE = -1
/** Offsets as one attribute; none for text the patch doesn't hold as written. */
const offset = (at: number) => (at === NONE ? undefined : at)

/** `text` in spans, one for each run that stands in the patch as it does here. */
function placed(text: string, at: readonly number[] | undefined, old: readonly number[] | undefined): Child[] {
  const out: Child[] = []
  const now = (i: number) => at?.[i] ?? NONE
  const was = (i: number) => old?.[i] ?? NONE
  const follows = (of: (i: number) => number, i: number) => (of(i - 1) === NONE ? of(i) === NONE : of(i) === of(i - 1) + 1)
  for (let from = 0; from < text.length; ) {
    let to = from + 1
    while (to < text.length && follows(now, to) && follows(was, to)) to++
    const part = text.slice(from, to)
    if (now(from) === NONE && was(from) === NONE) out.push(part)
    else out.push(h('span', { 'data-ao-at': offset(now(from)), 'data-ao-old': offset(was(from)) }, part))
    from = to
  }
  return out
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`

/** Text in the element that says it was removed or added. */
const changed = (state: State, kids: Child[]): Child[] => (state === 'same' ? kids : [h(state === 'old' ? 'del' : 'ins', kids)])
/** A space, drawn by the UI, between a replaced word and its replacement: as part of whatever holds both. */
function gapBetween(old: Word | undefined, now: Word): Word[] {
  if (old?.state !== 'old' || now.state !== 'new' || old.br || now.br || /\s$/.test(old.text) || /^\s/.test(now.text)) return []
  const apart = now.path.findIndex((wrap, i) => wrap.key !== old.path[i]?.key)
  return [{ text: ' ', token: now.token, path: apart < 0 ? now.path : now.path.slice(0, apart), state: 'same', at: undefined }]
}

/** The class of a block, item or row that was removed or added whole. */
const blockClass = (state: State) => (state === 'same' ? undefined : `rendered-${state}`)

/** The class of a block with changes in it: Split's sides have their own. */
const editedClass = (view: View) => (view === 'both' ? 'rendered-edited' : `rendered-edited rendered-edited-${view}`)
/** Whether a changed part inside an item is drawn with an edge itself; an item's line of text and its box aren't. */
const hasEdge = (part: Part) => !['text', 'checkbox'].includes((part.now ?? part.old).type)

/** Draws the copy of unchanged parts in Split's old column. Nothing reads or selects it, so it holds no offsets. */
const COPY: Draw = {
  strike: 's',
  text: (text) => [text],
  code: (code) => [h(CodeView, { code: code.text, language: fenceLanguage(code.lang), numbers: false, interactive: false })],
}

/** Draws one hunk's parts. */
class Drawing {
  constructor(
    private readonly hunk: RenderedHunk,
    private readonly interactive: boolean,
  ) {}

  /** How whole blocks are drawn: `state` says which version's lines they are on. `twins` adds an unchanged one's place on the old lines. */
  private context(state: State, twins: boolean): Draw {
    const places = (text: string, token: Token) => {
      const own = this.hunk.offsets(token, text)
      if (state === 'old') return { at: undefined, old: own }
      return { at: own, old: twins ? own.map((at) => this.hunk.twins.get(at) ?? NONE) : undefined }
    }
    return {
      strike: 's',
      text: (text, token) => {
        const { at, old } = places(text, token)
        return placed(text, at, old)
      },
      code: (code) => [this.code(code, state)],
      table: (table) => this.scrolling(table),
    }
  }

  /** A table, a tab stop while it is wider than its column, so that the keyboard can scroll it. */
  private scrolling(table: VNode): VNode {
    return this.interactive ? withDirectives(table, [[vScrollFocus]]) : table
  }

  /**
   * A code block as a code view, each of its rows placed by its line's offset:
   * where the line would start, and, after a colon, how many of its first
   * characters aren't there as written (spaces drawn for tabs).
   */
  private code(code: Tokens.Code, state: State): VNode {
    const at = this.hunk.offsets(code, code.text)
    let from = 0
    const lines = code.text.split('\n').map((line) => {
      const own = at.slice(from, from + line.length)
      from += line.length + 1
      const skip = own.findIndex((place) => place !== NONE)
      if (skip < 0) return NONE
      return skip === 0 ? own[0]! : `${own[skip]! - skip}:${skip}`
    })
    return h('div', { 'data-ao-lines': lines.join(' '), 'data-ao-side': state === 'old' ? 'old' : undefined }, [
      h(CodeView, { code: code.text, language: fenceLanguage(code.lang), numbers: false, interactive: this.interactive }),
    ])
  }

  /** Merged words: neighbours with the same formatting share its element, and those of one state its mark. */
  private words(words: readonly Word[], view: View): Child[] {
    const shown = words.filter((w) => view === 'both' || w.state === 'same' || w.state === view)
    return nest(
      shown.flatMap((w, i) => [...gapBetween(shown[i - 1], w), w]),
      (a, b) => a.key === b.key,
      (run) => {
        const out: Child[] = []
        for (let from = 0; from < run.length; ) {
          const { state } = run[from]!
          let to = from + 1
          while (to < run.length && run[to]!.state === state) to++
          out.push(...changed(state, this.run(run.slice(from, to), view)))
          from = to
        }
        return out
      },
    )
  }

  /** Words of one state and formatting, as the fewest spans. */
  private run(words: readonly Word[], view: View): Child[] {
    const out: Child[] = []
    let text = ''
    let at: number[] = []
    let old: number[] = []
    const flush = () => {
      if (text !== '') out.push(...placed(text, at, old))
      text = ''
      at = []
      old = []
    }
    for (const w of words) {
      if (w.br) {
        flush()
        out.push(h('br'))
        continue
      }
      text += w.text
      for (let i = 0; i < w.text.length; i++) {
        const now = view === 'old' ? NONE : (w.at?.[i] ?? NONE)
        const was = view === 'new' ? NONE : (w.old?.[i] ?? NONE)
        at.push(now)
        // On one line of both versions, one offset says it.
        old.push(was === now ? NONE : was)
      }
    }
    flush()
    return out
  }

  /** A changed code block, line by line. A code view can't mark lines, so it has no colours. */
  private lines(lines: readonly CodeLine[], view: View): VNode {
    const rows = lines
      .filter((l) => view === 'both' || l.state === 'same' || l.state === view)
      .map((l) => {
        const at = view === 'old' ? undefined : l.at
        // On one line of both versions, one offset says it.
        const old = view === 'new' || (at && l.old?.[0] === at[0]) ? undefined : l.old
        const kids = placed(l.text, at, old)
        return h(l.state === 'old' ? 'del' : l.state === 'new' ? 'ins' : 'span', { class: 'rendered-line' }, [...kids, '\n'])
      })
    const pre = (props: Record<string, string>) => h('pre', { class: 'code-pre', ...props }, [h('code', rows)])
    return h('div', { class: 'code-view' }, [
      this.interactive ? withDirectives(pre({ role: 'group', 'aria-label': 'Changed code' }), [[vScrollFocus]]) : pre({}),
    ])
  }

  /**
   * A whole block of one version (`same` for both), marked as removed or added
   * unless `plain`. A `still` one is a copy, that nothing reads or selects.
   */
  private block(block: Block, state: State, { twins = false, plain = false, still = false, tag = 'td' as 'td' | 'th' } = {}): Child[] {
    const draw = still ? COPY : this.context(state, twins)
    const shown = plain ? 'same' : state
    const inert = still ? '' : undefined
    const mark = (kids: Child[]): Child[] => changed(shown, kids)
    if (block.type === 'item') {
      return [h('li', { class: blockClass(shown), '^value': block.value, '^inert': inert }, mark(drawBlocks((block.token as Tokens.ListItem).tokens, draw)))]
    }
    if (block.type === 'row') {
      const cells = (block.cells ?? []).map((cell) => h(tag, { class: alignClass(cell.align) }, mark(drawInline(cell.tokens, draw))))
      return [h('tr', { class: blockClass(shown), '^inert': inert }, cells)]
    }
    const kids = drawBlocks([block.token], draw)
    // A task's box stands in its item's line.
    if (still) return [h(['text', 'checkbox'].includes(block.type) ? 'span' : 'div', { class: 'rendered-copy', '^inert': '' }, kids)]
    if (shown === 'same' || block.type === 'checkbox') return mark(kids)
    return [h(shown === 'old' ? 'del' : 'ins', { class: blockClass(shown) }, kids)]
  }

  part(part: Part, view: View, tag: 'td' | 'th' = 'td'): Child[] {
    switch (part.kind) {
      case 'same':
        if (view !== 'old') return this.block(part.now, 'same', { twins: view === 'both' || tag === 'td', tag })
        // In Split the new side has it too, and it is read once; but a header row names its column's cells.
        return this.block(part.old, 'old', { plain: true, still: tag === 'td', tag })
      case 'old':
        return view === 'new' ? [] : this.block(part.old, 'old', { tag })
      case 'new':
        return view === 'old' ? [] : this.block(part.now, 'new', { tag })
      case 'lines':
        return [this.lines(part.lines, view)]
      case 'words': {
        const { token } = view === 'old' ? part.old : part.now
        const element = token.type === 'heading' ? headingTag((token as Tokens.Heading).depth) : token.type === 'paragraph' ? 'p' : 'span'
        // A tight item's text has no box of its own: its item has the edge.
        return [h(element, { class: element === 'span' ? undefined : editedClass(view) }, this.words(part.words, view))]
      }
      case 'cells': {
        const cells = (view === 'old' ? part.old : part.now).cells ?? []
        return [
          h(
            'tr',
            part.cells.map((words, i) => h(tag, { class: alignClass(cells[i]?.align) }, this.words(words, view))),
          ),
        ]
      }
      case 'parts': {
        const block = view === 'old' ? part.old : part.now
        const kids = part.parts.flatMap((p) => this.part(p, view))
        if (block.type === 'item') {
          const edited = part.parts.some((p) => p.kind !== 'same' && !hasEdge(p))
          return [h('li', { class: edited ? editedClass(view) : undefined, '^value': block.value }, kids)]
        }
        if (block.type === 'blockquote') return [h('blockquote', kids)]
        if (block.type === 'table') return [this.scrolling(h('table', [h('thead', part.head ? this.part(part.head, view, 'th') : []), h('tbody', kids)]))]
        const last = block.type === 'list' ? Math.max(...part.parts.map((p) => (p.now ?? p.old).value ?? 0)) : 0
        return [h((block.token as Tokens.List).ordered ? 'ol' : 'ul', { class: last > 99 ? 'rendered-long-numbers' : undefined }, kids)]
      }
    }
  }

  /** The hunk as one document. `plain` leaves out the marks, for a new or deleted file: every block would have one (D12). */
  unified(plain: boolean): Child[] {
    if (!plain) return this.hunk.parts.flatMap((p) => this.part(p, 'both'))
    return this.hunk.parts.flatMap((p) => (p.now ? this.block(p.now, 'new', { plain }) : this.block(p.old, 'old', { plain })))
  }

  /** The hunk as two columns, the old one first in the page so that a drag stays in one; matching parts share a row (D14). */
  split(): VNode {
    const olds: VNode[] = []
    const news: VNode[] = []
    let row = 0
    const cell = (kids: Child[], side: State, at: number, still = false) =>
      h('div', { class: `rendered-cell rendered-cell-${side}`, style: { gridRow: at }, '^inert': still ? '' : undefined }, kids)
    // Removed and added parts between two matching ones stand side by side.
    let oldRow = 0
    let newRow = 0
    for (const part of this.hunk.parts) {
      if (part.kind === 'old') olds.push(cell(this.part(part, 'old'), 'old', (oldRow = Math.max(oldRow, row) + 1)))
      else if (part.kind === 'new') news.push(cell(this.part(part, 'new'), 'new', (newRow = Math.max(newRow, row) + 1)))
      else {
        row = Math.max(row, oldRow, newRow) + 1
        const same = part.kind === 'same'
        olds.push(cell(same ? drawBlocks([part.old.token], COPY) : this.part(part, 'old'), 'old', row, same))
        news.push(cell(this.part(part, same ? 'both' : 'new'), 'new', row))
      }
    }
    return h('div', { class: 'rendered-split' }, [...olds, ...news])
  }
}

/** Whether anything in a part is drawn as changed. */
const isMarked = (part: Part): boolean => (part.kind === 'parts' ? (part.head !== undefined && isMarked(part.head)) || part.parts.some(isMarked) : part.kind !== 'same')

/** The offset of each hunk in the patch, its file's being `base`. */
function hunkStarts(file: PatchFile, base: number): number[] {
  let at = base + file.headerLines.join('').length
  return file.hunks.map((hunk: Hunk) => {
    const start = at
    at += hunk.header.length
    for (const line of hunk.lines) at += line.raw.length + (line.noNewline?.length ?? 0)
    return start
  })
}

/** A file's hunks as a document, or, in Split, as the old one beside the new. */
export const RenderedDiff = defineComponent({
  name: 'RenderedDiff',
  props: {
    file: { type: Object as PropType<PatchFile>, required: true },
    /** Where the file starts in the patch text. */
    base: { type: Number, required: true },
    split: { type: Boolean, required: true },
    interactive: { type: Boolean, required: true },
  },
  setup(props) {
    const hunks = computed(() => {
      const starts = hunkStarts(props.file, props.base)
      try {
        return props.file.hunks.map((hunk, i) => renderHunk(hunk, starts[i]!))
      } catch {
        // The lexer gave up.
        return undefined
      }
    })
    const note = (text: string) => h('div', { class: 'diff-note', 'data-ao-ui': '' }, text)
    return () => {
      const list = hunks.value
      const { file } = props
      const root = (kids: Child[]) => h('div', { class: 'diff-rendered', 'data-ao-rendered': '' }, kids)
      if (!list) return root([note('This file can’t be shown rendered')])
      const whole = file.status === 'added' || file.status === 'deleted'
      const out: Child[] = []
      if (whole) out.push(note(file.status === 'added' ? 'New file' : 'Deleted file'))
      else if (!list.some((hunk) => hunk.parts.some(isMarked))) {
        const same = list.every((hunk) => hunk.parts.every((p) => p.kind === 'same'))
        out.push(note(same ? 'No visible changes when rendered' : 'Only list numbers or table alignment changed'))
      }
      for (const [i, hunk] of list.entries()) {
        const gap = file.hunks[i]!.gapBefore
        if (gap > 0) out.push(h('div', { class: 'diff-gap', 'data-ao-ui': '' }, plural(gap, 'unchanged line', 'unchanged lines')))
        const drawing = new Drawing(hunk, props.interactive)
        out.push(h('div', { class: 'rendered-hunk' }, props.split && !whole ? [drawing.split()] : drawing.unified(whole)))
      }
      return root(out)
    }
  },
})
