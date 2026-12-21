// Opening a page's session in its agent host's app: what the page header, a
// list row and a card grid tile share (add-open-in-claude D10). The service
// does the opening, so the control is a button, and only the person's press
// calls it. Success says nothing: the app coming forward is the answer.

import { type Ref, ref } from 'vue'
import { ApiError, openSession } from '../api'

/**
 * The press for the page `pageId` names. A press while one is on its way
 * does nothing, so the button is never `disabled` and keeps focus. A
 * failure is put in `problem`, which each new press clears: a row and a tile
 * pass the line their Pin uses, so the latest message shows.
 */
export function useOpenSession(pageId: () => string, problem: Ref<string>) {
  const opening = ref(false)

  async function open(): Promise<void> {
    if (opening.value) return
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

  return { opening, open }
}
