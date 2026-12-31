<script lang="ts">
let diffIds = 0
/** A new number for each diff view on the page. */
function nextDiffId(): number {
  return ++diffIds
}
</script>

<script setup lang="ts">
import { type VNode, computed, h, nextTick, onBeforeUnmount, ref, shallowRef, watch, withDirectives } from 'vue'
import Icon from '../icons/Icon.vue'
import CodeView from './CodeView.vue'
import { tokenClass } from './colours'
import { colourHunk } from './diffColour'
import { type TokenLine, highlighterState, queueHighlight, withinLimits } from './highlight'
import { FOLD_AT } from './lines'
import {
  type FoldPoint,
  type HunkPart,
  type PatchFile,
  type PatchLine,
  diffFoldAt,
  hunkParts,
  languagePath,
  lineCode,
  lineMark,
  parsePatch,
} from './patch'
import { RenderedDiff } from './RenderedDiff'
import { isMarkdownFile } from './renderedModel'
import { vScrollFocus } from './scrollFocus'
import { UNFOLD_EVENT } from './unfold'

// A diff view (add-code-blocks D6 to D8, D11, D12, D15 to D17): a parsed patch
// drawn file by file. Each row holds its patch line as written, its `+`, `-`
// or space first, so the rows (with each file's raw header lines, kept hidden
// in place, and the hunk headers) join to exactly the patch, in both layouts.
// Everything the view adds (file headers, controls, the unchanged-lines and
// more-removed markers, Split's second copy of context lines) is marked
// `data-ao-ui`, and line numbers are CSS, so comment anchors never count them.
// Split only changes a class: a run of changes is an old column then a new
// one, stacked in unified and side by side in Split. Rendered, on a Markdown
// file, hides its rows and draws them as a document beside them
// (add-rendered-diff D4), so the text the walker reads stays the patch. Past 20 lines of code a
// file folds into wrappers hidden until found; files after the fifth start
// collapsed. A patch that doesn't parse draws as code in the diff language.
const props = withDefaults(
  defineProps<{
    patch: string
    title?: string
    interactive: boolean
    onColoured?: () => void
  }>(),
  { title: undefined, onColoured: undefined },
)

/** Diffs of more files start with those after this many collapsed (D8). */
const OPEN_FILES = 5

/** This view's id base: a counter, since views in different report hosts are separate Vue roots. */
const uid = `ao-diff-${nextDiffId()}`

interface FileView {
  file: PatchFile
  /** Its hunks' parts, one list per hunk. */
  parts: HunkPart[][]
  fold: FoldPoint | undefined
  /** Lines of code: context, removed and added. */
  lines: number
  path: string
  /** Where it starts in the patch. */
  base: number
  /** Whether it can be shown Rendered. */
  markdown: boolean
}

const parsed = computed(() => parsePatch(props.patch))

const files = computed<FileView[]>(() => {
  let next = parsed.value?.preamble.length ?? 0
  return (
    parsed.value?.files.map((file) => {
      const base = next
      next += file.raw.length
      const parts = file.hunks.map(hunkParts)
      const lines = file.hunks.reduce((n, hunk) => n + hunk.lines.length, 0)
      const old = file.oldPath ?? ''
      const now = file.newPath ?? ''
      // A file whose header names no path still needs a name, for its group and its code.
      const path = (old && now && old !== now ? `${old} → ${now}` : now || old) || 'unnamed file'
      return { file, parts, fold: diffFoldAt(parts), lines, path, base, markdown: isMarkdownFile(file) }
    }) ?? []
  )
})

/** Per file: Show All pressed, the file open, Split pressed, Rendered pressed, and what Copy says. */
const open = ref<boolean[]>([])
const expanded = ref<boolean[]>([])
const split = ref<boolean[]>([])
const rendered = ref<boolean[]>([])
const said = ref<('' | 'Copied' | 'Copy failed')[]>([])
watch(
  files,
  (list) => {
    open.value = list.map(() => false)
    expanded.value = list.map((_, i) => list.length <= OPEN_FILES || i < OPEN_FILES)
    split.value = list.map(() => false)
    rendered.value = list.map(() => false)
    said.value = list.map(() => '')
  },
  { immediate: true },
)

