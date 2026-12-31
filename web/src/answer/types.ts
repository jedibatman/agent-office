// What you have staged on a page before Submit, and which items a new
// version marked. Item keys: `q:<question id>`, `a:<ask id>`, `d:<draft id>`,
// `s:<section index>`, `p:summary` (a plan's header), and on a blocks page
// `i:<input id>` for an input and `c:<id>` or `c:<parent key>/<index>` for
// content; `page` is the page as a whole (its note, a plan's verdict).

import type { BlockValue, BlocksData, DecisionsData, DraftData, OptionsData, PlanData } from '../pages/shapes'
import type { PageType } from '../types'

export interface Staged {
  /** The page's type then: work is never read as another type's (change-page-type D7). */
  type: PageType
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
  /**
   * A blocks page's input values, keyed `i:<input id>`; `null` is an input
   * you cleared. Defaults are never stored here (`blocks/values.ts`).
   */
  inputs?: Record<string, BlockValue>
  /**
   * A blocks page's structure as shown: every block's item key and its
   * parent group's key (`root` at the top), in reading order. Carry-over
   * reads it to clear what followed changed or removed content.
   */
  outline?: OutlineEntry[]
  /** `q:` (or a block choice's `i:`) key to Other text. A key here means Other is picked, even with empty text. */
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

/** `Staged` as stored: work saved before it had a type has none. Only `staged.ts` sees this. */
export type StoredStaged = Omit<Staged, 'type'> & { type?: PageType }

/** One block of a blocks page's outline: its item key and its parent group's key. */
export interface OutlineEntry {
  key: string
  parent: string
}

/** Item key to how a new version changed it. */
export type Marks = Record<string, 'new' | 'changed'>

/** The data of a page you answer, as `pages/defaults.ts` reads it. */
export type PageData = OptionsData | DecisionsData | PlanData | DraftData | BlocksData
