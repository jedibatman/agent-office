<script setup lang="ts">
import { computed, nextTick, ref, shallowRef, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useNow } from '../agent/indicator'
import Icon from '../icons/Icon.vue'
import { PAGE_TYPE_ICONS, pageTypeName } from '../icons/map'
import type { Listing } from '../live'
import { ageText } from '../text/age'
import Skeleton from '../ui/Skeleton.vue'
import { focusInOrLost } from '../text/focus'
import type { PageSummary } from '../types'
import { finderRows } from './match'

// The keyboard finder: a modal dialog with a search box over the page list.
// It opens only through `open()`, which App calls from its Command-K key
// handler, and it moves the route only from a key press or a click inside
// it. The highlight is kept as a page id, so live changes never move it to
// another page; while the pointer rests on the results, their order holds
// (a deleted page's row greys in place) and applies when the pointer leaves.
const props = defineProps<{ listing: Listing | undefined }>()

const router = useRouter()
const now = useNow()
const dialog = ref<HTMLDialogElement>()
const box = ref<HTMLInputElement>()
const query = ref('')
const highlight = ref<string>()
const pointerIn = ref(false)
/** The listing the results are ordered from: the latest, except while the pointer rests on them. */
const applied = shallowRef(props.listing)
/** What had focus when the finder opened. */
let returnTo: Element | null = null

interface Row {
  id: string
  page: PageSummary
  gone: boolean
  waiting: boolean
}

const rows = computed<Row[]>(() => {
  const latest = props.listing
  const pages = new Map(latest?.pages.map((p) => [p.id, p]))
  const waiting = new Set(latest?.waiting)
  return (applied.value ? finderRows(applied.value, query.value) : []).map((shown) => {
    const page = pages.get(shown.id)
    return { id: shown.id, page: page ?? shown, gone: !page, waiting: !!page && waiting.has(shown.id) }
  })
})
const usable = computed(() => rows.value.filter((r) => !r.gone))
const emptyLine = computed(() => (!props.listing ? 'Loading pages' : rows.value.length === 0 ? 'No pages match.' : ''))

watch(
  () => props.listing,
  (listing) => {
    if (!pointerIn.value) applied.value = listing
  },
)
watch(pointerIn, (inside) => {
  if (!inside) applied.value = props.listing
})
// The highlight stays on its page while that page is listed, else goes to the first row.
watch(usable, (list) => {
  if (!list.some((r) => r.id === highlight.value)) highlight.value = list[0]?.id
})
// A new search starts from the top.
watch(query, () => {
  highlight.value = usable.value[0]?.id
})

const optionId = (id: string) => `finder-option-${encodeURIComponent(id)}`
const label = (page: PageSummary) => props.listing?.sessions[page.session]?.label ?? page.session.slice(0, 8)

/** Opens the finder, empty, with focus in its box. Only App's key handler calls this. */
function open(): void {
  const el = dialog.value
  if (!el || el.open) return
  returnTo = document.activeElement
  pointerIn.value = false
  applied.value = props.listing
  query.value = ''
  highlight.value = usable.value[0]?.id
  el.showModal()
  box.value?.focus()
}

function close(): void {
  dialog.value?.close()
}

/** On any close (Escape, Enter, a click): focus goes back where it was, if nothing else took it. */
function onClose(): void {
  pointerIn.value = false
  const back = returnTo
  returnTo = null
  if (back instanceof HTMLElement && back.isConnected && focusInOrLost(dialog.value) && document.activeElement !== back) {
    back.focus({ preventScroll: true })
  }
}

function choose(id: string): void {
  close()
  void router.push({ name: 'page', params: { id } })
}

function move(step: 1 | -1): void {
  const list = usable.value
  if (list.length === 0) return
  const at = list.findIndex((r) => r.id === highlight.value)
  const next = at < 0 ? 0 : Math.min(list.length - 1, Math.max(0, at + step))
  const id = list[next]!.id
  highlight.value = id
  void nextTick(() => document.getElementById(optionId(id))?.scrollIntoView({ block: 'nearest' }))
}

function onKeydown(e: KeyboardEvent): void {
  if (e.isComposing) return
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault()
    move(e.key === 'ArrowDown' ? 1 : -1)
  } else if (e.key === 'Enter') {
    e.preventDefault()
    if (highlight.value !== undefined) choose(highlight.value)
  }
}

/** Whether the last press landed on the backdrop (the dialog itself, outside its body). */
let pressedBackdrop = false

function onDialogPointerdown(e: PointerEvent): void {
  pressedBackdrop = e.target === dialog.value
}

/**
 * A click on the backdrop closes it, when the press was there too: a text
 * selection dragged out of the box and let go there keeps it open.
 */
function onDialogClick(e: MouseEvent): void {
  if (pressedBackdrop && e.target === dialog.value) close()
  pressedBackdrop = false
}

defineExpose({ open })
</script>

<template>
  <dialog
    ref="dialog"
    class="finder"
    aria-label="Find a page"
    @close="onClose"
    @pointerdown="onDialogPointerdown"
    @click="onDialogClick"
  >
    <div class="finder-body">
      <input
        ref="box"
        v-model="query"
        class="finder-box"
        type="text"
        role="combobox"
        aria-label="Find a page"
        placeholder="Find a page"
        aria-expanded="true"
        aria-autocomplete="list"
        aria-controls="finder-results"
        :aria-activedescendant="highlight !== undefined ? optionId(highlight) : undefined"
        aria-describedby="finder-hint"
        autocomplete="off"
        spellcheck="false"
        @keydown="onKeydown"
      />
      <ul
        id="finder-results"
        class="finder-results"
        role="listbox"
        aria-label="Pages"
        @pointerenter="pointerIn = true"
        @pointerleave="pointerIn = false"
        @mousedown.prevent
      >
        <li
          v-for="row in rows"
          :id="optionId(row.id)"
          :key="row.id"
          role="option"
          class="finder-row"
          :class="{ highlighted: row.id === highlight, gone: row.gone }"
          :aria-selected="row.id === highlight"
          :aria-disabled="row.gone || undefined"
          @click="row.gone || choose(row.id)"
        >
          <span class="finder-type"><Icon :name="PAGE_TYPE_ICONS[row.page.page_type]" :label="pageTypeName(row.page.page_type)" /></span>
          <span class="finder-title">{{ row.page.title }}</span>
          <span class="finder-state">
            <span v-if="row.waiting" class="tag waiting">Waiting</span>
            <span v-else-if="row.page.closed" class="tag closed">Closed</span>
          </span>
          <span class="finder-owner">{{ label(row.page) }}</span>
          <span class="finder-age">{{ ageText(row.page.updated_ms, now) }}</span>
        </li>
      </ul>
      <!-- Until the first listing: five skeleton rows, and the status line says so to assistive technology only. -->
      <Skeleton v-if="!listing" kind="finder" />
      <p class="finder-empty" :class="{ 'sr-only': !listing }" role="status">{{ emptyLine }}</p>
      <p id="finder-hint" class="finder-hint">Up and Down to move, Enter to open, Esc to close</p>
    </div>
  </dialog>
</template>
