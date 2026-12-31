<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { messageKey } from '../answer/messageKeys'
import { topInset } from '../top/inset'
import { MARGIN, carriedTo } from './layer'

// The compose box (add-comment-popover D3, D4, D19): written in place, under
// the selection's end, in the top layer (`popover="manual"`) and placed in
// page coordinates, kept inside the window. It holds its name on a heading
// line, the quote on one line, cut with "…" (the
// whole quote in its `title` and in the box's description), a text box, the
// counter, Cancel and Send, and the hint, which describes the text box. Keys
// follow the message box (`messageKey`): Enter sends, Enter with a modifier
// is a new line, an input method's Enter is left to it; Escape cancels. It
// is placed when it opens and when the window is resized, and moves with what
// it is on when the page changes under it (`carried`,
// keep-threads-beside-their-words D1), its text left alone.
// The card's reply box reuses it (`label: 'Reply'`). Inside the bottom sheet
// (D15) or a thread card it is drawn in the flow instead (`sheet`). Its text
// is a model (`v-model`), so the view keeps it when a new window width moves
// the box between its place and the sheet.

const props = defineProps<{
  quote: string
  /** The text box's name: "Comment", or "Reply" in a card. */
  label: string
  /** Where it hangs from, in page coordinates: the selection's end, at the bottom of its line. */
  at?: { x: number; y: number }
  sheet: boolean
  /**
   * Takes focus as it opens, and is brought into view: when the person's own
   * press of Comment or Reply opened it. Not when a new window width moved it
   * (the view gives focus back to whatever had it) or its card came back.
   */
  autofocus?: boolean
}>()
const emit = defineEmits<{ send: [text: string]; cancel: [] }>()

/** M1's limit on comment text, counted as the service counts it: Unicode scalar values. */
const LIMIT = 4_000
/** Space between the selection's line and the box. */
const GAP = 4

const quoteId = useId()
const hintId = useId()
const el = ref<HTMLElement>()
const box = ref<HTMLTextAreaElement>()
/** What is written so far; kept by the view through `v-model`, or here when nothing binds it. */
const text = defineModel<string>({ default: '' })
const place = ref<Record<string, string>>({})

const trimmed = computed(() => text.value.trim())
const count = computed(() => Array.from(trimmed.value).length)
const over = computed(() => count.value > LIMIT)
const canSend = computed(() => count.value > 0 && !over.value)

function position(): void {
  const at = props.at
  const node = el.value
  if (!at || !node || props.sheet) return
  const min = window.scrollX + MARGIN
  const max = window.scrollX + document.documentElement.clientWidth - MARGIN - node.offsetWidth
  place.value = { left: `${Math.max(min, Math.min(at.x, max))}px`, top: `${at.y + GAP}px` }
}

function send(): void {
  if (canSend.value) emit('send', trimmed.value)
}

/**
 * Enter sends and never adds a line, even with nothing to send; Enter with
 * any modifier is a new line, added through the browser's own editing so
 * Undo takes it back (as in the message box).
 */
function onTextKeydown(e: KeyboardEvent): void {
  const action = messageKey(e)
  if (action === 'default') return
  e.preventDefault()
  if (action === 'send') {
    // One held down since before the box had focus isn't a press here (rewriting-state-and-sent-threads D7).
    if (!e.repeat) send()
    return
  }
  const area = e.target as HTMLTextAreaElement
  if (!document.execCommand('insertText', false, '\n')) {
    area.setRangeText('\n', area.selectionStart, area.selectionEnd, 'end')
    area.dispatchEvent(new Event('input', { bubbles: true }))
  }
  if (area.selectionEnd === area.value.length) area.scrollTop = area.scrollHeight
}

/** Escape anywhere in the box cancels it; the page's own Escape handling then leaves it be. */
function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape' || e.isComposing || e.defaultPrevented) return
  e.preventDefault()
  emit('cancel')
}

onMounted(() => {
  if (!props.sheet) el.value?.showPopover()
  position()
  window.addEventListener('resize', position)
  // Opened by the person's own press of Comment or Reply: focus goes in, after any text it
  // already holds, and the whole box, Send and the hint included, is brought into view, no
  // further than it takes (focus alone would centre the text box).
  if (!props.autofocus) return
  void nextTick(() => {
    const area = box.value
    area?.focus({ preventScroll: true })
    area?.setSelectionRange(area.value.length, area.value.length)
    if (!props.sheet) el.value?.scrollIntoView({ block: 'nearest' })
  })
})
watch(() => props.at, position, { flush: 'post' })
onBeforeUnmount(() => window.removeEventListener('resize', position))

/**
 * How far down the page the box hangs from now, when what it is on moved `by` since it hung from `y`
 * with the page scrolled to `scroll`: it stays in the window if it was in it.
 */
function carried(y: number, by: number, scroll: number): number {
  const height = el.value?.offsetHeight ?? 0
  const to = carriedTo({ top: y + GAP, height, scroll }, by, { scroll: window.scrollY, window: window.innerHeight })
  if (!to.edge) return y + by
  const room = window.innerHeight - topInset() - 2 * MARGIN
  return window.scrollY + topInset() + MARGIN - GAP + (to.edge === 'head' ? 0 : Math.max(0, room - height))
}

/** The text box, for the view to give focus back to after a new window width moved the box. */
function textarea(): HTMLTextAreaElement | undefined {
  return box.value
}

defineExpose({ textarea, carried })
</script>

<template>
  <div
    ref="el"
    class="comment-box"
    :class="{ 'in-sheet': sheet }"
    :popover="sheet ? undefined : 'manual'"
    data-comment-surface="box"
    :aria-describedby="quote ? quoteId : undefined"
    :style="sheet ? undefined : place"
    @keydown="onKeydown"
  >
    <p class="comment-box-title">{{ label }}</p>
    <blockquote v-if="quote" :id="quoteId" class="comment-box-quote" :title="quote">{{ quote }}</blockquote>
    <textarea
      ref="box"
      v-model="text"
      :aria-label="label"
      :aria-describedby="hintId"
      rows="3"
      @keydown="onTextKeydown"
    ></textarea>
    <div class="comment-box-tools">
      <span class="counter" :class="{ over }">{{ count.toLocaleString() }} / {{ LIMIT.toLocaleString() }}</span>
      <span class="comment-box-actions">
        <button type="button" @click="emit('cancel')">Cancel</button>
        <button type="button" class="primary" :disabled="!canSend" @click="send">Send</button>
      </span>
    </div>
    <p :id="hintId" class="comment-box-hint">Enter to send, Shift with Enter for a new line</p>
  </div>
</template>
