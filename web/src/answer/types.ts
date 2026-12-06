// What you have staged on a page before Submit, and which items a new
// version marked. Item keys: `q:<question id>`, `a:<ask id>`, `d:<draft id>`,
// `s:<section index>` and `p:summary` (a plan's header); `page` is the page as
// a whole (its note, a plan's verdict).

import type { DecisionsData, DraftData, OptionsData, PlanData } from '../pages/shapes'

export interface Staged {
  /** The version the choices were made on. */
  version: number
  /**
   * The page's `created_ms`: a page deleted and published again under the
   * same id is another page, and gets none of this work. Absent in work
   * saved before pages could be deleted.
   */
  created?: number
  /** Item key to the fingerprint of the item as shown. */
  prints: Record<string, string>
  /** `q:` key to the picked option id; `a:` key to the picked choice. */
  values: Record<string, string>
  /** `q:` key to Other text. A key here means Other is picked, even with empty text. */
  other: Record<string, string>
  /** `page`, `a:` or `d:` key to a note. */
  notes: Record<string, string>
  /** `page` to a plan verdict (`approve`, `changes`); `d:` key to a draft verdict (`approve`, `change`, `skip`). */
  verdicts: Record<string, string>
  /** `d:` key to edited text and `base`, the agent text the edit started from. */
  drafts: Record<string, { text: string; base: string }>
  /**
   * The client id of an answer of exactly this work for `version` that a tab
   * has sent and has no reply for yet. Kept in storage so another tab that
   * submits the same work sends the same id, and the service stores it once.
   */
  sending?: string
  /**
   * The version whose answer of yours this work was pre-picked from, while
   * you haven't changed it: the form says so, and a new version picks it
   * again from your answer rather than carrying it.
   */
  prefilledFrom?: number
}

/** Item key to how a new version changed it. */
export type Marks = Record<string, 'new' | 'changed'>

/** The data of a page you answer, as `pages/defaults.ts` reads it. */
export type PageData = OptionsData | DecisionsData | PlanData | DraftData
