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
import {
  type FunctionalComponent,
  TransitionGroup,
  computed,
  h,
  nextTick,
  onBeforeUpdate,
  onScopeDispose,
  reactive,
  ref,
  shallowRef,
  watch,
} from 'vue'
import { usePagePreviews } from '../data/usePagePreview'
import type { Listing } from '../live'
import Icon from '../icons/Icon.vue'
import { cardMoved, cardOpenIn, focusQuietly } from '../preview/rowCard'
import type { PageSummary } from '../types'
import { focusInOrLost, keyboardFocus } from '../text/focus'
import type { Layout } from './layout'
import ListHead from './ListHead.vue'
import PageRow from './PageRow.vue'
import PageTile from './PageTile.vue'
import RowDelete from './RowDelete.vue'
import { heldView, visibleRows } from './model'
import { TILE_CLICK_GUARD_MS, TILE_MOVE_MS } from './motion'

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
// section is drawn (add-card-layout D4): a table of rows, or a list of tiles in
// the card grid; the hold, acts, the confirm step and focus restore are
// the same for both. In Cards every page shown has its preview watched, so
// its data stays live whether or not its tile draws it (add-card-layout D7).
//
// `holdOnPointer` (the table) keeps the rule above. Without it (the card
// grid, add-card-layout D4 and D5) only keyboard focus inside
// (`:focus-visible` when it arrived) or the open confirm step holds; the
// pointer and a mouse click's focus don't, so listings apply as they come.
// Focus a mouse click left inside is put back quietly if an unheld update
// drops it. In Cards the tiles and sections slide, fade in and fade out
// (`TransitionGroup`); a leaving one is taken out of flow at its last box,
// inert and without its `data-row`, so neither a focus restore nor a click
// reaches it; and a tile that moved or arrived ignores pointer clicks for its
// move plus `TILE_CLICK_GUARD_MS`. Nothing here scrolls.
const props = defineProps<{ listing: Listing; sections: HeldSection[]; layout: Layout; holdOnPointer: boolean }>()
const emit = defineEmits<{ focusHeading: [] }>()
defineSlots<{ empty(props: { section: string }): unknown }>()

const container = ref<HTMLElement>()
const pointerIn = ref(false)
const focusIn = ref(false)
/** Focus inside came from the keyboard: it matched `:focus-visible` as it arrived. */
const keyboardFocusIn = ref(false)
/** The confirm step opened from these rows is open. */
const dialogOpen = ref(false)
// An open page card in this list holds it too: a row moved under a showing card would hide it.
const holding = computed(() =>
  props.holdOnPointer
    ? pointerIn.value || focusIn.value || cardOpenIn(container.value)
    : keyboardFocusIn.value || dialogOpen.value,
)

function snapshot(listing: Listing): Record<string, PageSummary[]> {
  return Object.fromEntries(props.sections.map((s) => [s.key, s.query ? visibleRows(listing, s.query) : []]))
}

/** The listing as of the last release: a query change re-runs over it. */
let applied = props.listing
/** Every session the listings have named since the last release, each as last seen. */
let known = applied.sessions
/**
 * A row's owner: a gone row whose session owned no other page is missing from
 * the latest listing, and keeps the one last seen, so none of its controls go
 * from under focus.
 */
const ownerOf = (session: string) => props.listing.sessions[session] ?? known[session]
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
/** The sections drawn: one that asks is left out while it has no rows. */
const drawn = computed(() => views.value.filter((v) => !v.section.hideWhenEmpty || v.rows.length > 0))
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
 * is false only for a listing applied while nothing holds the list: it
 * leaves focus alone unless the update dropped focus that was inside, which
 * it puts back without scrolling. `focusOptions` go to the focus a release
 * puts back otherwise.
 */
