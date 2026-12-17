<script setup lang="ts">
import { type VNode, computed, h, nextTick, onBeforeUnmount, ref, shallowRef, watch, withDirectives } from 'vue'
import { tokenClass } from './colours'
import { type TokenLine, highlightCode, highlighterState, queueHighlight } from './highlight'
import { FOLD_AT, type SourceLine, foldAt, splitLines } from './lines'
import { vScrollFocus } from './scrollFocus'
import { UNFOLD_EVENT } from './unfold'

// A code view (add-code-blocks D8, D14 to D17): one row per line, drawn plain
// at once and coloured when the highlighter and the language's grammar are
// ready. Only colours change then: the same text in the same layout. The
// rows joined are exactly the code; everything the view adds (title, Copy,
// Show All) is marked `data-ao-ui`, and line numbers are CSS, so comment
// anchors never count them. Past 20 lines the rest sits in one wrapper,
// hidden until found, so find in page reaches it. A still view (`interactive`
// false, in previews) listens to nothing and its controls are out of reach.
const props = withDefaults(
  defineProps<{
    code: string
    language?: string
    title?: string
    numbers: boolean
    interactive: boolean
    onColoured?: () => void
  }>(),
  { language: undefined, title: undefined, onColoured: undefined },
)

const lines = computed(() => splitLines(props.code))
const fold = computed(() => foldAt(lines.value.length))
const open = ref(false)
const tokens = shallowRef<TokenLine[] | undefined>()
const colour = ref<'pending' | 'done'>('pending')

/** Browsers without `hidden="until-found"` hide folded lines plainly. */
const untilFound = typeof document !== 'undefined' && 'onbeforematch' in document.body

// Colour once the highlighter is ready and the grammar prepared; a newer run wins.
let run = 0
watch(
  [() => props.code, () => props.language, highlighterState],
  async () => {
    const mine = ++run
    const state = highlighterState.value
    tokens.value = undefined
    colour.value = 'pending'
    if (state.status === 'loading') return
    let result: TokenLine[] | undefined
    if (state.status === 'ready') {
      const id = state.highlighter.language(props.language)
      if (id && (await state.highlighter.prepare(id)) && mine === run) {
        // One view per task (D21); skipped if a newer run started while it waited.
        result = await queueHighlight(() => (mine === run ? highlightCode(state.highlighter, props.code, id) : undefined))
      }
    }
    if (mine !== run) return
    tokens.value = result
    colour.value = 'done'
    await nextTick()
    if (mine === run) props.onColoured?.()
  },
  { immediate: true },
)

/** One row: the line's tokens (or its text, if they don't join to it exactly), then its line break. */
function row(line: SourceLine, index: number, lineTokens: TokenLine | undefined): VNode {
  const kids: (VNode | string)[] = []
  if (lineTokens && lineTokens.map((t) => t.text).join('') === line.text) {
    for (const t of lineTokens) {
      if (t.text === '') continue
      const name = tokenClass(t)
      kids.push(name ? h('span', { class: ['code-token', name] }, t.text) : t.text)
    }
  } else if (line.text !== '') kids.push(line.text)
  if (line.brk) kids.push('\n')
  return h('span', { class: 'code-row', 'data-n': index + 1 }, kids)
}

function reveal(): void {
  open.value = true
}

// Built with h(), not template markup: Vue keeps white space inside <pre>, so
// a template's line breaks and indentation would become code text.
const Code = () => {
  const rows = lines.value.map((line, i) => row(line, i, tokens.value?.[i]))
  const at = fold.value
  const body =
    at === undefined
      ? rows
      : [
          ...rows.slice(0, at),
          h(
            'span',
            {
              class: 'code-fold',
              'data-ao-fold': '',
              '^hidden': open.value ? null : untilFound ? 'until-found' : '',
              ...(props.interactive ? { onBeforematch: reveal, [`on:${UNFOLD_EVENT}`]: reveal } : {}),
            },
            rows.slice(at),
          ),
        ]
  // Named when interactive, and a tab stop while it scrolls, so a line too long for the box scrolls from the keyboard.
  if (!props.interactive) return h('pre', { class: 'code-pre' }, [h('code', body)])
  const pre = h('pre', { class: 'code-pre', role: 'group', 'aria-label': props.title || 'Code' }, [h('code', body)])
  return withDirectives(pre, [[vScrollFocus]])
}

/** What Copy says for 2 seconds after a copy; empty otherwise. */
const said = ref<'' | 'Copied' | 'Copy failed'>('')
let quiet: ReturnType<typeof setTimeout> | undefined

async function copy(): Promise<void> {
  let result: 'Copied' | 'Copy failed'
  try {
    await navigator.clipboard.writeText(props.code)
    result = 'Copied'
  } catch {
    result = 'Copy failed'
  }
  said.value = result
  clearTimeout(quiet)
  quiet = setTimeout(() => (said.value = ''), 2_000)
}

function toggle(): void {
  open.value = !open.value
}

onBeforeUnmount(() => {
  clearTimeout(quiet)
  run++
})

/** A control's attributes: still views get no listener and stay out of the tab order. */
const control = (onClick: () => void) =>
  props.interactive ? { onClick } : { disabled: true, tabindex: -1 }
</script>

<template>
  <div
    class="code-view"
    :class="{ 'code-view-numbered': numbers }"
    :data-ao-colour="colour"
    :data-digits="numbers ? String(lines.length).length : undefined"
  >
    <div class="code-bar" data-ao-ui>
      <span v-if="title" class="code-title">{{ title }}</span>
      <button type="button" class="code-copy" v-bind="control(copy)">{{ said || 'Copy' }}</button>
      <span class="code-status" role="status" aria-live="polite">{{ said }}</span>
    </div>
    <Code />
    <div v-if="fold !== undefined" class="code-more" data-ao-ui>
      <button type="button" class="code-show-all" :aria-expanded="open" v-bind="control(toggle)">
        {{ open ? `Show first ${FOLD_AT} lines` : `Show all ${lines.length} lines` }}
      </button>
    </div>
  </div>
</template>
