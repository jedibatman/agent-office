// The delete a person sends, shared by the page header, a list row and
// Clear Closed Pages.

import { clearEarlier } from '../answer/earlier'
import { clearStaged } from '../answer/staged'
import { ApiError, api } from '../api'
import type { DeletedPage } from '../types'

/** What a delete request came to: done, or refused with the service's code (`network` with no reply). */
export type DeleteOutcome = { ok: true; reply: DeletedPage } | { ok: false; code: string }

/**
 * Deletes page `id` with the Held count the person was shown: the service
 * refuses with `answers_pending` if it no longer matches. Done, the page's
 * staged work and earlier edits go too.
 */
export async function deletePage(id: string, heldShown: number): Promise<DeleteOutcome> {
  try {
    const reply = await api<DeletedPage>('DELETE', `/api/pages/${encodeURIComponent(id)}`, { held_shown: heldShown })
    clearStaged(id)
    clearEarlier(id)
    return { ok: true, reply }
  } catch (e) {
    return { ok: false, code: e instanceof ApiError ? e.code : 'network' }
  }
}

/**
 * The line a refused delete shows, or undefined when reading the page again
 * shows what happened instead: a count that changed, or a page already gone.
 */
export function deleteFailureLine(code: string): string | undefined {
  if (code === 'answers_pending' || code === 'not_found') return undefined
  // With no reply, the delete may have happened; a later read shows which.
  if (code === 'network') return 'The delete may not have gone through. Try again in a moment.'
  return `The page wasn't deleted (${code}).`
}
