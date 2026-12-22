// Opening a page's session in its agent host's app: what the page header, a
// list row and a card grid tile share. The service
// does the opening, so the control is a button, and only the person's press
// calls it. Success says nothing: the app coming forward is the answer.

import { type Ref, computed, nextTick, ref, watch } from 'vue'
import { ApiError, openSession } from '../api'

/**
 * The press for the page `pageId` names. A press while one is on its way
 * does nothing, so the button is never `disabled` and keeps focus. A
 * failure is put in `problem`, which each new press clears: a row and a tile
 * pass the line their Pin uses, so the latest message shows.
 *
 * `live` is the owner's `open_label`, null where there is nothing to open.
 * The button is drawn while `label` isn't null: when a session without a link
 * takes the page over, a focused button stays, `withdrawn` and doing nothing,
 * until focus leaves it, so an agent never takes focus away.
 */
export function useOpenSession(pageId: () => string, live: () => string | null | undefined, problem: Ref<string>) {
  const opening = ref(false)
  const focused = ref(false)
  const last = ref<string | null>(null)
  watch(live, (label) => (last.value = label ?? last.value), { immediate: true, flush: 'sync' })
  const withdrawn = computed(() => (live() ?? null) === null)
  const label = computed(() => live() ?? (focused.value ? last.value : null))

  function onFocus(): void {
    focused.value = true
  }

  /**
   * Not every blur is focus leaving. The window losing it, as when the app
   * comes forward, leaves the button the document's focus, and a card that
   * moves drops focus until the list puts it back in the same tick.
   */
  function onBlur(e: FocusEvent): void {
    const button = e.currentTarget
    void nextTick(() => {
      if (document.activeElement !== button) focused.value = false
    })
  }

  async function open(): Promise<void> {
    if (opening.value || withdrawn.value) return
    opening.value = true
    problem.value = ''
    try {
      await openSession(pageId())
    } catch (e) {
      problem.value = `Not opened (${e instanceof ApiError ? e.code : 'network'})`
    } finally {
      opening.value = false
    }
  }

  return { label, withdrawn, opening, onFocus, onBlur, open }
}
