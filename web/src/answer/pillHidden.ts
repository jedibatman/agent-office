// The pages whose Ask pill you have hidden (add-comments-everywhere D22), by
// `id:created_ms`, each with how many of its replies were known then: a new
// one brings the pill back. Asking again on the page drops its entry. In
// memory for this tab, so leaving a page and coming back keeps its pill
// hidden, and a reload doesn't.

import { reactive } from 'vue'

export const pillHidden = reactive(new Map<string, number>())
