<script lang="ts">
import type { IconName } from '../icons/map'
import type { ListQuery } from './model'

/** One run of rows in a held list, with its own query; a null query shows no rows. */
export interface HeldSection {
  key: string
  heading: string
  /** Drawn beside the heading. */
  icon: IconName
  query: ListQuery | null
  /** Leave the whole section out while it has no rows. */
  hideWhenEmpty?: boolean
}

/** A pin or delete made from one of the list's rows. */
type Act = { id: string; pinned: boolean } | { id: string; deleted: true }
</script>

<script setup lang="ts">
import { computed, nextTick, onScopeDispose, ref, shallowRef, watch } from 'vue'
import { usePagePreviews } from '../data/usePagePreview'
import type { Listing } from '../live'
import Icon from '../icons/Icon.vue'
import { cardMoved, cardOpenIn, focusQuietly } from '../preview/rowCard'
import type { PageSummary } from '../types'
import { focusInOrLost } from '../text/focus'
import type { Layout } from './layout'
import ListHead from './ListHead.vue'
import PageRow from './PageRow.vue'
import PageTile from './PageTile.vue'
import RowDelete from './RowDelete.vue'
import { heldView, visibleRows } from './model'

// Rows that hold still under the pointer. While the pointer or keyboard
// focus is inside, a new listing only updates the rows shown in place (a
// deleted page's row greys out) and is counted on the first line; search,
// filter and sort apply at once over the listing last applied. Leaving,
// Show Now, or a listing that shows a pin or delete made from these rows
// applies the latest listing. Focus is touched only when it was inside at
// that moment: it stays on the same control of the same row, or goes to
// the list when that row is gone. A row's Delete opens one modal confirm
// step, kept outside the rows; when it closes with its page gone, the
// view's heading takes focus (`focusHeading`). `layout` picks how each
// section is drawn (design.md D4): a table of rows, or a list of tiles in
// the card grid; the hold, acts, the confirm step and focus restore are
// the same for both. In Cards every page shown has its preview watched, so
// its data stays live whether or not its tile draws it (D7).
const props = defineProps<{ listing: Listing; sections: HeldSection[]; layout: Layout }>()
const emit = defineEmits<{ focusHeading: [] }>()
defineSlots<{ empty(props: { section: string }): unknown }>()

const container = ref<HTMLElement>()
const pointerIn = ref(false)
const focusIn = ref(false)
// An open page card in this list holds it too: a row moved under a showing card would hide it.
const holding = computed(() => pointerIn.value || focusIn.value || cardOpenIn(container.value))

function snapshot(listing: Listing): Record<string, PageSummary[]> {
  return Object.fromEntries(props.sections.map((s) => [s.key, s.query ? visibleRows(listing, s.query) : []]))
}

/** The listing as of the last release: a query change re-runs over it. */
let applied = props.listing
/** Each section's rows as last applied, in order. */
const shown = shallowRef(snapshot(applied))
/** Pins and deletes from these rows not yet seen in a listing. */
let acts: Act[] = []
/** A release is putting focus back: the focus moves it causes are its own. */
let restoring = false
const rowDelete = ref<InstanceType<typeof RowDelete>>()

const views = computed(() =>
  props.sections.map((section) => {
    const view = section.query
      ? heldView(shown.value[section.key] ?? [], props.listing, section.query)
      : { rows: [], changed: [], pendingCount: 0 }
    return { section, ...view }
  }),
)
/** Pages a release would change, each counted once though it shows in several sections. */
const pending = computed(() => new Set(views.value.flatMap((v) => v.changed)).size)
const waiting = computed(() => new Set(props.listing.waiting))

/** Every page any section shows, each once, in Cards; none in List, which lets every watch go. */
const previewIds = computed<readonly string[]>(() =>
  props.layout === 'cards' ? [...new Set(views.value.flatMap((v) => v.rows.map((r) => r.id)))] : [],
)
const previews = usePagePreviews(previewIds)

function seen(listing: Listing, act: Act): boolean {
  const page = listing.pages.find((p) => p.id === act.id)
  return 'deleted' in act ? !page : page !== undefined && (page.pinned_ms !== null) === act.pinned
}

/**
 * Applies the latest listing; see the note at the top for focus. `ownMove`
 * is false only for a listing applied while nothing holds the list, which
 * never touches focus.
 */
