<script setup lang="ts">
import { ulid } from 'ulid'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { forget, send, useOutbox } from '../answer/outbox'
import { unfoldTouched } from '../code/unfold'
import { outboxWord } from '../answer/status'
import type { PageWithAnswers } from '../types'
import ReportBody from './ReportBody.vue'
import { type Anchor, QUOTE_LIMIT, anchorOf, locate, quoteFits, rangeOf, readAnchor } from './anchor'

// A report: the service's `report_html`, drawn by `ReportBody` (sanitised
// into an open shadow root with its own stylesheet), and comments on what
// you select in it. Comments on the version shown are highlighted with the
// CSS Custom Highlight API, which leaves the report's DOM alone. A highlight
// inside folded code would never show, so each fill or recolour opens the
// folds the comments touch (add-code-blocks D15); a later repaint leaves a
// fold the reader closed again alone.
const props = defineProps<{ page: PageWithAnswers }>()

/** The registered highlight for comments. report.css styles `::highlight(ao-comment)`. */
const HIGHLIGHT = 'ao-comment'
/** M1's limit on comment text, counted as the service counts it: Unicode scalar values. */
const LIMIT = 4_000

/** The shadow root `ReportBody` draws the report in, once it has. */
let root: ShadowRoot | undefined

/** The anchor of the current selection, when it is inside the report and short enough to quote. */
const selected = ref<Anchor>()
/** The current selection is inside the report but over the quote limit. */
const tooLong = ref(false)
/** The comment being written: what it quotes, on the version it was selected on. */
const draft = ref<{ anchor: Anchor; version: number }>()
const text = ref('')
const box = ref<HTMLTextAreaElement>()

const trimmed = computed(() => text.value.trim())
const count = computed(() => Array.from(trimmed.value).length)
const over = computed(() => count.value > LIMIT)
const canSend = computed(() => count.value > 0 && !over.value)

const outbox = useOutbox(() => props.page.id)
/** This page's comments still on their way, or refused. */
const pending = computed(() => outbox.value.filter((i) => i.body.kind === 'comment'))

function itemText(data: unknown): string {
  const t = (data as { text?: unknown } | null)?.text
  return typeof t === 'string' ? t : ''
}

function itemQuote(anchor: unknown): string {
  return readAnchor(anchor)?.quote ?? ''
}

/** Draws the comments made on the version shown (older ones are listed only), and returns their ranges. */
function paint(): Range[] {
  if (!root || typeof Highlight === 'undefined') return []
  const shown = root
  const ranges = props.page.answers
    .filter((a) => a.kind === 'comment' && a.version === props.page.version)
    .map((a) => readAnchor(a.anchor))
    .map((a) => (a ? locate(shown, a) : null))
    .filter((r): r is Range => r !== null)
  if (ranges.length > 0) CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges))
  else CSS.highlights.delete(HIGHLIGHT)
  return ranges
}

/** Paints, then opens the folded code the comments touch. Opening changes no text, so the ranges stay valid. */
function paintAndUnfold(body: ShadowRoot): void {
  unfoldTouched(body, paint())
}

/** `ReportBody` has written the report (again): the old selection is gone, and the comments are drawn anew. */
function filled(body: ShadowRoot): void {
  root = body
  selected.value = undefined
  tooLong.value = false
  paintAndUnfold(body)
}

/**
 * A code view coloured after `filled`, replacing text nodes the highlights
 * and the selection ran over: paint again, and put the selection back from
 * its offsets, which colouring doesn't move (add-code-blocks D14).
 */
function recoloured(body: ShadowRoot): void {
  root = body
  const anchor = selected.value
  const range = anchor ? rangeOf(body, anchor.start, anchor.end) : null
  if (range) {
    document.getSelection()?.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset)
  }
  paintAndUnfold(body)
}

/** Reads the selection through `getComposedRanges`, which sees into the shadow root. */
function onSelection(): void {
  const selection = document.getSelection()
  const range = root && selection ? selection.getComposedRanges({ shadowRoots: [root] })[0] : undefined
  const anchor = root && range && !range.collapsed ? anchorOf(root, range) : null
  if (!anchor || anchor.quote.trim() === '') {
    selected.value = undefined
    tooLong.value = false
    return
  }
  tooLong.value = !quoteFits(anchor.quote)
  selected.value = tooLong.value ? undefined : anchor
}

function startComment(): void {
  if (!selected.value) return
  draft.value = { anchor: selected.value, version: props.page.version }
  void nextTick(() => box.value?.focus())
}

function cancel(): void {
  draft.value = undefined
  text.value = ''
}

function sendComment(): void {
  const d = draft.value
  if (!d || !canSend.value) return
  const clientId = ulid()
  void send({
    clientId,
    pageId: props.page.id,
    body: {
      kind: 'comment',
      version: d.version,
      client_id: clientId,
      data: { text: trimmed.value },
      anchor: { start: d.anchor.start, end: d.anchor.end, quote: d.anchor.quote },
    },
  })
  cancel()
}

onMounted(() => {
  document.addEventListener('selectionchange', onSelection)
})

onBeforeUnmount(() => {
  document.removeEventListener('selectionchange', onSelection)
  if (typeof Highlight !== 'undefined') CSS.highlights.delete(HIGHLIGHT)
  root = undefined
})

watch([() => props.page.answers, () => props.page.version], paint)
</script>

<template>
  <section class="report" aria-label="Report">
    <ReportBody
      class="report-host"
      :html="page.report_html ?? ''"
      :charts="page.data.format === 'markdown'"
      :state="page.state"
      :interactive="true"
      @filled="filled"
      @recoloured="recoloured"
    />
    <div v-if="selected || tooLong" class="comment-bar">
      <p v-if="tooLong" class="problem">Comments can quote at most {{ QUOTE_LIMIT }} characters.</p>
      <button v-else type="button" class="primary" @mousedown.prevent @click="startComment">Comment</button>
    </div>
    <div v-if="draft" class="comment-form" role="form" aria-label="Comment on the Report">
      <blockquote class="answer-quote">{{ draft.anchor.quote }}</blockquote>
      <textarea ref="box" v-model="text" aria-label="Comment" rows="3" placeholder="What should change here?"></textarea>
      <div class="message-tools">
        <span class="counter" :class="{ over }">{{ count.toLocaleString() }} / {{ LIMIT.toLocaleString() }}</span>
        <span class="comment-actions">
          <button type="button" @click="cancel">Cancel</button>
          <button type="button" class="primary" :disabled="!canSend" @click="sendComment">Send Comment</button>
        </span>
      </div>
      <p v-if="over" class="problem" role="alert">Comments are limited to {{ LIMIT.toLocaleString() }} characters.</p>
    </div>
    <ul v-if="pending.length > 0" class="comment-outbox">
      <li v-for="item in pending" :key="item.clientId">
        <blockquote class="answer-quote">{{ itemQuote(item.body.anchor) }}</blockquote>
        <span class="answer-text">{{ itemText(item.body.data) }}</span>
        <span class="muted outbox-state">{{ outboxWord(item.state, item.code) }}</span>
        <button v-if="item.state === 'failed'" type="button" @click="forget(item.clientId)">Dismiss</button>
      </li>
    </ul>
  </section>
</template>
