// The service's wire shapes (M1 and the browser API), snake_case as sent.

export type PageType = 'options' | 'decisions' | 'plan' | 'draft' | 'checks' | 'work' | 'report' | 'blocks'
export type AnswerKind = 'answer' | 'message' | 'comment'
export type AnswerStatus = 'held' | 'claimed' | 'taken' | 'set_aside'
export type Turn = 'busy' | 'idle'

/**
 * A page owner's session as the browser sees it: a label made from its
 * folder (never the folder itself), its turn with the service's stale-turn
 * rule applied when read, its last hook, whether it has an open unattended
 * run, the words for the control that opens it (null when it can't be
 * opened), and since when nothing can bring it an answer while it is idle
 * (null while something can).
 */
export interface OwnerStatus {
  label: string
  turn: Turn
  last_hook_ms: number | null
  run_open: boolean
  open_label: string | null
  not_listening_since_ms: number | null
}

/** One page in `GET /api/pages`. */
export interface PageSummary {
  id: string
  page_type: PageType
  title: string
  session: string
  version: number
  revision: number
  closed: boolean
  /** Its agent is making its next version; absent from an older service. */
  rewriting?: boolean
  created_ms: number
  /** The last publish or state change. */
  updated_ms: number
  /** When it was pinned; null when it isn't. */
  pinned_ms: number | null
  /** Answers the session hasn't received yet: Held, and Claimed. */
  held: number
  claimed: number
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
  /** The last publish or state change. */
  updated_ms: number
  unattended_requested_version: number | null
  /** The current version carries the unattended request. */
  unattended_requested: boolean
  boot: string
  seq: number
}

/** One answer, message or comment, without its claim token. */
export interface AnswerView {
  id: string
  /** The id its submitter made to dedupe resends; the browser matches its own sends against it. */
  client_id: string
  page: string
  version: number
  /** The page's type at that version: the answer is always read as this type's. */
  page_type: PageType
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

/**
 * An open unattended run: its id, when it started, and whether a Stop has
 * landed on it (it is then waiting out the kill grace).
 */
export interface RunBrief {
  id: string
  started_ms: number
  stopped: boolean
}

/**
 * A page's unattended status: whether its current version asked for
 * unattended reopen, whether the setting is on, and the open run of the
 * page's owner session, if any.
 */
export interface PageUnattended {
  requested: boolean
  setting_on: boolean
  run: RunBrief | null
}

/**
 * One agent reply: the answer it replies to (`to`) and its thread's first
 * entry (`thread`), which differ only when it answers a reply-back. No
 * status: a reply is never held or delivered.
 */
export interface ReplyView {
  id: string
  to: string
  thread: string
  text: string
  made_ms: number
}

/**
 * `GET /api/pages/{id}`. `replies` lists the agent's replies in stored
 * order. `report_html` is present on report pages only.
 */
export interface PageWithAnswers extends PageView {
  answers: AnswerView[]
  replies: ReplyView[]
  unattended: PageUnattended
  owner: OwnerStatus
  report_html?: string
}

/**
 * One page as `POST /api/page-previews` gives it: the page view's fields,
 * its owner and `closed` as `GET /api/pages/{id}` gives them, and its
 * `rewriting`, pin and undelivered counts as the listing gives them. `report_html` is
 * present on report pages only. No answers.
 */
export interface PagePreview {
  id: string
  page_type: PageType
  title: string
  session: string
  version: number
  data: Record<string, unknown>
  state: Record<string, unknown>
  revision: number
  created_ms: number
  /** The last publish or state change. */
  updated_ms: number
  closed: boolean
  /** As in `PageSummary`. */
  rewriting?: boolean
  owner: OwnerStatus
  /** When it was pinned; null when it isn't. */
  pinned_ms: number | null
  /** Answers the session hasn't received yet: Held, and Claimed. */
  held: number
  claimed: number
  report_html?: string
}

/** `POST /api/page-previews`: the pages found, in the order asked, the ids not found, and the position read at. */
export interface PreviewsReply {
  boot: string
  seq: number
  pages: PagePreview[]
  missing: string[]
}

/**
 * `GET /api/settings`. `on_ms` is when the setting was last turned on. An older service doesn't send
 * `ask_on_pages` (Keep Questions on Pages).
 */
export interface Settings {
  unattended: { on: boolean; on_ms: number | null }
  ask_on_pages?: { on: boolean }
}

/** `POST /api/pages/{id}/stop`: whether a run was open, how many answers were set aside, and the stopped run. */
export interface StopReply {
  stopped: boolean
  set_aside: number
  run: string | null
}

/** What changed, as the event stream reports it. */
export type Event =
  | { type: 'page_changed'; page: string; version: number; revision: number; session: string }
  | { type: 'answer_changed'; answer: string; page: string; session: string; status: AnswerStatus }
  | { type: 'page_deleted'; page: string; version: number; session: string }
  | { type: 'run_changed'; session: string; run: string; open: boolean }
  | { type: 'setting_changed'; unattended: boolean }
  | { type: 'ask_on_pages_changed'; on: boolean }
  | { type: 'session_changed'; session: string; turn: Turn }
  | { type: 'listening_changed'; session: string }
  | { type: 'page_pinned'; page: string; pinned: boolean }
  | { type: 'reply_added'; reply: string; page: string; thread: string; session: string }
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

/** `PUT /api/pages/{id}/pin`: the page and when it was pinned, null when it isn't. */
export interface PinReply {
  id: string
  pinned_ms: number | null
}

/** Every refusal's body. */
export interface ErrorBody {
  code: string
  detail: string
}
