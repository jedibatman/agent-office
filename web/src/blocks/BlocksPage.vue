<script setup lang="ts">
import { computed, nextTick, provide, reactive, watch } from 'vue'
import type { Marks, Staged } from '../answer/types'
import { blockItem, itemKey } from '../comment/items'
import { blocksData } from '../pages/defaults'
import type { Block, BlockInput } from '../pages/shapes'
import { PAGE, setNote } from '../pages/stage'
import { useScopedId } from '../preview/scope'
import type { PageWithAnswers } from '../types'
import BlockList from './BlockList.vue'
import { fits } from './carry'
import { MAX_FIELD_CHARS } from './constants'
import { BLOCKS, type BlocksContext, numberText } from './context'
import { ROOT, blockKey } from './items'
import { isBlank, visibleInputs } from './showIf'
import { blockWork, checkValue, rowsAtFault, unanswered } from './validate'
import { blockInputs } from './values'

// A blocks page's body (add-block-pages D6): its blocks in order, each through
// its own component, shown as the staged values (defaults applied) say; then
// the page note. `interactive: false` (a preview) draws the same controls
// disabled with no listeners. `problem` is what the view's last Submit found
// first: from then on every shown input says what it still needs, and that
// input is brought into view (its folded groups opened).
const props = withDefaults(
  defineProps<{
    page: PageWithAnswers
    staged: Staged
    marks: Marks
    closed: boolean
    submitted?: Staged
    interactive?: boolean
    problem?: { input: string; seq: number }
  }>(),
  { submitted: undefined, interactive: true, problem: undefined },
)
const emit = defineEmits<{ stage: [s: Staged] }>()

const data = computed(() => blocksData(props.page.data))
const work = computed(() => blockWork(data.value.blocks, props.staged))
const visible = computed(() => visibleInputs(data.value.blocks, work.value.values, work.value.other))
const scoped = useScopedId()
const noteId = scoped('page-note')

/** Folded groups you opened, and open ones you closed, by item key. */
const opened = reactive(new Map<string, boolean>())

/**
 * The message under `input`'s control. A value its input refuses shows at
 * once, unless it is only unfinished (a `multi` under its `min`, a
 * `rows` missing rows); after a Submit that found a problem, every shown
 * input also says what it still needs.
 */
function messageFor(input: BlockInput): string | undefined {
  if (!visible.value.has(input.id)) return undefined
  const after = props.problem !== undefined
  const { values, other } = work.value
  if (Object.hasOwn(other, input.id)) {
    const text = (other[input.id] ?? '').trim()
    if (text === '') return after ? 'Say what you want.' : undefined
    return [...text].length > MAX_FIELD_CHARS ? `Keep it to ${numberText(MAX_FIELD_CHARS)} characters.` : undefined
  }
  const value = Object.hasOwn(values, input.id) ? values[input.id] : undefined
  if (value === undefined || isBlank(value)) return after && !input.optional ? unanswered(input) : undefined
  const message = checkValue(input, value)
  return message !== undefined && (after || !fits(input, value)) ? message : undefined
}

const ctx: BlocksContext = {
  staged: computed(() => props.staged),
  work,
  visible,
  marks: computed(() => props.marks),
  submitted: computed(() => props.submitted),
  disabled: computed(() => props.closed || !props.interactive),
  interactive: props.interactive,
  messageFor,
  isOpen: (key, folded) => opened.get(key) ?? !folded,
  toggle: (key, folded) => opened.set(key, !(opened.get(key) ?? !folded)),
  id: (path, part) => scoped(part === undefined ? `blk-${path}` : `blk-${path}-${part}`),
  stage: (s) => emit('stage', s),
}
provide(BLOCKS, ctx)

/** The path of the block that is, or holds the option that is, the item keyed `item`; and the keys of the groups around it, its own if it is one. */
function pathTo(
  blocks: readonly Block[],
  item: string,
  at: readonly number[] = [],
  parent = ROOT,
): { path: string; groups: string[] } | undefined {
  for (const [i, block] of blocks.entries()) {
    const steps = [...at, i]
    const path = steps.join('-')
    const isItem = itemKey(blockItem(block, steps)) === item
    if (block.type === 'group') {
      const key = blockKey(block, parent, i)
      if (isItem) return { path, groups: [key] }
      const inner = pathTo(block.blocks, item, steps, key)
      if (inner) return { path: inner.path, groups: [key, ...inner.groups] }
    } else if (isItem || ('options' in block && block.options.some((o) => itemKey({ kind: 'option', of: block.id, id: o.id }) === item))) {
      return { path, groups: [] }
    }
  }
  return undefined
}

/**
 * The control to focus for a problem with `input`, inside its block `el`:
 * Other's text box when Other is picked, the first choice of the first row
 * at fault for `rows`, else the first control there.
 */
function problemControl(el: HTMLElement, input: BlockInput): HTMLElement | null {
  const first = (within: ParentNode) => within.querySelector<HTMLElement>('input:not(:disabled), textarea:not(:disabled)')
  if (Object.hasOwn(work.value.other, input.id)) return el.querySelector<HTMLElement>('textarea:not(:disabled)') ?? first(el)
  if (input.type === 'rows') {
    const values = work.value.values
    const atFault = rowsAtFault(input, Object.hasOwn(values, input.id) ? values[input.id] : undefined)
    const r = input.rows.findIndex((row) => atFault.has(row.id))
    const body = el.querySelectorAll('.rows-table tbody')[r]
    if (body) return body.querySelector<HTMLElement>('input[type="radio"]:not(:disabled)') ?? first(el)
  }
  return first(el)
}

/** Opens the folded groups around the comment item keyed `item`, and its own if it is one; resolves once they are drawn. */
async function reveal(item: string): Promise<void> {
  for (const group of pathTo(data.value.blocks, item)?.groups ?? []) opened.set(group, true)
  await nextTick()
}
defineExpose({ reveal })

/** Opens the groups around input `id`, scrolls it into view (smoothly unless motion is reduced) and focuses its control. */
async function showProblem(id: string): Promise<void> {
  const item = itemKey({ kind: 'input', id })
  const at = pathTo(data.value.blocks, item)
  const input = blockInputs(data.value.blocks).find((i) => i.id === id)
  if (!at || !input) return
  await reveal(item)
  const el = document.getElementById(ctx.id(at.path))
  if (!el) return
  const still = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? true
  el.scrollIntoView({ block: 'center', behavior: still ? 'auto' : 'smooth' })
  problemControl(el, input)?.focus({ preventScroll: true })
}

watch(
  () => props.problem?.seq,
  (seq) => {
    if (seq !== undefined && props.problem && props.interactive) void showProblem(props.problem.input)
  },
)

function typeNote(e: Event): void {
  emit('stage', setNote(props.staged, PAGE, (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <div class="blocks-page">
    <div class="card blocks-body">
      <BlockList :blocks="data.blocks" path="" :parent-key="ROOT" :depth="0" />
    </div>
    <div v-if="data.allowNote" class="card note">
      <label :for="noteId" class="field-label">Note</label>
      <textarea
        :id="noteId"
        :value="staged.notes[PAGE] ?? ''"
        :disabled="closed || !interactive"
        rows="3"
        v-on="interactive ? { input: typeNote } : {}"
      ></textarea>
    </div>
  </div>
</template>