/** The widest line number, for the gutters. */
const digits = computed(() => {
  let most = 0
  for (const { file } of files.value) {
    // The last line a hunk shows on each side.
    for (const hunk of file.hunks) most = Math.max(most, hunk.oldStart + hunk.oldCount - 1, hunk.newStart + hunk.newCount - 1)
  }
  return String(most).length
})

const colours = shallowRef<Map<PatchLine, TokenLine> | undefined>()
const colour = ref<'pending' | 'done'>('pending')

/** Browsers without `hidden="until-found"` hide folded lines plainly. */
const untilFound = typeof document !== 'undefined' && 'onbeforematch' in document.body

// Colour once the highlighter is ready and each file's grammar prepared; a newer run wins.
let run = 0
watch(
  [parsed, highlighterState],
  async () => {
    const mine = ++run
    const patch = parsed.value
    colours.value = undefined
    colour.value = 'pending'
    if (!patch) return
    const state = highlighterState.value
    if (state.status === 'loading') return
    let result: Map<PatchLine, TokenLine> | undefined
    if (state.status === 'ready' && withinLimits(props.patch)) {
      const h = state.highlighter
      const ids = patch.files.map((file) => {
        const path = languagePath(file)
        return path === undefined ? undefined : h.languageForPath(path)
      })
      const ready = await Promise.all(ids.map((id) => (id ? h.prepare(id) : Promise.resolve(false))))
      if (mine !== run) return
      const found = new Map<PatchLine, TokenLine>()
      // One job per file (D21), queued together so quick files share a task; a newer run skips the rest.
      await Promise.all(
        patch.files.map((file, i) => {
          const id = ids[i]
          if (!id || !ready[i]) return undefined
          return queueHighlight(() => {
            if (mine !== run) return
            for (const hunk of file.hunks) {
              for (const [line, tokens] of colourHunk(h, hunk, id) ?? []) found.set(line, tokens)
            }
          })
        }),
      )
      if (mine !== run) return
      result = found
    }
    if (mine !== run) return
    colours.value = result
    colour.value = 'done'
    await nextTick()
    if (mine === run) props.onColoured?.()
  },
  { immediate: true },
)

/** A line's code: its tokens when they join to it exactly, else its text. */
function code(line: PatchLine): (VNode | string)[] {
  const text = lineCode(line)
  const tokens = colours.value?.get(line)
  if (!tokens || tokens.map((t) => t.text).join('') !== text) return text === '' ? [] : [text]
  return tokens
    .filter((t) => t.text !== '')
    .map((t) => {
      const name = tokenClass(t)
      return name ? h('span', { class: ['code-token', name] }, t.text) : t.text
    })
}

/** A line's mark as text; none for a context line whose space was stripped. */
const mark = (line: PatchLine): VNode[] => {
  const text = lineMark(line)
  return text === '' ? [] : [h('span', { class: 'diff-mark' }, text)]
}

/** A patch line as a row: its mark, its code and its line break, as written; then its "No newline" line. */
function rows(line: PatchLine): VNode[] {
  const kids = [...mark(line), ...code(line)]
  if (line.raw.endsWith('\n')) kids.push('\n')
  const out = [h('span', { class: ['diff-row', `diff-${line.kind}`], 'data-o': line.old, 'data-n': line.new }, kids)]
  if (line.noNewline !== undefined) out.push(h('span', { class: 'diff-row diff-nonl' }, line.noNewline))
  return out
}