function release(ownMove = true): void {
  const el = container.value
  const active = document.activeElement
  // Focus in the open confirm step, or in an open page card, stays there.
  const focusWasIn =
    ownMove &&
    !!el &&
    active instanceof HTMLElement &&
    el.contains(active) &&
    !active.closest('dialog, .page-card')
  const row = focusWasIn ? active.closest<HTMLElement>('[data-row]')?.dataset.row : undefined
  const role = focusWasIn ? active.closest<HTMLElement>('[data-role]')?.dataset.role : undefined
  applied = props.listing
  shown.value = snapshot(applied)
  acts = acts.filter((a) => !seen(applied, a))
  // Rows may have moved under an open card: it is placed again from its row.
  void nextTick(cardMoved)
  if (!focusWasIn) return
  restoring = true
  void nextTick(() => {
    restoring = false
    const host = container.value
    if (!host) return
    const control =
      row && role
        ? host.querySelector<HTMLElement>(`[data-row="${CSS.escape(row)}"] [data-role="${CSS.escape(role)}"]`)
        : null
    if (control && !control.closest('[inert]')) {
      // Put back by the UI, not the person: a title link doesn't open its card for it.
      if (document.activeElement !== control) focusQuietly(control)
    } else {
      // Focusable only while it holds focus, so a click on the list's
      // background never takes focus and holds the list.
      host.tabIndex = -1
      host.focus()
    }
    focusIn.value = host.contains(document.activeElement)
  })
}

watch(
  () => props.listing,
  (listing) => {
    if (acts.some((a) => seen(listing, a))) release()
    else if (!holding.value) release(false)
  },
)
watch(holding, (held) => {
  if (held) return
  // Once the hold ends, a pin or delete never seen can't release a later one.
  acts = []
  release()
})
// Search, filter and sort apply at once, over the listing last applied.
watch(
  () => JSON.stringify(props.sections.map((s) => [s.key, s.query])),
  () => {
    shown.value = snapshot(applied)
  },
)

function acted(act: Act): void {
  acts.push(act)
  if (seen(props.listing, act)) release()
}

/**
 * The confirm step closed. With its page gone (deleted there or
 * elsewhere), or focus lost, the list view's heading takes focus: the
 * row's Delete may be greyed in place or gone.
 */
function rowDeleteClosed(pageGone: boolean): void {
  if (pageGone || focusInOrLost(undefined)) emit('focusHeading')
}

function onFocusOut(e: FocusEvent): void {
  if (e.target === container.value) container.value?.removeAttribute('tabindex')
  if (restoring) return
  const next = e.relatedTarget
  if (next instanceof Node && container.value?.contains(next)) return
  focusIn.value = false
}

function onPointerLeave(): void {
  // Focus can be lost without an event (its element removed): check it here.
  focusIn.value = !!container.value?.contains(document.activeElement)
  pointerIn.value = false
}

// Focus landing anywhere else, even after it was lost without an event, ends the focus hold.
function onDocumentFocus(e: FocusEvent): void {
  if (restoring) return
  focusIn.value = e.target instanceof Node && !!container.value?.contains(e.target)
}
document.addEventListener('focusin', onDocumentFocus)
onScopeDispose(() => document.removeEventListener('focusin', onDocumentFocus))

const plural = (n: number) => `${n} ${n === 1 ? 'change' : 'changes'} waiting`
</script>

<template>
  <div
    ref="container"
    class="held-list"
    :data-layout="layout"
    role="group"
    aria-label="Pages"
    @pointerenter="pointerIn = true"
    @pointerleave="onPointerLeave"
    @focusout="onFocusOut"
  >
    <p class="held-line">
      <span aria-live="polite">{{ pending > 0 ? plural(pending) : '' }}</span>
      <button v-if="pending > 0" type="button" @click="release()">Show Now</button>
    </p>
    <template v-for="view in views" :key="view.section.key">
      <section
        v-if="!view.section.hideWhenEmpty || view.rows.length > 0"
        class="section"
        :class="`section-${view.section.key}`"
        :aria-labelledby="`held-${view.section.key}`"
      >
        <h2 :id="`held-${view.section.key}`"><Icon :name="view.section.icon" />{{ view.section.heading }}</h2>
        <ul
          v-if="view.rows.length > 0 && layout === 'cards'"
          class="tile-grid"
          role="list"
          :aria-labelledby="`held-${view.section.key}`"
        >
          <PageTile
            v-for="row in view.rows"
            :key="row.id"
            :data-row="`${view.section.key}:${row.id}`"
            :page="row.page"
            :owner="listing.sessions[row.page.session]"
            :waiting="!row.gone && waiting.has(row.id)"
            :gone="row.gone"
            :preview="previews.get(row.id)"
            @delete="rowDelete?.open(row.id, row.page.title)"
            @acted="acted"
          />
        </ul>
        <div v-else-if="view.rows.length > 0" class="list-table" role="table" :aria-labelledby="`held-${view.section.key}`">
          <ListHead />
          <div role="rowgroup" class="list-body">
            <PageRow
              v-for="row in view.rows"
              :key="row.id"
              :data-row="`${view.section.key}:${row.id}`"
              :page="row.page"
              :owner="listing.sessions[row.page.session]"
              :waiting="!row.gone && waiting.has(row.id)"
              :gone="row.gone"
              @delete="rowDelete?.open(row.id, row.page.title)"
              @acted="acted"
            />
          </div>
        </div>
        <slot v-else name="empty" :section="view.section.key" />
      </section>
    </template>
    <RowDelete ref="rowDelete" @acted="acted" @closed="rowDeleteClosed" />
  </div>
</template>