function release(ownMove = true, focusOptions?: FocusOptions): void {
  const el = container.value
  const active = document.activeElement
  // Focus in the open confirm step, or in an open page card, stays there.
  const focusWasIn =
    !!el && active instanceof HTMLElement && el.contains(active) && !active.closest('dialog, .page-card')
  const row = focusWasIn ? active.closest<HTMLElement>('[data-row]')?.dataset.row : undefined
  const role = focusWasIn ? active.closest<HTMLElement>('[data-role]')?.dataset.role : undefined
  const before = props.layout === 'cards' ? tilePlaces() : undefined
  applied = props.listing
  // Every row shown from here on is in this listing, and so is its session.
  known = applied.sessions
  shown.value = snapshot(applied)
  acts = acts.filter((a) => !seen(applied, a))
  // Rows may have moved under an open card: it is placed again from its row.
  void nextTick(cardMoved)
  if (before) void nextTick(() => guardMoved(before))
  if (!focusWasIn) return
  if (!ownMove) {
    // Nothing held the list, yet focus is inside (a mouse click's): leave
    // it alone unless the update dropped it (a moved tile put back in
    // place, or a leaving one turned inert). An agent's change never
    // scrolls the view, so neither does putting focus back after it.
    void nextTick(() => {
      const now = document.activeElement
      if (now === null || now === document.body || now.closest('[inert]')) {
        putFocusBack(row, role, { preventScroll: true })
      }
    })
    return
  }
  restoring = true
  void nextTick(() => {
    restoring = false
    const host = container.value
    if (!host) return
    putFocusBack(row, role, focusOptions)
    focusIn.value = host.contains(document.activeElement)
  })
}

/** Focus goes to control `role` of row `row` while it is shown and usable, else to the list itself. */
function putFocusBack(row: string | undefined, role: string | undefined, options?: FocusOptions): void {
  const host = container.value
  if (!host) return
  const control =
    row && role
      ? host.querySelector<HTMLElement>(`[data-row="${CSS.escape(row)}"] [data-role="${CSS.escape(role)}"]`)
      : null
  if (control && !control.closest('[inert]')) {
    // Put back by the UI, not the person: a title link doesn't open its card for it.
    if (document.activeElement !== control) focusQuietly(control, options)
  } else {
    // Focusable only while it holds focus, so a click on the list's
    // background never takes focus and holds the list.
    host.tabIndex = -1
    host.focus(options)
  }
}

/** When each tile (by its `data-row`) takes pointer clicks again, on the `performance.now()` clock. */
const movedUntil = shallowRef<ReadonlyMap<string, number>>(new Map())

/** Each tile's place, by its `data-row`: its section's top and its index there. */
function tilePlaces(): Map<string, string> {
  const places = new Map<string, string>()
  for (const view of drawn.value) {
    const key = view.section.key
    const top = container.value?.querySelector<HTMLElement>(`.section-${key}:not([inert])`)?.offsetTop ?? 0
    view.rows.forEach((r, i) => places.set(`${key}:${r.id}`, `${top} ${i}`))
  }
  return places
}

/** After a release, every tile that moved or arrived ignores pointer clicks for its move and the guard. */
function guardMoved(before: Map<string, string>): void {
  const now = performance.now()
  const still = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false
  const until = now + (still ? 0 : TILE_MOVE_MS) + TILE_CLICK_GUARD_MS
  const next = new Map([...movedUntil.value].filter(([, t]) => t > now))
  for (const [row, place] of tilePlaces()) if (before.get(row) !== place) next.set(row, until)
  movedUntil.value = next
}

/** Tiles still fading out, by section: its empty message waits for them. */
const leaving = reactive<Record<string, number>>({})

interface Box {
  top: number
  left: number
  width: number
  height: number
}

const boxOf = (el: HTMLElement): Box => ({
  top: el.offsetTop,
  left: el.offsetLeft,
  width: el.offsetWidth,
  height: el.offsetHeight,
})

/**
 * Every tile's and section's box before the update that may take some out:
 * read as each leaves, a later one would see the room the earlier ones left.
 */
let lastBoxes = new WeakMap<Element, Box>()
onBeforeUpdate(() => {
  if (props.layout !== 'cards' || !container.value) return
  const boxes = new WeakMap<Element, Box>()
  for (const el of container.value.querySelectorAll<HTMLElement>('.page-tile, .section')) boxes.set(el, boxOf(el))
  lastBoxes = boxes
})

/**
 * Takes a leaving tile or section out of flow at its last box (its
 * neighbours slide into the gap), and out of reach: inert, so nothing in it
 * takes focus or a click, and without `data-row`, so no focus restore
 * finds it.
 */
function leaveInPlace(el: Element): void {
  const box = el as HTMLElement
  const { top, left, width, height } = lastBoxes.get(box) ?? boxOf(box)
  box.style.position = 'absolute'
  box.style.top = `${top}px`
  box.style.left = `${left}px`
  box.style.width = `${width}px`
  box.style.height = `${height}px`
  box.inert = true
  delete box.dataset.row
}

