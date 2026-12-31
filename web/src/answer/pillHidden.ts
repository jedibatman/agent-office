// What the Ask pill keeps of each page for this tab, by `id:created_ms`
// (add-comments-everywhere D22). In memory, so it outlasts leaving a page and
// coming back, and a reload doesn't.

import { reactive } from 'vue'
import { holdReload } from '../update/reload'
import type { Notes } from './replyNotes'

/** The notes of the pages with Asks of yours, as they last were: which answers you haven't read. */
export const pageNotes = new Map<string, Notes>()
// A reload would lose them, and with them an answer to your Ask that comes after you leave (reload-after-update D5).
holdReload('unsent', () => pageNotes.size > 0)

/**
 * The pages whose Ask pill you have hidden, each with how many of its replies
 * were known then: a new one brings the pill back. Asking again on the page
 * drops its entry.
 */
export const pillHidden = reactive(new Map<string, number>())

/** Drops all that is kept of page `id`: it is gone. */
export function forgetPill(id: string): void {
  // An id holds no colon, so this takes no other page's.
  for (const kept of [pageNotes, pillHidden]) for (const key of [...kept.keys()]) if (key.startsWith(`${id}:`)) kept.delete(key)
}
