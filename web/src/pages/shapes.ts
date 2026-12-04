// Page data and live state as the UI draws them: M1's shapes (it-pages
// field names, camelCase) with the defaults applied. `defaults.ts` builds
// these from what the service sends.

export interface Link {
  name: string
  url: string
}

/** Fields every type accepts. */
export interface Common {
  /** Markdown. */
  summary?: string
  item?: Link
  /** `YYYY-MM-DD`. */
  expires?: string
  submitLabel?: string
}

export interface QuestionOption {
  id: string
  name: string
  /** Markdown. */
  summary?: string
  pros: string[]
  cons: string[]
  cost?: string
  recommended: boolean
}

export interface Question {
  id: string
  title: string
  /** Markdown. */
  why?: string
  optional: boolean
  /** Whether Other (free text) is offered. */
  other: boolean
  options: QuestionOption[]
}

export interface Ask {
  id: string
  name: string
  url?: string
  kind?: string
  /** Markdown, as are `reason` and `risk`. */
  change: string
  reason?: string
  risk?: string
  choices: string[]
}

export interface Section {
  heading: string
  /** Markdown. */
  body: string
  /** Ids of questions on the same page, drawn inside the section. */
  questions: string[]
}

export interface Draft {
  id: string
  target: string
  name: string
  url?: string
  text: string
  limit?: number
  editable: boolean
  markdown?: boolean
  /** Markdown. */
  why?: string
}

export interface OptionsData extends Common {
  questions: Question[]
  allowNote: boolean
}

export interface DecisionsData extends Common {
  asks: Ask[]
  allowPartial: boolean
  notePlaceholder?: string
  emptyText?: string
}

export interface PlanData extends Common {
  sections: Section[]
  questions: Question[]
}

export interface DraftData extends Common {
  drafts: Draft[]
  questions: Question[]
}

export interface WorkData extends Common {
  doneDays: number
  staleHours: number
}

export interface ResultRow {
  name: string
  url?: string
  outcome: string
  note?: string
}

export interface ResultBlock {
  heading: string
  /** Markdown. */
  text: string
  rows: ResultRow[]
}

/** State of options, decisions, plan and draft pages. */
export interface QuestionState {
  status?: string
  result?: ResultBlock
  closed: boolean
  updated?: string
}

export type StepState = 'pending' | 'running' | 'pass' | 'fail' | 'skipped'

export interface Step {
  name: string
  state: StepState
  /** Markdown. */
  detail?: string
  url?: string
}

export interface ChecksState {
  status?: string
  updated?: string
  order: string[]
  steps: Record<string, Step>
}

export interface WorkItem {
  name: string
  url?: string
  repo?: string
  stage: string
  pr?: Link
  waitingOn?: string
  /** Markdown. */
  next?: string
  pageUrl?: string
  updated: string
}

export interface WorkState {
  items: Record<string, WorkItem>
}