function tileLeaving(key: string, el: Element): void {
  leaving[key] = (leaving[key] ?? 0) + 1
  leaveInPlace(el)
}

function tileLeft(key: string): void {
  leaving[key] = Math.max(0, (leaving[key] ?? 0) - 1)
}

// A section no longer drawn, or a layout switched, ends its tiles' leaves unheard.
watch([() => props.layout, () => drawn.value.map((v) => v.section.key)], ([layout, keys]) => {
  for (const key of Object.keys(leaving)) if (layout !== 'cards' || !keys.includes(key)) delete leaving[key]
})

/**
 * The sections: in Cards a group whose members fade in and out while the
 * ones below slide to their new place; in List drawn as they are.
 */
const Sections: FunctionalComponent<{ animate: boolean }> = (p, { slots }) =>
  p.animate
    ? h(TransitionGroup, { name: 'held-section', onBeforeLeave: leaveInPlace }, { default: slots.default })
    : slots.default?.()

watch(
  () => props.listing,
  (listing) => {
    known = { ...known, ...listing.sessions }
    if (acts.some((a) => seen(listing, a))) release()
    else if (!holding.value) release(false)
  },
)
watch(holding, (held) => {
  if (held) return
  // Once the hold ends, a pin or delete never seen can't release a later one.
  acts = []
  // In Cards the hold ends on focus moving (a mouse click inside, too); the
  // changes it lets through never scroll the view to the control put back.
  release(true, props.layout === 'cards' ? { preventScroll: true } : undefined)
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
  dialogOpen.value = false
}

/** A row's or tile's Delete: the confirm step opens, and holds the grid while open. */
function openDelete(id: string, title: string): void {
  dialogOpen.value = true
  rowDelete.value?.open(id, title)
}

function onFocusOut(e: FocusEvent): void {
  if (e.target === container.value) container.value?.removeAttribute('tabindex')
  if (restoring) return
  const next = e.relatedTarget
  if (next instanceof Node && container.value?.contains(next)) return
  focusIn.value = false
  keyboardFocusIn.value = false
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
  keyboardFocusIn.value = focusIn.value && keyboardFocus(e.target)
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
    <Sections :animate="layout === 'cards'">
      <section
        v-for="view in drawn"
        :key="view.section.key"
        class="section"
        :class="`section-${view.section.key}`"
        :aria-labelledby="`held-${view.section.key}`"
      >
        <h2 :id="`held-${view.section.key}`"><Icon :name="view.section.icon" />{{ view.section.heading }}</h2>
        <!-- Kept while the section shows, so its tiles can leave; hidden once it has none. -->
        <TransitionGroup
          v-if="layout === 'cards'"
          tag="ul"
          name="tile"
          class="tile-grid"
          role="list"
          :aria-labelledby="`held-${view.section.key}`"
          :hidden="view.rows.length === 0 && !leaving[view.section.key]"
          @before-leave="(el: Element) => tileLeaving(view.section.key, el)"
          @after-leave="tileLeft(view.section.key)"
          @leave-cancelled="tileLeft(view.section.key)"
        >
          <PageTile
            v-for="row in view.rows"
            :key="row.id"
            :data-row="`${view.section.key}:${row.id}`"
            :page="row.page"
            :owner="ownerOf(row.page.session)"
            :waiting="!row.gone && waiting.has(row.id)"
            :gone="row.gone"
            :preview="previews.get(row.id)"
            :moved-until="movedUntil.get(`${view.section.key}:${row.id}`)"
            @delete="openDelete(row.id, row.page.title)"
            @acted="acted"
          />
        </TransitionGroup>
        <div v-else-if="view.rows.length > 0" class="list-table" role="table" :aria-labelledby="`held-${view.section.key}`">
          <ListHead />
          <div role="rowgroup" class="list-body">
            <PageRow
              v-for="row in view.rows"
              :key="row.id"
              :data-row="`${view.section.key}:${row.id}`"
              :page="row.page"
              :owner="ownerOf(row.page.session)"
              :waiting="!row.gone && waiting.has(row.id)"
              :gone="row.gone"
              @delete="openDelete(row.id, row.page.title)"
              @acted="acted"
            />
          </div>
        </div>
        <slot v-if="view.rows.length === 0 && !leaving[view.section.key]" name="empty" :section="view.section.key" />
      </section>
    </Sections>
    <RowDelete ref="rowDelete" @acted="acted" @closed="rowDeleteClosed" />
  </div>
</template>
