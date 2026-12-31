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

/** One frame of a mock-up: an uploaded image by its id. */
export interface ImageRef {
  /** The SHA-256 of its bytes, in lowercase hex. */
  asset: string
  alt: string
  label?: string
  /** The frame a card shows, in place of the first. */
  cover?: true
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
  /** Markdown: why it is recommended; a page from before publishing required one has none. */
  why?: string
  /** The mock-up's frames, at least one. */
  images?: ImageRef[]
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

/** One button of an ask, with what happens when you pick it. */
export interface NamedChoice {
  name: string
  /** Markdown. */
  effect: string
  recommended: boolean
  /** Markdown: why it is recommended. */
  why?: string
}

/**
 * One decision. With `ifRejected` it is a yes or no whose Approve the agent
 * recommends; with `named` each choice says what it does; with neither
 * nothing is recommended.
 */
export interface Ask {
  id: string
  name: string
  url?: string
  kind?: string
  /** Markdown, as are `reason`, `ifRejected` and `risk`. */
  change: string
  reason?: string
  ifRejected?: string
  risk?: string
  /** The text of each button, which is what an answer holds. */
  choices: string[]
  /** The same choices as the agent wrote them, when it said what each does. */
  named?: NamedChoice[]
  /** As an option's. */
  images?: ImageRef[]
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
  /** The verdict the agent recommends. */
  recommend?: 'approve' | 'skip'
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

/** A table cell: plain text, a number, or empty. */
export type Cell = string | number | null

/** A show-if literal: compared by JSON type, numbers by value. */
export type Literal = string | number | boolean

/** When a block is shown: one test on one earlier input (add-block-pages D4). */
export type ShowIf = { input: string } & (
  | { equals: Literal }
  | { in: Literal[] }
  | { includes: string }
  | { answered: boolean }
)

interface ContentBase {
  id?: string
  showIf?: ShowIf
}

export interface TextBlock extends ContentBase {
  type: 'text'
  /** Markdown. */
  body: string
}

export interface CalloutBlock extends ContentBase {
  type: 'callout'
  tone: 'info' | 'warning' | 'risk'
  /** Markdown. */
  body: string
}

export interface TableBlock extends ContentBase {
  type: 'table'
  columns: string[]
  rows: Cell[][]
  caption?: string
}

/** Source in a language the UI may colour (add-code-blocks D9). */
export interface CodeBlock extends ContentBase {
  type: 'code'
  language: string
  source: string
  title?: string
}

/** Patch text, as `git diff` prints it. */
export interface DiffBlock extends ContentBase {
  type: 'diff'
  patch: string
  title?: string
}

/** A mock-up on its own (add-option-mockups D2). */
export interface ImageBlock extends ContentBase {
  type: 'image'
  /** Its frames, at least one. */
  images: ImageRef[]
  caption?: string
}

export interface GroupBlock extends ContentBase {
  type: 'group'
  title: string
  /** Starts closed. */
  folded: boolean
  blocks: Block[]
}

interface InputBase {
  id: string
  label: string
  /** Markdown. */
  help?: string
  optional: boolean
  showIf?: ShowIf
}

export interface ChoiceInput extends InputBase {
  type: 'choice'
  options: QuestionOption[]
  /** Whether Other (free text) is offered. */
  other: boolean
}

export interface MultiInput extends InputBase {
  type: 'multi'
  options: QuestionOption[]
  min: number
  /** The option count unless given. */
  max: number
}

export interface FieldInput extends InputBase {
  type: 'field'
  multiline: boolean
  /** In code points. */
  maxLength: number
  placeholder?: string
}

export interface NumberInput extends InputBase {
  type: 'number'
  min?: number
  max?: number
  step?: number
  unit?: string
  control: 'box' | 'slider'
  default?: number
}

export interface DateInput extends InputBase {
  type: 'date'
  /** `YYYY-MM-DD`, as are `max` and `default`. */
  min?: string
  max?: string
  default?: string
}

export interface ToggleInput extends InputBase {
  type: 'toggle'
  default?: boolean
}

export interface InputRow {
  id: string
  cells: Cell[]
}

export interface RowsInput extends InputBase {
  type: 'rows'
  columns: string[]
  rows: InputRow[]
  choices: string[]
  /** A note box per row. */
  note: boolean
}

export type ContentBlock = TextBlock | CalloutBlock | TableBlock | CodeBlock | DiffBlock | ImageBlock | GroupBlock
/** A block whose value goes into the answer. */
export type BlockInput = ChoiceInput | MultiInput | FieldInput | NumberInput | DateInput | ToggleInput | RowsInput
export type Block = ContentBlock | BlockInput

/** One row's pick in a `rows` value. */
export interface RowPick {
  choice: string
  note?: string
}

/**
 * An input's value as staged and sent: an option id or text, a number, a
 * boolean, option ids, or row picks by row id. `null` is a value you
 * cleared: blank, and its default does not come back.
 */
export type BlockValue = string | number | boolean | string[] | Record<string, RowPick> | null

export interface BlocksData extends Common {
  blocks: Block[]
  allowNote: boolean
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
  /** The agent is making the next version, and the page isn't closed (rewriting-state-and-sent-threads D9). */
  rewriting: boolean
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
