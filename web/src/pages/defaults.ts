// Reads page data and state from the service into the shapes in
// `shapes.ts`, applying the it-pages defaults M1 stores unapplied: `other`
// and `allowNote` true, an ask's buttons (`buttons`), `doneDays` 14,
// `staleHours` 48, and the block defaults (`blocksData`). The service has
// already checked the shapes; these readers still treat a missing or null
// field as absent. A field added to a shape is undefined where the data has
// none: unsent work is kept with a hash of each item as read here, and any
// other value would mark an older page's items Changed and drop their picks.

import type { PageData } from '../answer/types'
import { MAX_FIELD_CHARS } from '../blocks/constants'
import type { PageType } from '../types'
import type {
  Ask,
  Block,
  BlocksData,
  Cell,
  ChecksState,
  Common,
  DecisionsData,
  Draft,
  DraftData,
  ImageRef,
  Link,
  NamedChoice,
  OptionsData,
  PlanData,
  Question,
  QuestionOption,
  QuestionState,
  ResultBlock,
  Section,
  ShowIf,
  Step,
  StepState,
  WorkData,
  WorkItem,
  WorkState,
} from './shapes'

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

/** A mock-up's frames; none, `null` included, is absent, so it draws nothing and marks no change. */
function images(v: unknown): ImageRef[] | undefined {
  const frames = list(v).map((frame) => {
    const o = obj(frame)
    return { asset: text(o.asset), alt: text(o.alt), label: str(o.label), cover: o.cover === true ? (true as const) : undefined }
  })
  return frames.length > 0 ? frames : undefined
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
    why: str(o.why),
    images: images(o.images),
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

/** An ask's choices that say what they do; none when they are plain text or left out. */
function namedChoices(v: unknown): NamedChoice[] | undefined {
  const named = list(v)
    .filter((c) => typeof c !== 'string')
    .map((c) => {
      const o = obj(c)
      return { name: text(o.name), effect: text(o.effect), recommended: flag(o.recommended, false), why: str(o.why) }
    })
  return named.length > 0 ? named : undefined
}

/**
 * The text of each button of an ask, as the store has them
 * (separate-yes-no-from-choices D9). One with neither `choices` nor
 * `ifRejected` was published before the latter, and can still be deferred.
 */
function buttons(choices: unknown, named: NamedChoice[] | undefined, ifRejected: string | undefined): string[] {
  if (named) return named.map((c) => c.name)
  if (Array.isArray(choices)) return strings(choices)
  return ifRejected === undefined ? ['Approve', 'Reject', 'Defer'] : ['Approve', 'Reject']
}

function ask(v: unknown): Ask {
  const o = obj(v)
  const ifRejected = str(o.ifRejected)
  const named = namedChoices(o.choices)
  return {
    id: text(o.id),
    name: text(o.name),
    url: str(o.url),
    kind: str(o.kind),
    change: text(o.change),
    reason: str(o.reason),
    ifRejected,
    risk: str(o.risk),
    choices: buttons(o.choices, named, ifRejected),
    named,
    images: images(o.images),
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
    recommend: o.recommend === 'approve' || o.recommend === 'skip' ? o.recommend : undefined,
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

const cell = (v: unknown): Cell => (typeof v === 'string' || typeof v === 'number' ? v : null)
const isLiteral = (v: unknown): v is string | number | boolean =>
  typeof v === 'string' || typeof v === 'number' || typeof v === 'boolean'

function showIf(v: unknown): ShowIf | undefined {
  if (v === null || v === undefined) return undefined
  const o = obj(v)
  const input = text(o.input)
  if (isLiteral(o.equals)) return { input, equals: o.equals }
  if (Array.isArray(o.in)) return { input, in: o.in.filter(isLiteral) }
  if (typeof o.includes === 'string') return { input, includes: o.includes }
  if (typeof o.answered === 'boolean') return { input, answered: o.answered }
  return undefined
}

/** One block with its type's defaults; undefined for a type this UI doesn't know. */
function block(v: unknown): Block | undefined {
  const o = obj(v)
  const content = { id: str(o.id), showIf: showIf(o.showIf) }
  const input = { id: text(o.id), label: text(o.label), help: str(o.help), optional: flag(o.optional, false), showIf: showIf(o.showIf) }
  switch (o.type) {
    case 'text':
      return { type: 'text', ...content, body: text(o.body) }
    case 'callout': {
      const tone = o.tone === 'warning' || o.tone === 'risk' ? o.tone : 'info'
      return { type: 'callout', ...content, tone, body: text(o.body) }
    }
    case 'table':
      return {
        type: 'table',
        ...content,
        columns: strings(o.columns),
        rows: list(o.rows).map((r) => list(r).map(cell)),
        caption: str(o.caption),
      }
    case 'code':
      return { type: 'code', ...content, language: text(o.language), source: text(o.source), title: str(o.title) }
    case 'diff':
      return { type: 'diff', ...content, patch: text(o.patch), title: str(o.title) }
    case 'image':
      return { type: 'image', ...content, images: images(o.images) ?? [], caption: str(o.caption) }
    case 'group':
      return { type: 'group', ...content, title: text(o.title), folded: flag(o.folded, false), blocks: blockList(o.blocks) }
    case 'choice':
      return { type: 'choice', ...input, options: list(o.options).map(option), other: flag(o.other, false) }
    case 'multi': {
      const options = list(o.options).map(option)
      return { type: 'multi', ...input, options, min: num(o.min) ?? 1, max: num(o.max) ?? options.length }
    }
    case 'field':
      return {
        type: 'field',
        ...input,
        multiline: flag(o.multiline, false),
        maxLength: num(o.maxLength) ?? MAX_FIELD_CHARS,
        placeholder: str(o.placeholder),
      }
    case 'number':
      return {
        type: 'number',
        ...input,
        min: num(o.min),
        max: num(o.max),
        step: num(o.step),
        unit: str(o.unit),
        control: o.control === 'slider' ? 'slider' : 'box',
        default: num(o.default),
      }
    case 'date':
      return { type: 'date', ...input, min: str(o.min), max: str(o.max), default: str(o.default) }
    case 'toggle':
      return { type: 'toggle', ...input, default: typeof o.default === 'boolean' ? o.default : undefined }
    case 'rows':
      return {
        type: 'rows',
        ...input,
        columns: strings(o.columns),
        rows: list(o.rows).map((r) => {
          const row = obj(r)
          return { id: text(row.id), cells: list(row.cells).map(cell) }
        }),
        choices: strings(o.choices),
        note: flag(o.note, false),
      }
    default:
      return undefined
  }
}

const blockList = (v: unknown): Block[] => list(v).flatMap((b) => block(b) ?? [])

/** A blocks page's data: `allowNote` true, and each block's defaults (`blocks/` reads them). */
export function blocksData(raw: unknown): BlocksData {
  const o = obj(raw)
  return { ...common(o), blocks: blockList(o.blocks), allowNote: flag(o.allowNote, true) }
}

/** The data of a page you answer (options, decisions, plan, draft, blocks); undefined for any other type. */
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
    case 'blocks':
      return blocksData(raw)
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
  const closed = flag(o.closed, false)
  // Closed is what shows where both are set; an older service sends no `rewriting`.
  const rewriting = !closed && flag(o.rewriting, false)
  return { status: str(o.status), result: result(o.result), closed, rewriting, updated: str(o.updated) }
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
