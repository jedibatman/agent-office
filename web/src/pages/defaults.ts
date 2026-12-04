// Reads page data and state from the service into the shapes in
// `shapes.ts`, applying the it-pages defaults M1 stores unapplied: `other`
// and `allowNote` true, choices Approve, Reject and Defer, `doneDays` 14,
// `staleHours` 48. The service has already checked the shapes; these
// readers still treat a missing or null field as absent.

import type { PageData } from '../answer/types'
import type { PageType } from '../types'
import type {
  Ask,
  ChecksState,
  Common,
  DecisionsData,
  Draft,
  DraftData,
  Link,
  OptionsData,
  PlanData,
  Question,
  QuestionOption,
  QuestionState,
  ResultBlock,
  Section,
  Step,
  StepState,
  WorkData,
  WorkItem,
  WorkState,
} from './shapes'

export const DEFAULT_CHOICES = ['Approve', 'Reject', 'Defer']
export const DEFAULT_DONE_DAYS = 14
export const DEFAULT_STALE_HOURS = 48

type Raw = Record<string, unknown>

const obj = (v: unknown): Raw => (v !== null && typeof v === 'object' && !Array.isArray(v) ? (v as Raw) : {})
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : [])
const str = (v: unknown): string | undefined => (typeof v === 'string' ? v : undefined)
const text = (v: unknown): string => str(v) ?? ''
const num = (v: unknown): number | undefined => (typeof v === 'number' ? v : undefined)
const flag = (v: unknown, otherwise: boolean): boolean => (typeof v === 'boolean' ? v : otherwise)
const strings = (v: unknown): string[] => list(v).filter((x): x is string => typeof x === 'string')

function link(v: unknown): Link | undefined {
  if (v === null || v === undefined) return undefined
  const o = obj(v)
  return { name: text(o.name), url: text(o.url) }
}

function common(o: Raw): Common {
  return { summary: str(o.summary), item: link(o.item), expires: str(o.expires), submitLabel: str(o.submitLabel) }
}

function option(v: unknown): QuestionOption {
  const o = obj(v)
  return {
    id: text(o.id),
    name: text(o.name),
    summary: str(o.summary),
    pros: strings(o.pros),
    cons: strings(o.cons),
    cost: str(o.cost),
    recommended: flag(o.recommended, false),
  }
}

function question(v: unknown): Question {
  const o = obj(v)
  return {
    id: text(o.id),
    title: text(o.title),
    why: str(o.why),
    optional: flag(o.optional, false),
    other: flag(o.other, true),
    options: list(o.options).map(option),
  }
}

function ask(v: unknown): Ask {
  const o = obj(v)
  return {
    id: text(o.id),
    name: text(o.name),
    url: str(o.url),
    kind: str(o.kind),
    change: text(o.change),
    reason: str(o.reason),
    risk: str(o.risk),
    choices: Array.isArray(o.choices) ? strings(o.choices) : [...DEFAULT_CHOICES],
  }
}

function section(v: unknown): Section {
  const o = obj(v)
  return { heading: text(o.heading), body: text(o.body), questions: strings(o.questions) }
}

function draft(v: unknown): Draft {
  const o = obj(v)
  return {
    id: text(o.id),
    target: text(o.target),
    name: text(o.name),
    url: str(o.url),
    text: text(o.text),
    limit: num(o.limit),
    editable: flag(o.editable, true),
    markdown: typeof o.markdown === 'boolean' ? o.markdown : undefined,
    why: str(o.why),
  }
}

export function optionsData(raw: unknown): OptionsData {
  const o = obj(raw)
  return { ...common(o), questions: list(o.questions).map(question), allowNote: flag(o.allowNote, true) }
}

export function decisionsData(raw: unknown): DecisionsData {
  const o = obj(raw)
  return {
    ...common(o),
    asks: list(o.asks).map(ask),
    allowPartial: flag(o.allowPartial, false),
    notePlaceholder: str(o.notePlaceholder),
    emptyText: str(o.emptyText),
  }
}

export function planData(raw: unknown): PlanData {
  const o = obj(raw)
  return { ...common(o), sections: list(o.sections).map(section), questions: list(o.questions).map(question) }
}

export function draftData(raw: unknown): DraftData {
  const o = obj(raw)
  return { ...common(o), drafts: list(o.drafts).map(draft), questions: list(o.questions).map(question) }
}

export function workData(raw: unknown): WorkData {
  const o = obj(raw)
  return {
    ...common(o),
    doneDays: num(o.doneDays) ?? DEFAULT_DONE_DAYS,
    staleHours: num(o.staleHours) ?? DEFAULT_STALE_HOURS,
  }
}

/** The data of a page you answer (options, decisions, plan, draft); undefined for any other type. */
export function answerData(type: PageType, raw: unknown): PageData | undefined {
  switch (type) {
    case 'options':
      return optionsData(raw)
    case 'decisions':
      return decisionsData(raw)
    case 'plan':
      return planData(raw)
    case 'draft':
      return draftData(raw)
    default:
      return undefined
  }
}

/** The fields every type shares, read from any page's data. */
export function commonData(raw: unknown): Common {
  return common(obj(raw))
}

/** Kit rule: a draft's text is Markdown when it says so, or when it isn't editable and doesn't say otherwise. */
export function draftIsMarkdown(d: Pick<Draft, 'editable' | 'markdown'>): boolean {
  return d.markdown === true || (!d.editable && d.markdown !== false)
}

/** A draft's length against its `limit`, counted as the kit counts it: UTF-16 code units. */
export function draftLength(text: string): number {
  return text.length
}

/** The Submit button's words: the page's own, or the kit's for its type. */
export function submitLabel(type: PageType, data: Common): string {
  if (data.submitLabel) return data.submitLabel
  return type === 'plan' || type === 'draft' ? 'Submit Review' : 'Submit Decisions'
}

function result(v: unknown): ResultBlock | undefined {
  if (v === null || v === undefined) return undefined
  const o = obj(v)
  return {
    heading: text(o.heading),
    text: text(o.text),
    rows: list(o.rows).map((r) => {
      const row = obj(r)
      return { name: text(row.name), url: str(row.url), outcome: text(row.outcome), note: str(row.note) }
    }),
  }
}

export function questionState(raw: unknown): QuestionState {
  const o = obj(raw)
  return { status: str(o.status), result: result(o.result), closed: flag(o.closed, false), updated: str(o.updated) }
}

const STEP_STATES: StepState[] = ['pending', 'running', 'pass', 'fail', 'skipped']

function step(v: unknown): Step {
  const o = obj(v)
  const state = STEP_STATES.find((s) => s === o.state) ?? 'pending'
  return { name: text(o.name), state, detail: str(o.detail), url: str(o.url) }
}

export function checksState(raw: unknown): ChecksState {
  const o = obj(raw)
  // fromEntries defines own keys, so an agent's `__proto__` key is just a key.
  const steps = Object.fromEntries(Object.entries(obj(o.steps)).map(([key, value]) => [key, step(value)]))
  return { status: str(o.status), updated: str(o.updated), order: strings(o.order), steps }
}

function workItem(v: unknown): WorkItem {
  const o = obj(v)
  return {
    name: text(o.name),
    url: str(o.url),
    repo: str(o.repo),
    stage: text(o.stage),
    pr: link(o.pr),
    waitingOn: str(o.waitingOn),
    next: str(o.next),
    pageUrl: str(o.pageUrl),
    updated: text(o.updated),
  }
}

export function workState(raw: unknown): WorkState {
  return { items: Object.fromEntries(Object.entries(obj(obj(raw).items)).map(([key, value]) => [key, workItem(value)])) }
}
