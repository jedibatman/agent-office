// Turns what is staged into M1's answer payload for the page type, after the
// checks M1 makes (required questions answered, Other text present, block
// values in bounds; `blocks/validate.ts`) and the
// it-pages kit's own (a verdict, a note on Request Changes and on a draft's
// Change, no Approve over a draft's limit).

import { blockAnswerMaps, firstProblem } from '../blocks/validate'
import { draftLength } from '../pages/defaults'
import type { BlocksData, DecisionsData, DraftData, OptionsData, PlanData, Question } from '../pages/shapes'
import { PAGE, askKey, draftKey, questionKey } from '../pages/stage'
import type { PageType } from '../types'
import type { PageData, Staged } from './types'

export type Built = { ok: true; payload: unknown } | { ok: false; problem: string }

/** M1's limit on answer data, in bytes of JSON. */
export const MAX_ANSWER_BYTES = 32 * 1024

class Problem extends Error {}

const blank = (text: string | undefined) => (text ?? '').trim() === ''
/** A note as sent: trimmed, or left out when blank. */
const noteOf = (text: string | undefined) => (blank(text) ? undefined : (text ?? '').trim())

/**
 * The picks for `questions`: listed option ids under `answers`, Other text
 * (trimmed) under `other`. Throws a `Problem` naming the first question that
 * needs an answer or Other text.
 */
function picks(questions: Question[], s: Staged): { answers: Record<string, string>; other: Record<string, string> } {
  const answers: Record<string, string> = {}
  const other: Record<string, string> = {}
  for (const q of questions) {
    const key = questionKey(q.id)
    if (q.other && Object.hasOwn(s.other, key)) {
      if (blank(s.other[key])) throw new Problem(`Say what you want for “${q.title}”.`)
      other[q.id] = (s.other[key] ?? '').trim()
      continue
    }
    const value = s.values[key]
    if (value !== undefined && q.options.some((o) => o.id === value)) answers[q.id] = value
    else if (!q.optional) throw new Problem(`Answer “${q.title}” first.`)
  }
  return { answers, other }
}

/** `other` only when something is in it, as M1's payloads leave it out. */
const withOther = (other: Record<string, string>) => (Object.keys(other).length > 0 ? { other } : {})
const withNote = (note: string | undefined) => (note === undefined ? {} : { note })

function options(data: OptionsData, s: Staged): unknown {
  const { answers, other } = picks(data.questions, s)
  return { answers, ...withOther(other), ...withNote(data.allowNote ? noteOf(s.notes[PAGE]) : undefined) }
}

function decisions(data: DecisionsData, s: Staged): unknown {
  const out: Record<string, { choice: string; note?: string }> = {}
  for (const a of data.asks) {
    const choice = s.values[askKey(a.id)]
    if (choice === undefined || !a.choices.includes(choice)) {
      if (!data.allowPartial) throw new Problem(`Decide “${a.name}” first.`)
      continue
    }
    out[a.id] = { choice, ...withNote(noteOf(s.notes[askKey(a.id)])) }
  }
  if (data.allowPartial && data.asks.length > 0 && Object.keys(out).length === 0) {
    throw new Problem('Decide at least one first.')
  }
  return { decisions: out }
}

function plan(data: PlanData, s: Staged): unknown {
  const { answers, other } = picks(data.questions, s)
  const verdict = s.verdicts[PAGE]
  if (verdict !== 'approve' && verdict !== 'changes') throw new Problem('Choose Approve Plan or Request Changes.')
  const note = noteOf(s.notes[PAGE])
  if (verdict === 'changes' && note === undefined) throw new Problem('Say what should change.')
  return { answers, ...withOther(other), verdict, ...withNote(note) }
}

function draft(data: DraftData, s: Staged): unknown {
  const { answers, other } = picks(data.questions, s)
  const verdictOf = (id: string) => s.verdicts[draftKey(id)]
  const noteOn = (id: string) => noteOf(s.notes[draftKey(id)])
  // As the kit checks: every verdict first, then the notes, then the limits.
  const undecided = data.drafts.find((d) => !['approve', 'change', 'skip'].includes(verdictOf(d.id) ?? ''))
  if (undecided) throw new Problem(`Approve, change or skip “${undecided.name}” first.`)
  const noNote = data.drafts.find((d) => verdictOf(d.id) === 'change' && noteOn(d.id) === undefined)
  if (noNote) throw new Problem(`Say what should change in “${noNote.name}”.`)

  const reviews: Record<string, { verdict: string; edited: boolean; text?: string; note?: string }> = {}
  for (const d of data.drafts) {
    const verdict = verdictOf(d.id) ?? ''
    // A draft the agent has made fixed is reviewed as the agent wrote it, whatever was staged before.
    const text = d.editable ? (s.drafts[draftKey(d.id)]?.text ?? d.text) : d.text
    if (verdict === 'approve' && d.limit !== undefined && draftLength(text) > d.limit) {
      throw new Problem(`“${d.name}” is over its ${d.limit.toLocaleString()}-character limit.`)
    }
    // Edited means different from the agent's text, however it got there.
    const edited = text !== d.text
    reviews[d.id] = {
      verdict,
      edited,
      ...(edited ? { text } : {}),
      ...withNote(verdict === 'change' ? noteOn(d.id) : undefined),
    }
  }
  return {
    ...(Object.keys(answers).length > 0 ? { answers } : {}),
    ...withOther(other),
    drafts: reviews,
  }
}

/**
 * A blocks page's `{values, other?, note?}`: visible inputs with a value
 * only (defaults applied, hidden ones and blanks left out), after the first
 * problem in reading order, named by its input's label.
 */
function blocks(data: BlocksData, s: Staged): unknown {
  const problem = firstProblem(data.blocks, s)
  if (problem) throw new Problem(`“${problem.input.label}”: ${problem.message}`)
  const { values, other } = blockAnswerMaps(data.blocks, s)
  return { values, ...withOther(other), ...withNote(data.allowNote ? noteOf(s.notes[PAGE]) : undefined) }
}

/** The answer payload for a page of `type` with `data`, or the first thing missing. */
export function buildAnswer(type: PageType, data: PageData, s: Staged): Built {
  let payload: unknown
  try {
    switch (type) {
      case 'options':
        payload = options(data as OptionsData, s)
        break
      case 'decisions':
        payload = decisions(data as DecisionsData, s)
        break
      case 'plan':
        payload = plan(data as PlanData, s)
        break
      case 'draft':
        payload = draft(data as DraftData, s)
        break
      case 'blocks':
        payload = blocks(data as BlocksData, s)
        break
      default:
        return { ok: false, problem: 'This page takes no answer.' }
    }
  } catch (e) {
    if (e instanceof Problem) return { ok: false, problem: e.message }
    throw e
  }
  if (new TextEncoder().encode(JSON.stringify(payload)).length > MAX_ANSWER_BYTES) {
    return { ok: false, problem: 'Your answer is over the 32 KiB limit.' }
  }
  return { ok: true, payload }
}
