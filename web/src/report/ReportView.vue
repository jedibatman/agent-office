<script setup lang="ts">
import { ulid } from 'ulid'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { forget, send, useOutbox } from '../answer/outbox'
import { outboxWord } from '../answer/status'
import type { PageWithAnswers } from '../types'
import { type Anchor, QUOTE_LIMIT, anchorOf, locate, quoteFits, readAnchor } from './anchor'
import css from './report.css?inline'
import { sanitizeReport } from './sanitize'

// A report: the service's `report_html`, sanitised into an open shadow root
// with its own stylesheet, and comments on what you select in it. Comments on
// the version shown are highlighted with the CSS Custom Highlight API, which
// leaves the report's DOM alone.
const props = defineProps<{ page: PageWithAnswers }>()

/** The registered highlight for comments. report.css styles `::highlight(ao-comment)`. */
const HIGHLIGHT = 'ao-comment'
/** M1's limit on comment text, counted as the service counts it: Unicode scalar values. */
const LIMIT = 4_000

let sheet: CSSStyleSheet | undefined
/**
 * The report stylesheet as a constructed sheet, shared by every report. The
 * CSP's style rule ('self' only) governs style elements, style attributes
 * and fetched sheets; a constructed sheet is CSSOM, like `el.style`, so it
 * needs no `<style>` element, no request and no change to the CSP.
 */
function reportSheet(): CSSStyleSheet {
  if (!sheet) {
    sheet = new CSSStyleSheet()
    sheet.replaceSync(css)
  }
  return sheet
}

const host = ref<HTMLElement>()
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

/** Draws the comments made on the version shown; older ones are listed only. */
function paint(): void {
  if (!root || typeof Highlight === 'undefined') return
  const shown = root
  const ranges = props.page.answers
    .filter((a) => a.kind === 'comment' && a.version === props.page.version)
    .map((a) => readAnchor(a.anchor))
    .map((a) => (a ? locate(shown, a) : null))
    .filter((r): r is Range => r !== null)
  if (ranges.length > 0) CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges))
  else CSS.highlights.delete(HIGHLIGHT)
}

/** Replaces the report's content with the sanitised fragment: never an HTML string. */
function fill(): void {
  if (!root) return
  root.replaceChildren(sanitizeReport(props.page.report_html ?? ''))
  selected.value = undefined
  tooLong.value = false
  paint()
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
  if (!host.value) return
  root = host.value.attachShadow({ mode: 'open' })
  root.adoptedStyleSheets = [reportSheet()]
  fill()
  document.addEventListener('selectionchange', onSelection)
})

onBeforeUnmount(() => {
  document.removeEventListener('selectionchange', onSelection)
  if (typeof Highlight !== 'undefined') CSS.highlights.delete(HIGHLIGHT)
  root = undefined
})

watch(() => props.page.report_html, fill)
watch([() => props.page.answers, () => props.page.version], paint)
</script>

<template>
  <section class="report" aria-label="Report">
    <div ref="host" class="report-host"></div>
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
