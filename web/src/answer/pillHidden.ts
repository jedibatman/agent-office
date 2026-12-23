// What the Ask pill keeps of each page for this tab, by `id:created_ms`
// (add-comments-everywhere D22). In memory, so it outlasts leaving a page and
// coming back, and a reload doesn't.

import { reactive } from 'vue'
import type { Notes } from './replyNotes'

/** The notes of the pages with Asks of yours, as they last were: which answers you haven't read. */
export const pageNotes = new Map<string, Notes>()

/**
 * The pages whose Ask pill you have hidden, each with how many of its replies
 * were known then: a new one brings the pill back. Asking again on the page
 * drops its entry.
 */
export const pillHidden = reactive(new Map<string, number>())