/** A wrapper of folded lines: hidden until found or opened. */
function fold(i: number, key: string, kids: VNode[]): VNode {
  const reveal = () => (open.value[i] = true)
  return h(
    'span',
    {
      key,
      class: 'diff-fold',
      'data-ao-fold': '',
      '^hidden': open.value[i] ? null : untilFound ? 'until-found' : '',
      ...(props.interactive ? { onBeforematch: reveal, [`on:${UNFOLD_EVENT}`]: reveal } : {}),
    },
    kids,
  )
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`

/** A context row, with its second copy for Split's new side. */
function contextPart(line: PatchLine): VNode {
  const [row, ...rest] = rows(line)
  const copy = h(
    'span',
    { class: 'diff-row diff-context diff-copy', 'data-ao-ui': '', 'data-n': line.new, 'aria-hidden': 'true' },
    [...mark(line), ...code(line)],
  )
  return h('span', { class: 'diff-ctx' }, [row!, copy, ...rest])
}

/** A run of changes: the old column, then the new; `shown` of each side before the fold, if it falls here. */
function changePart(i: number, part: Extract<HunkPart, { kind: 'change' }>, shown?: { removed: number; added: number }): VNode {
  const side = (lines: PatchLine[], keep: number | undefined, name: 'old' | 'new') => {
    const all = lines.map((line) => rows(line))
    if (keep === undefined || keep >= lines.length) return all.flat()
    const kids = all.slice(0, keep).flat()
    const hidden = lines.length - keep
    // In a run with both sides, the removed lines folded between shown groups are marked (D8).
    if (name === 'old' && part.added.length > 0 && !open.value[i]) {
      kids.push(h('span', { key: 'more', class: 'diff-more-removed', 'data-ao-ui': '' }, plural(hidden, 'more removed line', 'more removed lines')))
    }
    kids.push(fold(i, `fold-${name}`, all.slice(keep).flat()))
    return kids
  }
  return h('span', { class: 'diff-run' }, [
    h('span', { class: 'diff-old' }, side(part.removed, shown?.removed, 'old')),
    h('span', { class: 'diff-new' }, side(part.added, shown?.added, 'new')),
  ])
}

/** A file's hunks: gap markers, hunk headers and parts, with everything after its fold point in one wrapper. */
function body(i: number, view: FileView): VNode[] {
  const before: VNode[] = []
  const after: VNode[] = []
  const at = view.fold
  let index = 0
  for (const [n, hunk] of view.file.hunks.entries()) {
    const parts = view.parts[n]!
    // The fold falls at the start of a part when no line of it shows.
    const foldsAt = (k: number) => at !== undefined && (k > at.part || (k === at.part && at.removed + at.added === 0))
    const head: VNode[] = []
    if (hunk.gapBefore > 0) head.push(h('span', { class: 'diff-gap', 'data-ao-ui': '' }, plural(hunk.gapBefore, 'unchanged line', 'unchanged lines')))
    head.push(h('span', { class: 'diff-hunk' }, hunk.header))
    ;(foldsAt(index) ? after : before).push(...head)
    for (const part of parts) {
      const target = foldsAt(index) ? after : before
      if (part.kind === 'context') target.push(contextPart(part.line))
      else target.push(changePart(i, part, at?.part === index && !foldsAt(index) ? at : undefined))
      index++
    }
  }
  return after.length > 0 ? [...before, fold(i, 'fold-after', after)] : before
}

/** What a file with no hunks says instead (D18). */
function note(file: PatchFile): string | undefined {
  if (file.hunks.length > 0) return undefined
  if (file.status === 'binary') return 'Binary file not shown'
  if (file.status === 'renamed') return 'Renamed without changes'
  if (file.status === 'mode') return 'Mode changed'
  if (file.status === 'copied') return 'Copied without changes'
  if (file.status === 'added') return 'Empty file added'
  if (file.status === 'deleted') return 'Empty file deleted'
  return undefined
}

// Built with h(), not template markup: Vue keeps white space inside <pre>, so
// a template's line breaks and indentation would become patch text.
const Rows = (p: { index: number }) => {
  const view = files.value[p.index]!
  // Named when interactive, and a tab stop while it scrolls (`vScrollFocus`).
  if (!props.interactive) return h('pre', { class: 'diff-pre' }, [h('code', body(p.index, view))])
  const pre = h('pre', { class: 'diff-pre', role: 'group', 'aria-label': `Diff of ${view.path}` }, [h('code', body(p.index, view))])
  return withDirectives(pre, [[vScrollFocus]])
}

const quiet: (ReturnType<typeof setTimeout> | undefined)[] = []

async function copy(i: number): Promise<void> {
  let result: 'Copied' | 'Copy failed'
  try {
    // A patch ends in a line break; a Markdown fence's text loses its last one, and `git apply` needs it.
    const raw = files.value[i]!.file.raw
    await navigator.clipboard.writeText(raw.endsWith('\n') ? raw : `${raw}\n`)
    result = 'Copied'
  } catch {
    result = 'Copy failed'
  }
  said.value[i] = result
  clearTimeout(quiet[i])
  quiet[i] = setTimeout(() => (said.value[i] = ''), 2_000)
}

onBeforeUnmount(() => {
  for (const timer of quiet) clearTimeout(timer)
  run++
})

/** A control's attributes: still views get no listener and stay out of the tab order. */
const control = (onClick: () => void) => (props.interactive ? { onClick } : { disabled: true, tabindex: -1 })
/** A collapsed file's body opens on `ao-unfold`, as folded lines do (D15). */
const expand = (i: number) => (props.interactive ? { [`on:${UNFOLD_EVENT}`]: () => (expanded.value[i] = true) } : {})
/** Hidden rows come back on `ao-unfold`, sent when a comment is opened whose words Rendered doesn't draw (add-rendered-diff D7). */
const unrender = (i: number) => (props.interactive ? { [`on:${UNFOLD_EVENT}`]: () => (rendered.value[i] = false) } : {})
</script>

<template>
  <CodeView
    v-if="!parsed"
    :code="patch"
    language="diff"
    :title="title"
    :numbers="false"
    :interactive="interactive"
    :on-coloured="onColoured"
  />
  <div v-else class="diff-view" :data-ao-colour="colour" :data-digits="digits">
    <div v-if="title" class="diff-title" data-ao-ui>{{ title }}</div>
    <pre v-if="parsed.preamble" class="diff-preamble">{{ parsed.preamble }}</pre>
    <div
      v-for="(view, i) in files"
      :key="i"
      class="diff-file"
      :class="{ 'diff-split': split[i], 'diff-collapsed': !expanded[i] }"
      :data-ao-file="view.file.newPath ?? view.file.oldPath"
      role="group"
      :aria-labelledby="`${uid}-${i}`"
    >
      <div class="diff-head" data-ao-ui>
        <button type="button" class="diff-toggle" :aria-expanded="expanded[i]" v-bind="control(() => (expanded[i] = !expanded[i]))">
          <Icon :name="expanded[i] ? 'dropdown' : 'expand'" />
          <span :id="`${uid}-${i}`" class="diff-path">{{ view.path }}</span>
        </button>
        <span class="diff-counts">+{{ view.file.added }} -{{ view.file.removed }}</span>
        <button
          v-if="view.markdown"
          type="button"
          class="diff-rendered-toggle"
          :aria-pressed="rendered[i]"
          v-bind="control(() => (rendered[i] = !rendered[i]))"
        >
          Rendered
        </button>
        <button type="button" class="diff-split-toggle" :aria-pressed="split[i]" v-bind="control(() => (split[i] = !split[i]))">Split</button>
        <button type="button" class="code-copy" v-bind="control(() => copy(i))">{{ said[i] || 'Copy' }}</button>
        <span class="code-status" role="status" aria-live="polite">{{ said[i] }}</span>
      </div>
      <span class="diff-headers" hidden>{{ view.file.headerLines.join('') }}</span>
      <div class="diff-body" data-ao-fold :hidden="!expanded[i]" v-bind="expand(i)">
        <div v-if="note(view.file)" class="diff-note" data-ao-ui>{{ note(view.file) }}</div>
        <div class="diff-raw" :hidden="rendered[i]" v-bind="unrender(i)">
          <Rows v-if="view.file.hunks.length > 0" :index="i" />
          <div v-if="view.fold !== undefined" class="code-more" data-ao-ui>
            <button type="button" class="code-show-all" :aria-expanded="open[i]" v-bind="control(() => (open[i] = !open[i]))">
              {{ open[i] ? `Show first ${FOLD_AT} lines` : `Show all ${view.lines} lines` }}
            </button>
          </div>
        </div>
        <RenderedDiff v-if="rendered[i]" :file="view.file" :base="view.base" :split="split[i] ?? false" :interactive="interactive" />
      </div>
      <template v-if="view.file.blankAfter">{{ view.file.blankAfter }}</template>
    </div>
    <template v-if="parsed.trailer">{{ parsed.trailer }}</template>
  </div>
</template>
