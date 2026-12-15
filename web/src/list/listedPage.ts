// What a list row and a card grid tile share (add-card-layout D3): the fields
// they show, the Pin toggle and its failure line, focus inside them, and
// the guard that keeps a gone page's controls from acting. Each draws
// these its own way; the behaviour lives here once.

import { computed, ref } from 'vue'
import { useNow } from '../agent/indicator'
import { ApiError, api } from '../api'
import { pageTypeName } from '../icons/map'
import { ageText } from '../text/age'
import type { OwnerStatus, PageSummary, PinReply } from '../types'

/** A pin or unpin stored from a row or a tile. */
export interface PinAct {
  id: string
  pinned: boolean
}

export interface ListedPageProps {
  page: PageSummary
  owner?: OwnerStatus
  gone: boolean
}

export function useListedPage(props: ListedPageProps, acted: (act: PinAct) => void) {
  const now = useNow()
  const age = computed(() => ageText(props.page.updated_ms, now.value))
  const pinned = computed(() => props.page.pinned_ms !== null)
  const label = computed(() => props.owner?.label ?? props.page.session.slice(0, 8))
  const typeName = computed(() => pageTypeName(props.page.page_type))
  const pinning = ref(false)
  const problem = ref('')
  /** Focus is inside: a gone page's row or tile turns inert only once it leaves. */
  const focused = ref(false)

  function onFocusIn(): void {
    focused.value = true
  }

  function onFocusOut(e: FocusEvent): void {
    const host = e.currentTarget as HTMLElement
    if (!(e.relatedTarget instanceof Node && host.contains(e.relatedTarget))) focused.value = false
  }

  /** A gone page's link and buttons do nothing while focus keeps it from being inert. */
  function blockIfGone(e: Event): void {
    if (!props.gone) return
    // A row's page card's own controls (its Close) still work.
    if (e.target instanceof Element && e.target.closest('.page-card')) return
    e.preventDefault()
    e.stopPropagation()
  }

  /** Pins or unpins the page; every tab follows from the event. */
  async function togglePin(): Promise<void> {
    if (pinning.value) return
    const id = props.page.id
    const on = !pinned.value
    pinning.value = true
    problem.value = ''
    try {
      await api<PinReply>('PUT', `/api/pages/${encodeURIComponent(id)}/pin`, { pinned: on })
      acted({ id, pinned: on })
    } catch (e) {
      problem.value = `Not ${on ? 'pinned' : 'unpinned'} (${e instanceof ApiError ? e.code : 'network'})`
    } finally {
      pinning.value = false
    }
  }

  return { age, pinned, label, typeName, problem, focused, onFocusIn, onFocusOut, blockIfGone, togglePin }
}
