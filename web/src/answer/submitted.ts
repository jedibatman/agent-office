// Your submitted answer, read back: which answer is yours, whether it locks
// the form, the form state it stands for, how it starts a new version, and
// the lines that say what it sent.

import type { QuestionState } from '../pages/shapes'
import type { AnswerView } from '../types'

/** What picking your answer out of a page's answers needs to know of each. */
type Mine = Pick<AnswerView, 'kind' | 'version' | 'made_by_person' | 'made_ms'>

/** The latest of `answers` by time made that is a person-made answer and passes `on`. */
function latestMine<A extends Mine>(answers: readonly A[], on: (version: number) => boolean): A | undefined {
  let latest: A | undefined
  for (const a of answers) {
    if (a.kind !== 'answer' || !a.made_by_person || !on(a.version)) continue
    if (latest === undefined || a.made_ms >= latest.made_ms) latest = a
  }
  return latest
}

/** Your answer to `version`: the latest person-made answer to it, whatever its status. */
export function yourAnswer<A extends Mine>(answers: readonly A[], version: number): A | undefined {
  return latestMine(answers, (v) => v === version)
}

/** Your latest person-made answer to any version before `version`, whatever its status. */
export function earlierAnswer<A extends Mine>(answers: readonly A[], version: number): A | undefined {
  return latestMine(answers, (v) => v < version)
}

/**
 * Whether the form is read-only while the agent works on your answer: it is
 * standing (not set aside), you aren't changing it, the page is open, and
 * the agent hasn't replied with a `result`.
 */
export function isLocked(on: {
  answer: Pick<AnswerView, 'status'> | undefined
  changing: boolean
  closed: boolean
  state: Pick<QuestionState, 'result'>
}): boolean {
  const { answer, changing, closed, state } = on
  return answer !== undefined && answer.status !== 'set_aside' && !changing && !closed && state.result === undefined
}
