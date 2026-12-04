// The service's wire shapes (M1 and the browser API), snake_case as sent.

export type PageType = 'options' | 'decisions' | 'plan' | 'draft' | 'checks' | 'work' | 'report'
export type AnswerKind = 'answer' | 'message' | 'comment'
export type AnswerStatus = 'held' | 'claimed' | 'taken' | 'set_aside'

/** One page in `GET /api/pages`. */
export interface PageSummary {
  id: string
  page_type: PageType
  title: string
  session: string
  version: number
  revision: number
  closed: boolean
  created_ms: number
}

/** A page's current version and live state, and the position it was read at. */
export interface PageView {
  id: string
  page_type: PageType
  title: string
  session: string
  version: number
  data: Record<string, unknown>
  state: Record<string, unknown>
  revision: number
  created_ms: number
  unattended_requested_version: number | null
  /** The current version carries the unattended request. */
  unattended_requested: boolean
  boot: string
  seq: number
}

/** One answer, message or comment, without its claim token or client id. */
export interface AnswerView {
  id: string
  page: string
  version: number
  kind: AnswerKind
  data: unknown
  anchor: unknown
  made_ms: number
  made_by_person: boolean
  status: AnswerStatus
  taken_ms: number | null
  set_aside_ms: number | null
  set_aside_reason: string | null
}

/** `GET /api/pages/{id}`. `report_html` is present on report pages only. */
export interface PageWithAnswers extends PageView {
  answers: AnswerView[]
  report_html?: string
}

/** What changed, as the event stream reports it. */
export type Event =
  | { type: 'page_changed'; page: string; version: number; revision: number; session: string }
  | { type: 'answer_changed'; answer: string; page: string; session: string; status: AnswerStatus }
  | { type: 'page_deleted'; page: string; version: number; session: string }
  | { type: 'resync' }

/** An event and its position: the service's `boot` and a `seq` counting up from 1. */
export interface Envelope {
  boot: string
  seq: number
  event: Event
}

/** `DELETE /api/pages/{id}`: the page is gone, with the Held answers it discarded. */
export interface DeletedPage {
  id: string
  last_version: number
  discarded: number
}

/** Every refusal's body. */
export interface ErrorBody {
  code: string
  detail: string
}
