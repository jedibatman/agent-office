<script setup lang="ts">
import { ulid } from 'ulid'
import { type Component, computed, nextTick, onScopeDispose, reactive, ref, shallowRef, toRaw, watch } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'
import AnswerList from '../answer/AnswerList.vue'
import KeptText from '../answer/KeptText.vue'
import MessageBox from '../answer/MessageBox.vue'
import ReplyPill from '../answer/ReplyPill.vue'
import { carryOver } from '../answer/carry'
import {
  type EarlierEdit,
  type EarlierEdits,
  clearEarlier,
  dropEarlier,
  dropSent,
  keepEarlier,
  loadEarlier,
  markSent,
  withoutEdits,
  withoutSent,
  withSent,
} from '../answer/earlier'
import { type OutItem, forget, noteTakenApart, send, useOutbox, wasTakenApart, whenSettled } from '../answer/outbox'
import { firstControl } from '../answer/firstControl'
import { keptEntries, keptText, movedDrafts, splitKept, withKept } from '../answer/keptText'
import { buildAnswer } from '../answer/payloads'
import { forgetPill, pageNotes, pillHidden } from '../answer/pillHidden'
import {
  type Notes,
  inViewEntry,
  isYourAsk,
  joinAgain,
  markSeen,
  nextThread,
  pillOf,
  pillThreads,
  readReplies,
  settle,
  sightOf,
  waitingThreads,
} from '../answer/replyNotes'
import {
  clearSent,
  clearStaged,
  clearStagedOf,
  clientIdFor,
  fingerprints,
  forgetLateText,
  fresh,
  hasChoices,
  loadStaged,
  nothingStaged,
  notPrefilled,
  notSending,
  releaseClientId,
  sortedJson,
  stagedKey,
  writeStaged,
} from '../answer/staged'
import { earlierAnswer, isLocked, prefill, readAnswer, sameAsAnswer, yourAnswer } from '../answer/submitted'
import { threadDomId } from '../answer/threads'
import type { Marks, PageData, Staged } from '../answer/types'
import { type VersionData, createVersionReads } from '../answer/versions'
import { ApiError, stopRun } from '../api'
import BlocksPage from '../blocks/BlocksPage.vue'
import { firstProblem } from '../blocks/validate'
import CommentSurface from '../comment/CommentSurface.vue'
import { provideComments } from '../comment/context'
import { itemKey } from '../comment/items'
import type { Root } from '../comment/roots'
import { inSight } from '../comment/sight'
import { type CommentsShown, commentThreads as threadsOf } from '../comment/threads'
import { pageTypeWord } from '../icons/map'
import { dropDeleted, usePage } from '../live'
import MockupHost from '../mockups/MockupHost.vue'
import { forgetPage } from '../mockups/images'
import { provideAssetPage } from '../mockups/scope'
import Checks from '../pages/Checks.vue'
import Decisions from '../pages/Decisions.vue'
import DeleteConfirm from '../pages/DeleteConfirm.vue'
import Draft from '../pages/Draft.vue'
import Options from '../pages/Options.vue'
import PageHeader from '../pages/PageHeader.vue'
import Plan from '../pages/Plan.vue'
import ResultBox from '../pages/ResultBox.vue'
import RunBanner from '../pages/RunBanner.vue'
import StopConfirm from '../pages/StopConfirm.vue'
import Work from '../pages/Work.vue'
import { deleteFailureLine, deletePage } from '../pages/deletePage'
import { answerData, commonData, questionState, submitLabel } from '../pages/defaults'
import { HEADER } from '../pages/stage'
import ReportView from '../report/ReportView.vue'
import { clockTime } from '../text/format'
import { onTopInset, topInset } from '../top/inset'
import Skeleton from '../ui/Skeleton.vue'
import { holdReload } from '../update/reload'
import type { AnswerView, PageType, PageWithAnswers } from '../types'

const route = useRoute()
const router = useRouter()
const id = computed(() => String(route.params.id ?? ''))
const { page, newestVersion, reload, error } = usePage(id)
const outbox = useOutbox(id)
// The page's images: fetched under its id, let go of when a new version drops them or you leave it.
const { viewIsOpen } = provideAssetPage(id, page)
// The page's items and their texts are marked, so comments can be made on them.
provideComments()

const BODIES: Partial<Record<PageType, Component>> = {
  options: Options,
  decisions: Decisions,
  plan: Plan,
  draft: Draft,
  checks: Checks,
  work: Work,
  blocks: BlocksPage,
}

const body = computed(() => (page.value ? BODIES[page.value.page_type] : undefined))
/** The data of a page you answer with one Submit; undefined for the other types. */
const data = computed(() => (page.value ? answerData(page.value.page_type, page.value.data) : undefined))
const state = computed(() => questionState(page.value?.state))
const closed = computed(() => state.value.closed)
/**
 * The agent is making the next version (rewriting-state-and-sent-threads
 * D11): the form is disabled and Submit is off, but unlike a close nothing
 * staged is let go of, here or in storage.
 */
const rewriting = computed(() => state.value.rewriting)
const result = computed(() => (data.value ? state.value.result : undefined))
const label = computed(() => (page.value ? submitLabel(page.value.page_type, commonData(page.value.data)) : ''))

/** Whether the stand-in answer is held for `p`: the page it was sent on, and not listed yet. */
function holdsStandIn(p: PageWithAnswers): boolean {
  const s = standIn.value
  return !!s && s.pageId === p.id && s.created === p.created_ms && !p.answers.some((a) => a.id === s.answer.id)
}
/** The page's answers, with the stand-in while it is held. */
function answersOf(p: PageWithAnswers): Answered[] {
  return holdsStandIn(p) ? [...p.answers, standIn.value!.answer] : p.answers
}
/** Your standing answer (not set aside) to `version` of `p`, if any. */
function standingOn(p: PageWithAnswers, version: number): Answered | undefined {
  const a = yourAnswer(answersOf(p), version)
  return a?.status === 'set_aside' ? undefined : a
}
/** Whether `work`, on a version of its type with `d`, would send exactly your standing answer to that version. */
function unchangedOn(p: PageWithAnswers, d: PageData, work: Staged): boolean {
  const a = standingOn(p, work.version)
  return a !== undefined && sameAsAnswer(work.type, d, work, a.data)
}
/**
 * Whether `work` is a copy that was sent: the page lists an answer (the
 * stand-in included) under the client id it was sent with, whatever its
 * status. It was saved, here or in another tab, before its reply or without
 * one, so its client id is used up.
 */
function usedUp(p: PageWithAnswers, work: Staged): boolean {
  const sent = work.sending
  return sent !== undefined && answersOf(p).some((a) => a.client_id === sent)
}

/** Your answer to the version on screen (the latest person-made one, whatever its status). */
const mine = computed(() => (page.value ? yourAnswer(answersOf(page.value), page.value.version) : undefined))
/** Your answer as form state on the version shown, if it can be read. */
const readBack = computed(() => {
  const p = page.value
  const d = data.value
  const a = mine.value
  return p && d && a ? readAnswer(p.page_type, d, a.data, p.version, p.title, p.created_ms) : undefined
})
/** Read-only while the agent works on your standing answer: until a result, a close, a new version or Change Answer. */
const locked = computed(() =>
  isLocked({ answer: mine.value, changing: changing.value, closed: closed.value, state: state.value }),
)
/** What the read-only form says: when you submitted, and whether the agent has it yet. */
const lockLine = computed(() => {
  const a = mine.value
  if (!locked.value || !a) return ''
  const where = a.status === 'held' ? 'Waiting for the agent to take it.' : 'The agent has your answer and is working on it.'
  return `Submitted at ${clockTime(a.made_ms)}. ${where}`
})
/**
 * Change Answer is in the page on an open page you have answered (any
 * version), so nothing an agent does takes it away while it has focus. It
 * works while the form is locked and the page isn't being rewritten.
 */
const offersChange = computed(() => {
  const p = page.value
  return !!p && !!data.value && !closed.value && answersOf(p).some((a) => a.kind === 'answer' && a.made_by_person)
})
const canChange = computed(() => locked.value && !rewriting.value)

/** The version your answer was pre-picked from, while the form shows that untouched pre-fill. */
const prefilledFrom = computed(() =>
  changing.value && staged.value.version === page.value?.version ? staged.value.prefilledFrom : undefined,
)
/**
 * The staged work was made on another type than the page's: it is about to be
 * taken apart (`leaveType`), and until then the form is empty and held.
 */
const ofAnotherType = computed(() => !!page.value && staged.value.type !== page.value.page_type)
/** The form waits, empty and read-only, for the version its work was made on. */
const waiting = computed(() => restoring.value !== undefined || ofAnotherType.value)
/**
 * The work on the form: staged work while changing or with no answer, else
 * your answer read back, else empty. The one place the form and Submit read
 * from, so work of another type gets no further than here.
 */
const shown = computed<Staged>(() => {
  const p = page.value
  if (waiting.value && p) return emptyWork(p)
  if (changing.value || !mine.value || !p || !data.value) return staged.value
  return readBack.value ?? emptyWork(p)
})

const staged = ref<Staged>(nothingStaged('options', 0))
const marks = ref<Marks>({})
/** Your edits to draft texts the agent has since changed, offered back with Restore, and stored until you submit. */
const earlierEdits = ref<EarlierEdits>({})
/** What you had typed on the page's other types, listed to copy; it goes as earlier edits do. */
const keptList = computed(() => keptEntries(earlierEdits.value))
/** The page `staged` belongs to. */
const stagedFor = ref<string>()
/**
 * You are changing your answer: the form shows `staged`, not your answer
 * read back. Turned on by a change you make, by work carried or restored
 * that differs from your answer, by work adopted from another tab, and by
 * Submit; off once that work is saved, on a new version with nothing
 * carried, when the page closes, and for another page under the same id.
 */
const changing = ref(false)
/** The version (page id, creation time, version) restored work was sent on, while it is read. */
const restoring = ref<string>()
/** The versions (page id, creation time, version) a pre-fill has been tried on: once each. */
const prefillTried = new Set<string>()
/** Earlier versions, read for a pre-fill, a restore or the names of what you had typed or answered. */
const versions = createVersionReads()
/** How long the form waits for the read of an earlier version. */
const READ_WAIT_MS = 10_000
/** The versions (page id, creation time, version) being read to name kept text. */
const naming = reactive(new Set<string>())
/** Those whose read failed or was late: their text is kept under plain labels. */
const unnamed = new Set<string>()
const versionKey = (p: PageWithAnswers, version: number) => `${p.id}:${p.created_ms}:${version}`

/** What picking your answer out of a page's answers needs of each. */
type Answered = Pick<AnswerView, 'id' | 'client_id' | 'kind' | 'version' | 'page_type' | 'data' | 'made_by_person' | 'status' | 'made_ms'>
/**
 * Your answer between its successful reply and the page read that lists it,
 * with the page (id and creation time) it was sent on, so the form never
 * shows empty in between.
 */
const standIn = ref<{ answer: Answered; pageId: string; created: number }>()
/** What Submit found missing, or why the service refused. */
const problem = ref('')
/** The words of the last Submit the form itself held back, as unfinished: what the service refuses is never here. */
const unfinished = ref('')
/** The version (page id, creation time, version) a Submit was refused on because it was being rewritten, until the next Submit. */
const caughtOn = ref<string>()
/** That version is still the one shown: a new one takes the words with it. */
const caught = computed(() => !!page.value && caughtOn.value === versionKey(page.value, page.value.version))
// Closed, or answered from another tab, the page no longer holds the choices it speaks of.
watch(
  () => caughtOn.value !== undefined && (closed.value || locked.value),
  (untrue) => {
    if (untrue) caughtOn.value = undefined
  },
)
/**
 * On a blocks page, the input the last Submit found a problem with first,
 * and a count of such Submits: the body shows what each input still needs
 * and brings that one into view, again on each press.
 */
const blockProblem = ref<{ input: string; seq: number }>()
// Hidden while the page is being rewritten. If the rewrite is dropped the
// messages come back, naming no input, so nothing scrolls or takes focus.
watch(rewriting, (on) => {
  if (on && blockProblem.value) blockProblem.value = { ...blockProblem.value, input: '' }
})
/** What happened to the last answer you sent. */
const banner = ref('')
/** Before the code of a refusal that has nothing to do with the page having changed. */
const REFUSED_FOR = "Your answer wasn't saved ("
const REFUSED_THEN_CLOSED = "Your answer wasn't saved, because the agent was rewriting this page."
const TYPE_CHANGED_FIRST = "Your answer wasn't saved: the page changed to another type first."
const REVIEW_AGAIN = 'The page changed before your answer was saved. Review the marked changes and submit again.'
/** Whether `line` says that the service refused your last answer. */
const saysRefused = (line: string) => line.startsWith(REFUSED_FOR) || [REVIEW_AGAIN, TYPE_CHANGED_FIRST].includes(line)
// Answered since, from another tab say, the page has nothing refused left to speak of. Not `locked`:
// that answer can be read for the first time with its result, or with a close.
watch(
  () => mine.value !== undefined && mine.value.status !== 'set_aside' && !changing.value,
  (answered) => {
    if (answered && saysRefused(banner.value)) banner.value = ''
  },
)
// Nothing on screen asks you to submit, or to finish the form, while the page is being rewritten.
const problemShown = computed(() => (rewriting.value && problem.value === unfinished.value ? '' : problem.value))
const bannerShown = computed(() => {
  if (rewriting.value && banner.value === REVIEW_AGAIN) return ''
  // Only while it is true.
  if (banner.value === TYPE_CHANGED_FIRST && keptList.value.length > 0) return `${banner.value} What you typed is kept above.`
  return banner.value
})
/**
 * The page this view saw become another type, and the type drawn before the
 * one shown (change-page-type D12), until you press Got It or change the
 * form. Submit is off meanwhile, so nothing is sent on a page that changed
 * under your pointer. In memory only: a page newly shown has none.
 */
const typeChange = ref<{ page: string | undefined; from: PageType }>()
const typeLine = computed(() => {
  const p = page.value
  const change = typeChange.value
  if (!p || !change || change.page !== pageKey.value) return ''
  return `The agent changed this page from ${pageTypeWord(change.from)} to ${pageTypeWord(p.page_type)}.`
})
/** The Delete confirm step. */
const deleteDialog = ref<InstanceType<typeof DeleteConfirm>>()
/** The page went while the Delete confirm step was open: it says so. */
const deleteGone = ref(false)
/** Another page took this id while the Delete confirm step was open: it says so. */
const deleteReplaced = ref(false)
/** A delete request is on its way. */
const deleting = ref(false)
/** Why the last delete failed, other than a count that changed. */
const deleteProblem = ref('')
/** A Stop request is on its way. */
const stopping = ref(false)
/** Why the last Stop failed. */
const stopProblem = ref('')
/** What the last Stop did; shown after the run banner has gone. */
const stopResult = ref('')
const stopResultLine = ref<HTMLElement>()
/** The Stop confirm step. */
const stopDialog = ref<InstanceType<typeof StopConfirm>>()
/** The run the Stop confirm step was opened for, while it is open. */
const stopFor = ref<string>()
const article = ref<HTMLElement>()
const messageBox = ref<InstanceType<typeof MessageBox>>()
const commentSurface = ref<InstanceType<typeof CommentSurface>>()
/** The page type's own component; a blocks page's opens the folded groups around an item. */
const bodyView = ref<{ reveal?: (key: string) => Promise<void> }>()
/** The page by id and creation: another page published again under the same id is a new one. */
const pageKey = computed(() => page.value && `${page.value.id}:${page.value.created_ms}`)
/** The report's body, once drawn, and the page it is of. */
const reportRoot = shallowRef<{ key: string | undefined; root: Root }>()
const articleRoot = computed<Root | undefined>(() => article.value && { node: article.value, host: article.value, body: false })
/** What comments can be made in on the page shown: its article, and a report's body. */
const commentRoots = computed<readonly Root[]>(() => [
  ...(articleRoot.value ? [articleRoot.value] : []),
  ...(reportRoot.value && reportRoot.value.key === pageKey.value ? [reportRoot.value.root] : []),
])
/** The surface reads the roots itself: they are known only once drawn, and as a prop would draw the whole page again. */
const readRoots = () => commentRoots.value
/**
 * The run a Stop has landed on. It stays open until its process exits (up
 * to the kill grace later), but its banner is done: no second Stop.
 */
const stoppedRun = ref<string>()

/**
 * The client id of another tab's answer for this page and version, on its
 * way as far as this tab knows. Only a note: that tab may close before its
 * reply, so this never locks Submit; a Submit here of the same work reuses
 * the id, and the service's dedupe stores one answer.
 */
const othersSending = ref<string>()
/** You changed the staged work while another tab's answer was noted: that work is yours to keep. */
let editedDuringNote = false
/**
 * Staged work that is not this tab's to save or clear: work just taken from
 * another tab's write (in storage already, and writing it back could undo a
 * clear that came in meanwhile), or a reset, a move to a new version, a
 * pre-fill or a Change Answer made while storage holds other work.
 */
let leaveStorage: Staged | undefined
/** The last start found stored work from a newer version than the page it had read. */
let leftNewer = false

/** Set once this view is gone: a reply that arrives later is left to the view showing its page. */
let disposed = false
onScopeDispose(() => {
  disposed = true
  window.removeEventListener('storage', onStorage)
})
window.addEventListener('storage', onStorage)
/** The answers whose reply this view is waiting for, by client id. */
const following = new Set<string>()
/** How many replies are being dealt with: out of the outbox, and what became of the answer not on the page yet. */
let dealing = 0

// A new page id starts afresh; any answer still on its way for that page
// (sent from an earlier view of it) is followed here.
watch(
  id,
  () => {
    stagedFor.value = undefined
    othersSending.value = undefined
    editedDuringNote = false
    typeChange.value = undefined
    problem.value = ''
    caughtOn.value = undefined
    blockProblem.value = undefined
    banner.value = ''
    deleteDialog.value?.close()
    stopDialog.value?.close()
    deleteProblem.value = ''
    stopProblem.value = ''
    stopResult.value = ''
    stoppedRun.value = undefined
    for (const item of outbox.value) follow(item)
  },
  { immediate: true },
)

// Keep staged choices in step with the page: restore them when the page is
// first drawn, carry them over to each new version, and drop them once the
// page is closed. A page with another creation time is another page under
// the same id (the old one was deleted and the id published again between
// two reads): it starts afresh.
watch(
  page,
  (p, old) => {
    if (p) drawn(p, old && old.id === p.id && old.created_ms === p.created_ms ? old : undefined)
  },
  { immediate: true },
)

/**
 * What is left to say of the last Submit once `p`, drawn after its `version`,
 * is another type: that the service refused it, if it did. The rest of what
 * the page said, a saved line included, was about the old type.
 */
function refusalLeft(p: PageWithAnswers, version: number): string {
  // It was refused for the version just left, whether or not you had answered that before.
  if (caughtOn.value === versionKey(p, version) || problem.value === REFUSED_THEN_CLOSED) return TYPE_CHANGED_FIRST
  if (problem.value.startsWith(REFUSED_FOR)) return problem.value
  // These outlive the version it was refused on, but not an answer to a later one, given in another tab say.
  if (standingOn(p, version) || !saysRefused(banner.value)) return ''
  return banner.value.startsWith(REFUSED_FOR) ? banner.value : TYPE_CHANGED_FIRST
}

/** Deals with a read of the page: `p`, drawn after `old`, the read of the same page before it, if any. */
function drawn(p: PageWithAnswers, old?: PageWithAnswers): void {
  const d = data.value
  if (old && old.page_type !== p.page_type) {
    typeChange.value = { page: pageKey.value, from: old.page_type }
    banner.value = refusalLeft(p, old.version)
    problem.value = ''
    caughtOn.value = undefined
  }
  // The body goes with the report: comments on it are Outdated until the page is a report again.
  if (p.page_type !== 'report') reportRoot.value = undefined
  const created = staged.value.created
  if (stagedFor.value !== p.id || (created !== undefined && created !== p.created_ms)) {
    stagedFor.value = p.id
    // What an earlier view typed late is kept text like any other to this one.
    forgetLateText(p.id)
    earlierEdits.value = loadEarlier(p.id, p.created_ms)
    start(p)
  }
  // The stand-in is for the page it was sent on, until the page lists it.
  if (standIn.value && !holdsStandIn(p)) standIn.value = undefined
  if (closed.value) {
    if (ofAnotherType.value) marks.value = {}
    staged.value = emptyWork(p)
    changing.value = false
    restoring.value = undefined
    earlierEdits.value = {}
    clearStaged(p.id)
    clearEarlier(p.id)
    return
  }
  // A saved answer takes out the earlier edits it was sent with, whether or not its reply came.
  dropSentEdits(p.id, answersOf(p).map((a) => a.client_id))
  if (old && old.page_type !== p.page_type) versions.keep(p, old.version, old.page_type, answerData(old.page_type, old.data))
  // A page without a form has nothing to carry: its empty work is simply of the version shown.
  if (!d && !ofAnotherType.value) staged.value = emptyWork(p)
  leaveType(p)
  if (!d || ofAnotherType.value) return
  // The newer work this tab's late start left alone: caught up, and with nothing of its own (a pre-fill isn't), it shows that work.
  const own = hasChoices(staged.value) && staged.value.prefilledFrom === undefined
  if (leftNewer && staged.value.version < p.version && !own) start(p)
  if (staged.value.version !== p.version && restoring.value === undefined) {
    moveToVersion(p, d, old?.version === staged.value.version ? answerData(old.page_type, old.data) : undefined)
  }
  const work = staged.value
  if (work.version !== p.version) return
  const stored = () => loadStaged(p.id, p.created_ms, p.page_type)
  // A copy on its way whose client id the page now lists was saved, here or in another tab,
  // whatever has happened to that answer since; one that is just your standing answer (sent
  // under another id, from another browser say) is nothing to keep either.
  const yours = standingOn(p, p.version)
  if (usedUp(p, work) || (work.sending !== undefined && unchangedOn(p, d, work))) {
    // Storage is cleared only while it still holds that send.
    startOver(p, stored()?.sending === work.sending)
    othersSending.value = undefined
    editedDuringNote = false
  } else if (work.prefilledFrom !== undefined && yours) {
    // An untouched pre-fill gives way to an answer to this version (from another browser, say).
    startOver(p, stored()?.prefilledFrom !== undefined)
  }
}

/** Nothing staged on `p` as it is shown; a page without a form has work of its type too, always empty. */
function emptyWork(p: PageWithAnswers): Staged {
  const d = answerData(p.page_type, p.data)
  if (d) return fresh(p.page_type, d, p.version, p.title, p.created_ms)
  return { ...nothingStaged(p.page_type, p.version), created: p.created_ms }
}

/**
 * Starts the form for `p`: from the work stored for its type, else empty.
 * Work from a newer version than `p` is another tab's, and this tab's read is
 * late: carried back to `p`, it would lose what `p` doesn't have yet.
 */
function start(p: PageWithAnswers): void {
  restoring.value = undefined
  const kept = loadStaged(p.id, p.created_ms, p.page_type)
  leftNewer = kept?.type === p.page_type && kept.version > p.version
  const own = kept?.type === p.page_type && !leftNewer ? kept : undefined
  // Work saved before staged work knew its page is this page's from now on.
  let work = own ? { ...own, created: p.created_ms } : emptyWork(p)
  const d = data.value
  // Its prints may be from before frames were sorted (add-cover-frame D5). A version never changes,
  // so today's say what it was made on, and once they are stored a later new order is no change. Work
  // that didn't say which page it was made on could be a deleted one's: its prints stay on this opening.
  if (own?.created === p.created_ms && d && own.version === p.version) work.prints = fingerprints(d, p.title)
  // Work that is just your answer, or a copy whose client id is listed (saved by a tab that
  // reloaded or closed before its reply), is nothing staged.
  if (own && d && work.version === p.version && (unchangedOn(p, d, work) || usedUp(p, work))) {
    work = emptyWork(p)
    clearStagedOf(p.id, p.created_ms, work, (w) => textsOf(p, w))
  }
  // Work of another type is `leaveType`'s to take apart, and newer work isn't this tab's: this start clears neither.
  if (kept && !own) leaveStorage = work
  staged.value = work
  changing.value = hasChoices(work)
  marks.value = {}
  othersSending.value = undefined
  editedDuringNote = false
  // A copy sent on an earlier version you have answered: whether it is just that answer needs
  // that version's data, read before it moves on (the form waits, read-only).
  if (work.version < p.version && work.sending !== undefined && standingOn(p, work.version)) {
    void finishRestore(p, work.version)
  }
}

/** `version` of `p`, as far as this view knows it: the one shown, or one in `versions`. */
function known(p: PageWithAnswers, version: number): VersionData | undefined {
  return version === p.version ? { type: p.page_type, data: answerData(p.page_type, p.data) } : versions.peek(p, version)
}

/**
 * The text you typed in `work` on `p` that is worth keeping, by the names its
 * version gives, if that is known. A pre-fill you never touched, a copy that
 * was saved, and your standing answer have none.
 */
function textsOf(p: PageWithAnswers, work: Staged): EarlierEdits {
  if (work.prefilledFrom !== undefined || usedUp(p, work)) return {}
  const made = known(p, work.version)
  const d = made?.type === work.type ? made.data : undefined
  return d && unchangedOn(p, d, work) ? {} : keptText(work, d)
}

/**
 * Takes work of another type than `p`'s apart (change-page-type D8): the text
 * typed in it is kept, and no pick crosses. The work held here and the stored
 * record are judged apart, since another tab may have written the record, and
 * so are the earlier edits of drafts that `p` no longer has. Whichever needs a
 * version read to name its text waits for that, and is looked at again then;
 * the form is held meanwhile only if it is the held work that waits. A stored
 * record from a newer version than `p` is left alone: this tab's read is late.
 */
function leaveType(p: PageWithAnswers): void {
  const missing = new Set<number>()
  /** Whether `version` is still to be read. */
  const waits = (version: number) => {
    if (known(p, version) || unnamed.has(versionKey(p, version))) return false
    missing.add(version)
    return true
  }
  const waitsFor = (work: Staged) => Object.keys(textsOf(p, work)).length > 0 && waits(work.version)

  const held = ofAnotherType.value ? staged.value : undefined
  const kept = loadStaged(p.id, p.created_ms, p.page_type)
  const stored = kept && kept.type !== p.page_type && kept.version < p.version ? kept : undefined
  const drafts =
    p.page_type === 'draft' ? {} : splitKept(withKept(earlierEdits.value, loadEarlier(p.id, p.created_ms))).drafts
  const heldWaits = held !== undefined && waitsFor(held)
  const storedWaits = stored !== undefined && waitsFor(stored)
  // Each version is asked for, not only the first that is missing.
  const draftsWait = Object.values(drafts).flat().map((edit) => waits(edit.version)).includes(true)

  if (held) {
    restoring.value = undefined
    if (!heldWaits) {
      if (held.sending !== undefined) noteTakenApart(held.sending)
      keepEdits(p, textsOf(p, held))
      problem.value = ''
      blockProblem.value = undefined
      start(p)
    }
  }
  if (stored && !storedWaits && !heldWaits) {
    if (stored.sending !== undefined) noteTakenApart(stored.sending)
    const isKept = keepEdits(p, textsOf(p, stored))
    // Then written over with this tab's work, or cleared if it has none. Work still to be moved
    // to this version is saved once it is: until then the record is the newer of the two. A record
    // whose text couldn't be stored stays, and the next read tries again.
    if (isKept && staged.value.version === p.version) save(p, staged.value)
  }
  if (Object.keys(drafts).length > 0 && !draftsWait) {
    const { gone, kept: moved } = movedDrafts(drafts, (version) => known(p, version)?.data)
    // Kept before they go, and if there is no room they stay: a tab closed then loses nothing.
    if (keepEdits(p, moved)) dropEdits(p, gone)
  }
  if (held || stored) listStored(p)
  if (missing.size > 0) void readNames(p, [...missing])
  else unnamed.clear()
}

/** Lists what other tabs have kept of `p` too. */
function listStored(p: PageWithAnswers): void {
  earlierEdits.value = withKept(earlierEdits.value, loadEarlier(p.id, p.created_ms))
}

/** Reads `missing` versions of `p`, then looks at the page again, with plain labels for those that didn't come. */
async function readNames(p: PageWithAnswers, missing: number[]): Promise<void> {
  const asked = missing.filter((version) => !naming.has(versionKey(p, version)))
  if (asked.length === 0) return
  for (const version of asked) naming.add(versionKey(p, version))
  const got = await Promise.all(asked.map((version) => inTime(versions.read(p, version))))
  asked.forEach((version, i) => {
    naming.delete(versionKey(p, version))
    if (!got[i]) unnamed.add(versionKey(p, version))
  })
  const now = page.value
  // Another page, or none, meanwhile: its own reads deal with it.
  if (disposed || !now || stagedFor.value !== now.id || now.id !== p.id || now.created_ms !== p.created_ms) return
  drawn(now)
  // Work written over meanwhile had its text kept in storage only.
  if (!closed.value) listStored(now)
}

/** Nothing staged on the version `p` shows; storage is cleared when `clear`, else left alone. */
function startOver(p: PageWithAnswers, clear: boolean): void {
  const reset = emptyWork(p)
  if (clear) clearStagedOf(p.id, p.created_ms, reset, (work) => textsOf(p, work))
  leaveStorage = reset
  staged.value = reset
  changing.value = false
}

/**
 * Whether storage holds work on `p`, of its type, other than `held`, all this tab has:
 * another tab's, which no move of this tab's own to a new version, and no
 * Change Answer here, may clear or write over. That tab, or the next one to
 * open, carries it over. A pre-fill nobody touched is nobody's work.
 */
function storedElsewhere(p: PageWithAnswers, held: Staged): boolean {
  const kept = loadStaged(p.id, p.created_ms, p.page_type)
  const same = (s: Staged) => sortedJson({ ...s, created: p.created_ms })
  return kept?.type === p.page_type && kept.prefilledFrom === undefined && same(kept) !== same(held)
}

/**
 * Moves the staged work to the version `p` shows (with data `d`): carried
 * over, with its marks and earlier edits. Work that is just your answer to
 * its own version (with data `fromData`, when known) is no change of yours
 * to carry, and nor is a pre-fill you never touched: the new version is
 * pre-picked from your answer instead.
 */
function moveToVersion(p: PageWithAnswers, d: PageData, fromData: PageData | undefined): void {
  // Another tab's answer was for the version you were shown.
  othersSending.value = undefined
  editedDuringNote = false
  blockProblem.value = undefined
  problem.value = ''
  let from = staged.value
  const isAnswer = fromData !== undefined && unchangedOn(p, fromData, from)
  // The pre-fill that follows reads your answer with this data: no need to read it again.
  if (isAnswer) versions.keep(p, from.version, from.type, fromData)
  if (from.prefilledFrom !== undefined || isAnswer) {
    from = { ...nothingStaged(from.type, from.version), created: p.created_ms, prints: from.prints }
  }
  const carried = carryOver(from, d, p.version, p.title)
  if (storedElsewhere(p, staged.value)) leaveStorage = carried.staged
  staged.value = carried.staged
  changing.value = hasChoices(carried.staged) && !unchangedOn(p, d, carried.staged)
  // Marks from before stay while their item does, until you answer.
  const stillThere = Object.entries(marks.value).filter(([key]) => Object.hasOwn(carried.staged.prints, key))
  marks.value = { ...Object.fromEntries(stillThere), ...carried.marks }
  keepEdits(p, carried.earlierEdits)
}

/** Adds to your earlier edits on `p`, here and in storage, and says whether they are stored. */
function keepEdits(p: PageWithAnswers, added: EarlierEdits): boolean {
  earlierEdits.value = withKept(earlierEdits.value, added)
  return keepEarlier(p.id, p.created_ms, added, withKept)
}

/** Takes `gone` out of your earlier edits on `p`, here and in storage. */
function dropEdits(p: PageWithAnswers, gone: EarlierEdits): void {
  earlierEdits.value = withoutEdits(earlierEdits.value, gone)
  dropEarlier(p.id, p.created_ms, gone)
}

/** Dismiss was pressed on what you had typed: the listed texts go, and focus goes to the page's heading. */
async function dismissKept(): Promise<void> {
  if (!page.value) return
  dropEdits(page.value, splitKept(earlierEdits.value).kept)
  await nextTick()
  focusHeading()
}

function focusHeading(): void {
  article.value?.querySelector<HTMLElement>('.page-head h1')?.focus({ preventScroll: true })
}

/** Got It was pressed on the line about a change of type: focus goes to the form's first control, or to the page's heading. */
async function endTypeLine(): Promise<void> {
  typeChange.value = undefined
  await nextTick()
  const first = form.value && firstControl(form.value)
  if (first) first.focus()
  else focusHeading()
}

/** Takes out the earlier edits on the page shown that were on offer in the saved answers `clientIds`, here and in storage. */
function dropSentEdits(pageId: string, clientIds: string[]): void {
  earlierEdits.value = withoutSent(earlierEdits.value, clientIds)
  dropSent(pageId, clientIds)
}

/** What `read` gives, or undefined if it hasn't settled within `READ_WAIT_MS`. */
async function inTime<T>(read: Promise<T>): Promise<T | undefined> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const late = new Promise<undefined>((done) => (timer = setTimeout(() => done(undefined), READ_WAIT_MS)))
  try {
    return await Promise.race([read, late])
  } finally {
    clearTimeout(timer)
  }
}

/**
 * Reads `version` of `p` (the version restored work was sent on), then
 * moves that work to the version shown, dropping it if it is just your
 * answer. A read that fails, or is late, carries it over as unsent work.
 */
async function finishRestore(p: PageWithAnswers, version: number): Promise<void> {
  const key = versionKey(p, version)
  restoring.value = key
  const made = versions.peek(p, version) ?? (await inTime(versions.read(p, version)))
  // Another page or type, a close or a 404 meanwhile let go of it.
  if (disposed || restoring.value !== key) return
  restoring.value = undefined
  // Work stored with no type was taken as the page's, and may have been made on another.
  const fromData = made?.type === staged.value.type ? made.data : undefined
  const now = page.value
  const d = data.value
  if (now && d && stagedFor.value === now.id && staged.value.version !== now.version) moveToVersion(now, d, fromData)
}

// A confirm step belongs to the page it was opened on. Another page under
// this id (deleted and published again between two reads) doesn't close
// it, which would move focus under the person: it stays and says so, with
// only Close, for every page type.
watch(
  () => (page.value ? `${page.value.id}:${page.value.created_ms}` : undefined),
  (now, before) => {
    if (now === undefined || before === undefined || now === before) return
    deleteReplaced.value = true
    deleteProblem.value = ''
  },
)

// Saved on every change, so a reload or a crash keeps it; work that is just your answer is not kept.
watch(staged, (s) => {
  const pageId = stagedFor.value
  const p = page.value
  const d = data.value
  if (!pageId || !p || !d || pageId !== p.id || closed.value || toRaw(s) === leaveStorage) return
  save(p, s)
})

/** Keeps `s`, this tab's work on `p`, in storage, or clears it there if it is nothing to keep. */
function save(p: PageWithAnswers, s: Staged): void {
  const d = data.value
  const mineToKeep = hasChoices(s) && !(d && s.version === p.version && unchangedOn(p, d, s))
  const put = mineToKeep ? writeStaged : clearStagedOf
  put(p.id, p.created_ms, s, (work) => textsOf(p, work))
}

// A page that is gone keeps nothing, in storage or here: if its id is
// published again, that page starts afresh.
watch(error, (err) => {
  if (err?.code !== 'not_found') return
  clearStaged(id.value)
  clearEarlier(id.value)
  forgetPage(id.value)
  forgetPill(id.value)
  stagedFor.value = undefined
  staged.value = nothingStaged(staged.value.type, 0)
  changing.value = false
  standIn.value = undefined
  restoring.value = undefined
  marks.value = {}
  earlierEdits.value = {}
  othersSending.value = undefined
  editedDuringNote = false
  // An open Delete confirm step stays, and says the page is gone.
  deleteGone.value = true
})

/** An answer for this page that is being sent or waits to be tried again. */
const answerPending = computed(() =>
  outbox.value.some((i) => i.body.kind === 'answer' && (i.state === 'sending' || i.state === 'waiting')),
)

/**
 * Your answer to an earlier version, when the version shown may be
 * pre-picked from it: the page is open, you haven't answered this version,
 * you aren't changing anything, nothing is staged, and no answer of this
 * view is on its way or waiting for the page read that lists it. An answer
 * made on another type picks nothing (change-page-type D8).
 */
function prefillSource(p: PageWithAnswers): Answered | undefined {
  if (closed.value || mine.value || changing.value || hasChoices(staged.value) || staged.value.version !== p.version) {
    return undefined
  }
  if (answerPending.value || holdsStandIn(p)) return undefined
  const last = earlierAnswer(p.answers, p.version)
  return last?.page_type === p.page_type ? last : undefined
}

/**
 * Pre-picks the version shown from your last answer to an earlier version
 * (read with that version's data), once per version, and only if nothing
 * has changed by the time the read comes back. An earlier version that is
 * gone, or a read that fails, leaves the form empty.
 */
async function tryPrefill(): Promise<void> {
  const p = page.value
  // Stored work of another type is taken apart first: a pre-fill would write over it.
  if (!p || !data.value || naming.size > 0) return
  const key = versionKey(p, p.version)
  const from = prefillTried.has(key) ? undefined : prefillSource(p)
  if (!from) return
  prefillTried.add(key)
  const fromData = (versions.peek(p, from.version) ?? (await versions.read(p, from.version)))?.data
  if (!fromData) return
  const now = page.value
  const d = data.value
  if (disposed || !now || !d || versionKey(now, now.version) !== key || prefillSource(now) === undefined) return
  const carried = prefill(now.page_type, fromData, from, d, now.version, now.title, now.created_ms)
  if (!carried) return
  marks.value = carried.marks
  keepEdits(now, carried.earlierEdits)
  if (!hasChoices(carried.staged)) return
  const picked = { ...carried.staged, created: now.created_ms, prefilledFrom: from.version }
  if (storedElsewhere(now, staged.value)) leaveStorage = picked
  staged.value = picked
  changing.value = true
}

// After every change the pre-fill might wait on: a version shown, your
// answers, staged work, an answer of this view settling.
watch(
  () => [page.value, staged.value, changing.value, answerPending.value, standIn.value, naming.size],
  () => void tryPrefill(),
  { flush: 'post', immediate: true },
)

/**
 * Another tab changed this page's staged work. When it has just submitted
 * work for the version shown, this tab shows that work and says it was
 * submitted in another tab, until the page lists that answer's client id
 * (the used-up rule in the page watcher). A cleared record resets nothing
 * here: this tab's own sends end in their reply, and work taken from
 * another tab ends when its answer is listed. Work you changed here while
 * that answer was noted is your own, and is kept, in storage too;
 * otherwise a clear made in another tab stands.
 */
function onStorage(e: StorageEvent): void {
  const p = page.value
  const d = data.value
  if (e.storageArea !== localStorage || (e.key !== null && e.key !== stagedKey(id.value))) return
  if (!p || !d || stagedFor.value !== p.id || closed.value) return
  const kept = loadStaged(p.id, p.created_ms, p.page_type)
  const sending = kept?.sending
  if (kept?.type === p.page_type && sending !== undefined && kept.version === p.version && !outbox.value.some((i) => i.clientId === sending)) {
    staged.value = leaveStorage = kept
    changing.value = true
    othersSending.value = sending
    editedDuringNote = false
    problem.value = ''
    caughtOn.value = undefined
    return
  }
  if (!kept && editedDuringNote && hasChoices(staged.value) && !unchangedOn(p, d, staged.value)) {
    // The other tab's save cleared work you changed here meanwhile: keep it in storage.
    save(p, staged.value)
  }
  // Once only: a later clear, made by hand in another tab, stands.
  if (!kept) editedDuringNote = false
  othersSending.value = undefined
}
const notSentYet = computed(() => outbox.value.some((i) => i.body.kind === 'answer' && i.state === 'waiting'))
// A new run makes the last Stop's result old news.
watch(
  () => page.value?.unattended.run?.id,
  (run) => {
    if (run === undefined) return
    stopResult.value = ''
    stopProblem.value = ''
  },
)

/** The page owner's open run that no Stop of this view has landed on: its banner shows. */
const openRun = computed(() => {
  const run = page.value?.unattended.run
  return run && !run.stopped && run.id !== stoppedRun.value ? run : undefined
})
/** The run the open Stop confirm step asks about has ended (or the page went). */
const stopEnded = computed(() => stopFor.value !== undefined && openRun.value?.id !== stopFor.value)
/** Once Stop has gone with its banner, closing the step puts focus on the page's heading. */
const stopRestore = computed(() =>
  stopEnded.value ? (article.value?.querySelector<HTMLElement>('.page-head h1') ?? undefined) : undefined,
)

/** Stop was pressed: only its click or key press opens the confirm step. */
function askStop(): void {
  stopProblem.value = ''
  stopFor.value = openRun.value?.id
  stopDialog.value?.open()
}

/** A newer version is known but not yet drawn. */
const behind = computed(() => !!page.value && page.value.version < newestVersion.value)
/** The form holds exactly your standing answer: nothing to send. */
const unchanged = computed(() => {
  const p = page.value
  const d = data.value
  return !!p && !!d && unchangedOn(p, d, shown.value)
})
const canSubmit = computed(
  () =>
    !!page.value &&
    !closed.value &&
    !rewriting.value &&
    !behind.value &&
    !answerPending.value &&
    !locked.value &&
    !unchanged.value &&
    !waiting.value &&
    typeLine.value === '',
)
/** Why Submit is off, when the form is open: the page changed type, or it holds your answer as sent. */
const submitReason = computed(() => {
  if (locked.value || closed.value || rewriting.value || answerPending.value) return ''
  if (typeLine.value !== '') return 'The page changed type: press Got It above, or change something, to submit'
  return unchanged.value ? 'Nothing changed since you submitted' : ''
})
/** What describes Submit: the banner over a page being rewritten, or the line beside it. */
const submitDescribedBy = computed(() => (rewriting.value ? 'rewriting-banner' : submitReason.value ? 'submit-reason' : undefined))

/**
 * You changed something on the form. Nothing the app puts there comes through
 * here. Pick This in the full-size view does, with the page out of sight
 * behind it, so that pick leaves the line about a change of type.
 */
function stage(s: Staged): void {
  if (!viewIsOpen()) typeChange.value = undefined
  // Changed work is not the work on its way, so it gets its own client id,
  // and is no longer the other tab's work: its save must not wipe it.
  staged.value = notPrefilled(notSending(s))
  changing.value = true
  if (othersSending.value !== undefined) editedDuringNote = true
  othersSending.value = undefined
  problem.value = ''
}

/** The answer form: Change Answer moves focus into it. */
const form = ref<HTMLElement>()

/**
 * Change Answer was pressed on the read-only form: your answer becomes
 * staged work to change, and focus goes to the form's first control
 * (`firstControl`). Only its click or key press calls this; while it is
 * unavailable it does nothing.
 */
async function changeAnswer(): Promise<void> {
  const p = page.value
  if (!canChange.value || !p) return
  const copy = toRaw(notPrefilled(shown.value))
  if (storedElsewhere(p, staged.value)) leaveStorage = copy
  staged.value = copy
  changing.value = true
  problem.value = ''
  await nextTick()
  if (form.value) firstControl(form.value)?.focus()
}

/** An earlier edit was put back in its draft: it swaps places with `typed`, your text it replaced. */
function restored(key: string, edit: EarlierEdit, typed: string | undefined): void {
  const p = page.value
  if (!p) return
  if (typed !== undefined) keepEdits(p, { [key]: [{ version: p.version, text: typed }] })
  dropEdits(p, { [key]: [edit] })
}

/** Waits for an answer's reply (once per view), then deals with it. */
function follow(item: OutItem): void {
  if (item.body.kind !== 'answer' || following.has(item.clientId)) return
  const result = whenSettled(item.clientId)
  if (!result) return
  following.add(item.clientId)
  void result.then(async (reply) => {
    dealing++
    try {
      await handleReply(item, reply)
    } finally {
      dealing--
    }
  })
}

/**
 * An answer's reply: a success clears the page's staged work and says so; a
 * stale refusal reads the page again (your choices carry over) and asks you
 * to review; one because the page is being rewritten reads it again too, and
 * says so, or asks the same if the new version is already shown
 * (rewriting-state-and-sent-threads D11); either says so instead if the page
 * changed type first (change-page-type D13); any other refusal names its code.
 * Whichever view shows the page when the reply comes deals with it.
 */
async function handleReply(item: OutItem, reply: { id: string } | ApiError) {
  const { pageId, clientId, pageCreated, type } = item
  const { version, data: sent } = item.body
  following.delete(clientId)
  // Storage is per page, not per view: a saved answer clears it wherever you
  // are, while it still holds that send (not newer work, nor another page's
  // published under the id since: pages never share a client id), and a refused
  // one lets go of its client id.
  if (!(reply instanceof ApiError)) {
    clearSent(pageId, clientId)
    dropSent(pageId, [clientId])
  } else releaseClientId(pageId, clientId)
  // This view moved on (a view of the page you come back to follows it then).
  if (disposed || pageId !== id.value) return
  forget(clientId)
  // A view you came back to while the service was down may not have read its page yet: it reads
  // it first, so it can tell whether the reply is for the page it shows.
  if (page.value === undefined) {
    await reload()
    if (disposed || pageId !== id.value) return
  }
  // Sent on a page since deleted and published again under the id: nothing here to tell or reset.
  if (pageCreated !== undefined && pageCreated !== page.value?.created_ms) return
  if (reply instanceof ApiError) {
    if (staged.value.sending === clientId) staged.value = notSending(staged.value)
    if (reply.code === 'stale_version' || reply.code === 'page_rewriting') {
      // Nothing was stored: show the page as it is now, with your choices carried over to a new version.
      await reload()
      const now = page.value
      if (disposed || pageId !== id.value || (pageCreated !== undefined && now?.created_ms !== pageCreated)) return
      // Taken apart, whatever type the page has by now: there are no marked changes to review.
      if ((now && type !== undefined && type !== now.page_type) || wasTakenApart(clientId)) banner.value = TYPE_CHANGED_FIRST
      // Closed since: your choices went with the close, so only that it wasn't saved is still true.
      else if (reply.code === 'page_rewriting' && closed.value) problem.value = REFUSED_THEN_CLOSED
      else if (reply.code === 'page_rewriting' && now?.version === version) caughtOn.value = versionKey(now, version)
      else banner.value = REVIEW_AGAIN
    } else {
      problem.value = `${REFUSED_FOR}${reply.code}).`
    }
    return
  }
  const p = page.value
  if (p && stagedFor.value === pageId) {
    // Unless you have since pressed Change Answer (the page listed it before this reply).
    // Storage was cleared above if it still held this send; newer work there stays.
    if (staged.value.sending === clientId || !hasChoices(staged.value)) startOver(p, false)
    // Your answer stays on the form until the page read that lists it.
    const answer: Answered = {
      id: reply.id,
      client_id: clientId,
      kind: 'answer',
      version,
      page_type: type ?? p.page_type,
      data: sent,
      made_by_person: true,
      status: 'held',
      made_ms: Date.now(),
    }
    standIn.value = { answer, pageId: p.id, created: p.created_ms }
    if (!holdsStandIn(p)) standIn.value = undefined
  }
  earlierEdits.value = withoutSent(earlierEdits.value, [clientId])
  // Marks for the version you answered are done with; a newer version's stay.
  if (newestVersion.value <= version) marks.value = {}
  banner.value =
    newestVersion.value > version
      ? `Your answer was saved for version ${version}; version ${newestVersion.value} has just arrived.`
      : 'Your answer was saved.'
}

function submit(): void {
  const p = page.value
  const d = data.value
  if (!p || !d || !canSubmit.value) return
  problem.value = ''
  caughtOn.value = undefined
  banner.value = ''
  // What is sent is the work on the form, staged as yours.
  staged.value = notPrefilled(shown.value)
  changing.value = true
  // A blocks page names its first problem in reading order and brings it into view.
  const first = 'blocks' in d ? firstProblem(d.blocks, staged.value) : undefined
  if (first) blockProblem.value = { input: first.input.id, seq: (blockProblem.value?.seq ?? 0) + 1 }
  const built = buildAnswer(p.page_type, d, staged.value)
  if (!built.ok) {
    problem.value = unfinished.value = built.problem
    return
  }
  blockProblem.value = undefined
  // Kept with the staged work, so another tab submitting the same work sends the same id. Work
  // still marked as sent (any change drops the mark) is exactly that answer, even once its record is gone.
  const clientId = staged.value.sending ?? clientIdFor(loadStaged(p.id, p.created_ms, p.page_type), staged.value, ulid)
  staged.value = { ...staged.value, sending: clientId }
  writeStaged(p.id, p.created_ms, staged.value, (work) => textsOf(p, work))
  othersSending.value = undefined
  editedDuringNote = false
  // The earlier edits on offer now go once this answer is saved.
  // Drafts' edits still waiting to be listed on a page without drafts weren't on offer.
  const offered = p.page_type === 'draft' ? earlierEdits.value : splitKept(earlierEdits.value).kept
  markSent(p.id, p.created_ms, offered, clientId)
  earlierEdits.value = withSent(earlierEdits.value, offered, clientId)
  const item = {
    clientId,
    pageId: p.id,
    pageCreated: p.created_ms,
    type: p.page_type,
    body: { kind: 'answer' as const, version: p.version, client_id: clientId, data: built.payload },
  }
  void send(item)
  follow({ ...item, state: 'sending' })
}

/**
 * Stops the open run of the page's owner session. The service sets aside
 * the answers the run started with and every unfinished one of the session
 * made before the Stop; the page is read again to show it.
 */
async function stopPageRun(): Promise<void> {
  const p = page.value
  if (!p || stopping.value) return
  const pageId = p.id
  const runId = p.unattended.run?.id
  stopping.value = true
  stopProblem.value = ''
  try {
    const reply = await stopRun(pageId)
    if (disposed || id.value !== pageId) return
    const n = reply.set_aside
    if (reply.stopped) stoppedRun.value = reply.run ?? runId
    // Focus goes to the result line below, not back to Stop.
    stopDialog.value?.close(false)
    stopResult.value = reply.stopped
      ? `Stopped. ${n} ${n === 1 ? 'answer' : 'answers'} set aside.`
      : 'The run had already ended.'
    await reload()
    if (disposed || id.value !== pageId) return
    // The banner, and the button that had focus, are gone: focus the result.
    await nextTick()
    stopResultLine.value?.focus()
  } catch (e) {
    if (disposed || id.value !== pageId) return
    stopProblem.value = `The run wasn't stopped (${e instanceof ApiError ? e.code : 'network'}).`
  } finally {
    stopping.value = false
  }
}

// The reply pill (add-message-replies D12). One observer watches the agent's
// reply rows (`data-reply-id`). A reply that arrives after this tab's first
// read of the page waits only if the observer's first report on its row says
// it isn't in view; a waiting thread is seen once one of its waiting replies
// comes into view, or its Show is pressed. Nothing here scrolls or moves
// focus except Show. The notes start again for a new page id or `created_ms`.
//
// A reply to a comment has no row of its own outside its card (a
// card's copy is never watched): it is in view while it is in sight in its
// open card (`inSight`, rewriting-state-and-sent-threads D8), or by
// its thread's row in the Comments index (`data-comment-thread`), which the
// observer watches too (add-comment-popover D22). That row is usually watched
// long before the reply comes, so no report follows it: new replies are
// settled at once against what was last seen, as well as on every report.
// While an unread one waits in an open card, that is looked at again every
// half second, whatever moves or uncovers it.
//
// An Ask of yours has the pill from when you send it until you have read the
// answer (add-comments-everywhere D22): `pillOf` puts replies you haven't
// seen before Asks that wait. Only Show, or its open card with the answer in
// sight, counts as reading it: its row in view doesn't. What you haven't read
// of your Asks is kept for the tab (`pageNotes`), and Hide puts the pill away
// until you reply in an Ask's thread or a reply comes.
const notes = shallowRef<Notes>()
/** The page the notes are for: `id:created_ms`. */
let notesFor: string | undefined
/** Each reply row's last report from the observer: in view or not. */
const inView = new Map<string, boolean>()
/** Each comment's index row's last report from the observer, by comment id. */
const threadInView = new Map<string, boolean>()
/** The row the observer watches for each reply id, and for each comment's index row. */
const watched = new Map<string, Element>()
const watchedThreads = new Map<string, Element>()
/** The page's comments as the comment surface last handed them over: the index's threads and the open cards. None until it has one. */
const comments = shallowRef<CommentsShown>()
watch(pageKey, () => (comments.value = undefined))
const noOpenCards: ReadonlySet<string> = new Set()
/** The page's comment threads: none before the surface has handed any over. */
const commentThreads = computed(() => comments.value?.threads ?? [])
/** Your Asks' threads. */
const asks = computed<ReadonlySet<string>>(() => new Set(commentThreads.value.filter(isYourAsk).map((t) => t.id)))
/** Hide was pressed on this page in this tab, and no reply has come since. */
const hiddenPill = computed(() => notes.value !== undefined && pillHidden.get(pageKey.value ?? '') === notes.value.known.size)
const pill = computed(() => pillOf(notes.value, commentThreads.value, hiddenPill.value))
/** A compose box holds the bottom sheet, so no thread can open, and the pill offers no Show. */
const boxed = ref(false)
watch(pageKey, () => (boxed.value = false))
/** Reports at every 5% of a row, so a long row's share of the window is seen as it grows. */
const SIGHT_STEPS = Array.from({ length: 21 }, (_, i) => i / 20)
/** Watches the window below the pinned top bar: a row behind that isn't in view (reload-after-update D2). */
const newSight = () =>
  typeof IntersectionObserver === 'undefined'
    ? undefined
    : new IntersectionObserver(onSight, { threshold: SIGHT_STEPS, rootMargin: `${-topInset()}px 0px 0px` })
let sight = newSight()
onScopeDispose(() => sight?.disconnect())
// An observer keeps the margin it was made with.
onScopeDispose(
  onTopInset(() => {
    sight?.disconnect()
    sight = newSight()
    for (const el of [...watched.values(), ...watchedThreads.values()]) sight?.observe(el)
  }),
)

/** The thread of each reply on the page. */
const replyThreads = computed(() => new Map((page.value?.replies ?? []).map((r) => [r.id, r.thread])))

/** Whether a reply is in view by what has been seen so far (`sightOf`), undefined if nothing tells yet. */
function sighted(reply: string, open: ReadonlySet<string> = comments.value?.open ?? noOpenCards): boolean | undefined {
  return sightOf(reply, (r) => replyThreads.value.get(r), inView, threadInView, open, asks.value, readable)
}

/** The row of reply `id` in the card that shows it. */
const cardRow = (id: string) => article.value?.querySelector(`.thread-card [data-reply-id="${CSS.escape(id)}"]`)

/** Whether a reply can be read in its open card now. */
function readable(id: string): boolean {
  const row = cardRow(id)
  return row != null && inSight(row)
}

/** The threads with a reply to read in a card that is open, each with its newest unread one. */
const unreadInCards = computed(() => {
  const open = comments.value?.open ?? noOpenCards
  return new Map((notes.value?.waiting ?? []).filter((w) => open.has(w.thread)).map((w) => [w.thread, w.reply]))
})

/** How often an open card with an unread reply is looked at: long enough that one flashed open counts for nothing. */
const LOOK_EVERY_MS = 500
let looking: ReturnType<typeof setInterval> | undefined
watch(
  () => [...unreadInCards.value.values()].join(' '),
  (unread) => {
    clearInterval(looking)
    looking = unread === '' ? undefined : setInterval(lookInCards, LOOK_EVERY_MS)
  },
)
onScopeDispose(() => clearInterval(looking))

function lookInCards(): void {
  let n = notes.value
  if (!n) return
  for (const [thread, reply] of unreadInCards.value) if (readable(reply)) n = markSeen(n, thread)
  if (n !== notes.value) takeNotes(n)
}

/**
 * Records what the observer saw of each row (the rule is `inViewEntry`), then
 * settles the notes. A reply that waits is seen here by its row alone: an open
 * card is `lookInCards`' to look at, so that one flashed open counts for nothing.
 */
function onSight(entries: IntersectionObserverEntry[]): void {
  for (const e of entries) {
    const { replyId, commentThread } = (e.target as HTMLElement).dataset
    if (replyId !== undefined) inView.set(replyId, inViewEntry(e, window.innerHeight - topInset()))
    else if (commentThread !== undefined) threadInView.set(commentThread, inViewEntry(e, window.innerHeight - topInset()))
  }
  let n = notes.value
  if (!n) return
  n = settle(n, sighted)
  for (const w of n.waiting) if (!asks.value.has(w.thread) && sighted(w.reply, noOpenCards)) n = markSeen(n, w.thread)
  takeNotes(n)
}

/** The pill's button that had focus when the pill began to change, and the threads the pill stood for then. */
let pillFocus: { button: Element; threads: string[] } | undefined
const threadsInPill = () => pillThreads(notes.value, commentThreads.value, hiddenPill.value)

/**
 * Makes a change that may change the pill. If that takes away the button
 * focus is on, focus would fall to the page: once drawn, it goes to the
 * pill's other button, or, with none, to the thread that left it last, or
 * the last still in it, without scrolling (to the message box if that isn't
 * on the page).
 */
function changePill(change: () => void): void {
  const button = document.activeElement?.closest('.reply-pill button')
  const follows = pillFocus === undefined && button != null
  if (follows) pillFocus = { button, threads: threadsInPill() }
  change()
  if (follows) void nextTick(keepPillFocus)
}

function keepPillFocus(): void {
  const had = pillFocus
  pillFocus = undefined
  if (!had || had.button.isConnected || document.activeElement !== document.body) return
  const other = document.querySelector<HTMLElement>('.reply-pill button')
  if (other) return other.focus({ preventScroll: true })
  const left = threadsInPill()
  const gone = had.threads.filter((t) => !left.includes(t)).pop() ?? had.threads.at(-1)
  const row = gone === undefined ? null : document.getElementById(threadDomId(gone))
  if (row) row.focus({ preventScroll: true })
  else messageBox.value?.focus()
}

/** Takes new notes, keeping focus that was in the pill. */
function takeNotes(next: Notes): void {
  changePill(() => (notes.value = next))
}

/** The row on the page for reply `id`, outside any thread card: a card's copy is never the reply's place. */
function replyRow(id: string): HTMLElement | undefined {
  const rows = article.value?.querySelectorAll<HTMLElement>(`[data-reply-id="${CSS.escape(id)}"]`) ?? []
  return [...rows].find((el) => el.closest('.thread-card') === null)
}

/** Watches one row for `id` in `rows`, swapping out an element that has gone. */
function watchRow(rows: Map<string, Element>, id: string, el: Element): void {
  if (!sight || rows.get(id) === el) return
  const old = rows.get(id)
  if (old) sight.unobserve(old)
  rows.set(id, el)
  sight.observe(el)
}

/** Stops watching rows that have left the page (an index row keyed by a comment's outbox id, once it is stored). */
function dropGone(rows: Map<string, Element>): void {
  for (const [id, el] of rows) {
    if (el.isConnected) continue
    sight?.unobserve(el)
    rows.delete(id)
  }
}

/** Watches the reply rows (outside thread cards) and the comments' index rows on screen now, after each render. */
function watchRows(): void {
  dropGone(watched)
  dropGone(watchedThreads)
  for (const el of article.value?.querySelectorAll<HTMLElement>('[data-reply-id]') ?? []) {
    const reply = el.dataset.replyId
    if (reply !== undefined && el.closest('.thread-card') === null) watchRow(watched, reply, el)
  }
  for (const el of article.value?.querySelectorAll<HTMLElement>('[data-comment-thread]') ?? []) {
    const thread = el.dataset.commentThread
    if (thread !== undefined) watchRow(watchedThreads, thread, el)
  }
}

watch(
  () => page.value && { key: `${page.value.id}:${page.value.created_ms}`, replies: page.value.replies, answers: page.value.answers },
  (now) => {
    if (!now || now.key !== notesFor) {
      notesFor = now?.key
      notes.value = undefined
      inView.clear()
      threadInView.clear()
      watched.clear()
      watchedThreads.clear()
      sight?.disconnect()
    }
    if (!now) return
    const before = notes.value ? undefined : pageNotes.get(now.key)
    notes.value = before ? joinAgain(before, now.replies, askedIn(now.answers)) : readReplies(notes.value, now.replies)
    watchRows()
    // A comment's reply adds no row to report on: settle it against what was last seen (D22).
    takeNotes(settle(notes.value, sighted))
  },
  { immediate: true, flush: 'post' },
)

/** Your Asks among a page's stored answers, by thread: known before the comment surface has read them. */
function askedIn(answers: AnswerView[]): ReadonlySet<string> {
  return new Set(threadsOf(answers, [], []).filter(isYourAsk).map((t) => t.id))
}

// What you have read of your Asks' answers is kept for when you come back to the page in this tab.
watch([notes, asks], ([n, a]) => {
  if (n && notesFor !== undefined && a.size > 0) pageNotes.set(notesFor, n)
})

/** The report was drawn for the first time: comments can be made in its body. */
function onReportRoot(node: ShadowRoot, host: HTMLElement): void {
  reportRoot.value = { key: pageKey.value, root: { node, host, body: true } }
}

/**
 * The comment surface handed over its comments: new index rows are watched
 * once drawn. The replies read with them settle in the same change, so an
 * Ask that comes with its answer goes from waiting to answered at once.
 */
function onComments(shown: CommentsShown): void {
  changePill(() => {
    comments.value = shown
    if (notes.value && notesFor === pageKey.value) notes.value = settle(readReplies(notes.value, page.value?.replies ?? []), sighted)
  })
  void nextTick(watchRows)
}

/** Hide was pressed: the pill goes until a reply comes, or until you reply in an Ask's thread (`onAsked`). */
function hidePill(): void {
  const [key, n] = [pageKey.value, notes.value]
  if (key !== undefined && n) changePill(() => pillHidden.set(key, n.known.size))
}

/** A compose box took the bottom sheet or left it, as when the window narrows: Show goes or comes back. */
function onBox(inSheet: boolean): void {
  changePill(() => (boxed.value = inSheet))
}

/** You sent a reply in an Ask's thread: its pill shows, hidden before or not. */
function onAsked(): void {
  if (pageKey.value !== undefined) pillHidden.delete(pageKey.value)
}

// What a reload in the background would lose of this page, which no event shows (reload-after-update D5):
// replies you haven't seen (nothing reports on a new one's row while the tab is in the background), change
// marks, the line about a change of type with its hold on Submit, and what the page says of your answer or a
// Stop, or is about to say of an answer. Why a Stop failed shows only in its open dialog, which holds one already.
onScopeDispose(
  holdReload(
    'here',
    () =>
      (notes.value !== undefined && notes.value.candidates.length + notes.value.waiting.length > 0) ||
      Object.keys(marks.value).length > 0 ||
      dealing > 0 ||
      [typeLine, banner, problem, stopResult].some((line) => line.value !== '') ||
      caught.value,
  ),
)

/** Threads with a reply waiting for you: the dot on a comment's marker and index row (add-comment-popover D22). */
const unseenThreads = computed<ReadonlySet<string>>(() => new Set(notes.value ? waitingThreads(notes.value) : []))

/**
 * Show was pressed: scroll the oldest waiting reply's row into view (centred,
 * or its end if it is taller than the window below the top bar), so the reply
 * itself shows even in a thread taller than that, and focus its thread. Without
 * the row, the thread is centred instead. A comment's thread opens behind
 * its highlight instead, with focus in its card (add-comment-popover D22),
 * scrolled to the reply (rewriting-state-and-sent-threads D8).
 */
function showReply(): void {
  const n = notes.value
  const thread = n && nextThread(n)
  if (!n || thread === undefined) return
  if (comments.value?.threads.some((t) => t.id === thread) && commentSurface.value) {
    void showInCard(thread, n.waiting.find((w) => w.thread === thread)?.reply)
    return
  }
  const reply = n.waiting.find((w) => w.thread === thread)?.reply
  const row = reply === undefined ? undefined : replyRow(reply)
  const el = document.getElementById(threadDomId(thread))
  if (row) {
    const tall = row.getBoundingClientRect().height > window.innerHeight - topInset()
    row.scrollIntoView({ block: tall ? 'end' : 'center', behavior: 'instant' })
  } else el?.scrollIntoView({ block: 'center', behavior: 'instant' })
  el?.focus({ preventScroll: true })
  takeNotes(markSeen(n, thread))
}

/** Show for a comment: its card opens, scrolled to the reply if that isn't in sight, which is then read. */
async function showInCard(thread: string, reply: string | undefined): Promise<void> {
  if (!(await showComment(thread))) return
  // Drawn, and focused, before it scrolls.
  await nextTick()
  const row = reply === undefined ? undefined : cardRow(reply)
  if (row && !inSight(row)) row.scrollIntoView({ block: 'nearest', behavior: 'instant' })
  if (notes.value) takeNotes(markSeen(notes.value, thread))
}

/**
 * Opens a comment's thread: the folded groups its item is in open first; then the
 * thread opens at its highlight or its item's marker, or beside its row. Says
 * whether its card opened.
 */
async function showComment(id: string): Promise<boolean> {
  const item = comments.value?.threads.find((t) => t.id === id)?.anchor.item
  const sits = comments.value?.places.get(id)
  if (item && sits !== 'hidden' && sits !== 'gone' && bodyView.value?.reveal) await bodyView.value.reveal(itemKey(item))
  return (await commentSurface.value?.showThread(id)) ?? false
}

/** Message was pressed: bring the message box into view and focus it. Only that click calls this. */
function focusMessage(): void {
  const box = messageBox.value
  if (!box) return
  const el = box.$el as HTMLElement
  el.scrollIntoView({ block: 'center' })
  box.focus()
}

/** The header's Delete was pressed: only its click or key press opens the confirm step. */
function openDelete(): void {
  deleteProblem.value = ''
  deleteGone.value = false
  deleteReplaced.value = false
  deleteDialog.value?.open()
}

/**
 * Deletes the page with the Held count the confirm step showed. Done: its
 * staged work goes and you are back at the list, without the page. A count that changed
 * meanwhile is refused: the page is read again, and the confirm step shows
 * the new count.
 */
async function confirmDelete(heldShown: number): Promise<void> {
  const p = page.value
  if (!p || deleting.value) return
  const pageId = p.id
  deleting.value = true
  deleteProblem.value = ''
  try {
    const out = await deletePage(pageId, heldShown)
    if (out.ok) {
      dropDeleted(pageId, out.reply.last_version)
      if (!disposed && id.value === pageId) {
        deleteDialog.value?.close(false)
        await router.push({ name: 'list' })
      }
      return
    }
    if (disposed || id.value !== pageId) return
    const line = deleteFailureLine(out.code)
    // A changed count, or a page already gone: reading it again shows which.
    if (line === undefined) await reload()
    else deleteProblem.value = line
  } finally {
    deleting.value = false
  }
}
</script>

<template>
  <div v-if="error?.code === 'not_found'" class="gone">
    <p class="muted">This page was deleted, or never existed.</p>
    <p><RouterLink :to="{ name: 'list' }">Back to pages</RouterLink></p>
  </div>
  <div v-else-if="error && !page" class="read-error">
    <p class="muted">The page couldn't be read ({{ error.code }}).</p>
    <button type="button" @click="reload">Try Again</button>
  </div>
  <Skeleton v-else-if="!page" kind="page" label="Loading page" />
  <article v-else ref="article" class="page">
    <PageHeader :page="page" :mark="marks[HEADER]" @delete="openDelete" @message="focusMessage" />
    <RunBanner v-if="openRun" :key="openRun.id" :run="openRun" @ask="askStop" />
    <p v-if="stopResult" ref="stopResultLine" class="banner stop-result" role="status" tabindex="-1">{{ stopResult }}</p>
    <ResultBox v-if="result" :result="result" />
    <!-- Always there, so a screen reader hears the line when it comes in; the button is outside what it reads. -->
    <div class="type-line" :class="{ banner: typeLine }">
      <p role="status">{{ typeLine }}</p>
      <button v-if="typeLine" type="button" @click="endTypeLine">Got It</button>
    </div>
    <KeptText v-if="keptList.length > 0" :entries="keptList" @dismiss="dismissKept" />
    <p v-if="bannerShown" class="banner" role="status">{{ bannerShown }}</p>
    <p v-if="restoring !== undefined" class="banner muted restoring-line">Checking your last answer…</p>
    <p v-else-if="waiting && data" class="banner muted restoring-line">Keeping what you had typed…</p>
    <p v-if="prefilledFrom !== undefined && !rewriting" class="banner prefill-line">
      Picked from your answer to version {{ prefilledFrom }}. Check each item before you submit.
    </p>
    <!-- Always there, so a screen reader hears the banner when it comes in; a new reason is read alone. -->
    <div role="status" aria-atomic="false">
      <p v-if="rewriting" id="rewriting-banner" class="banner rewriting-banner">
        <strong>The agent is rewriting this page.</strong>
        <template v-if="data"> You can't submit this version.</template>
        The new one shows here when it's ready, and you can still comment or send a message.
        <span v-if="state.status" class="muted rewriting-reason">{{ state.status }}</span>
      </p>
    </div>
    <div v-if="body" ref="form" class="answer-form">
      <component
        :is="body"
        ref="bodyView"
        :page="page"
        :staged="shown"
        :marks="marks"
        :submitted="readBack"
        :closed="closed || rewriting || answerPending || locked || waiting"
        v-bind="
          page.page_type === 'draft'
            ? { earlierEdits, rewriting, restoring: waiting, onRestored: restored }
            : page.page_type === 'blocks'
              ? { problem: rewriting ? undefined : blockProblem }
              : {}
        "
        @stage="stage"
      />
    </div>
    <ReportView
      v-if="page.page_type === 'report'"
      :key="`report:${pageKey}`"
      :page="page"
      @root="onReportRoot"
      @drawn="commentSurface?.drawn($event)"
    />
    <!-- Right after the form or the report, so its markers follow them in the tab order. -->
    <CommentSurface
      ref="commentSurface"
      :key="`comments:${pageKey}`"
      :page="page"
      :roots="readRoots"
      :unseen="unseenThreads"
      @comments="onComments"
      @asked="onAsked"
      @box="onBox"
      @dismissed="messageBox?.focus()"
    />
    <div v-if="data" class="submit-row">
      <button
        type="button"
        class="primary"
        :disabled="!canSubmit"
        :aria-describedby="submitDescribedBy"
        @click="submit"
      >
        {{ label }}
      </button>
      <template v-if="offersChange">
        <!-- Never `disabled`: a focused control that is disabled loses focus when an agent ends the lock. -->
        <button
          type="button"
          class="change-answer"
          :aria-disabled="canChange ? undefined : 'true'"
          :aria-describedby="canChange ? undefined : 'change-answer-reason'"
          @click="changeAnswer"
        >
          Change Answer
        </button>
        <span id="change-answer-reason" hidden>{{
          rewriting ? 'Not available while the agent rewrites this page' : 'Available while your answer waits for the agent'
        }}</span>
      </template>
      <span v-if="submitReason" id="submit-reason" class="muted">{{ submitReason }}</span>
      <span v-if="notSentYet" class="muted outbox-state">Not sent yet</span>
      <span v-else-if="othersSending && !answerPending" class="muted outbox-state elsewhere">Submitted in another tab</span>
      <!-- A polite live region: Held to Taken is announced without moving focus. -->
      <p v-if="lockLine" class="lock-line" aria-live="polite"><span class="tag">Read Only</span> {{ lockLine }}</p>
      <p v-if="problemShown" class="problem" role="alert">{{ problemShown }}</p>
      <p v-if="caught" class="problem" role="alert">
        Your answer wasn't saved, because the agent was rewriting this page. Your choices are kept.
      </p>
    </div>
    <AnswerList
      :page="page"
      :answers="page.answers"
      :replies="page.replies"
      :version="page.version"
      :type="page.page_type"
      :data="data"
      :versions="versions"
      :comments="comments?.threads"
      :places="comments?.places"
      :ready="comments?.ready"
      :unseen="unseenThreads"
      @reply="messageBox?.replyTo($event)"
      @show="showComment"
      @dismiss="forget"
    />
    <!-- Keyed by creation too: text typed on a deleted page doesn't carry onto one published again under its id. -->
    <MessageBox ref="messageBox" :key="pageKey" :page="page" />
  </article>
  <!-- Outside the page and the main region, beside the toasts, at the window's bottom edge: the agent's replies out of view, and your Asks. -->
  <Teleport to="body"><ReplyPill :pill="pill" :arrivals="notes?.arrivals ?? 0" :boxed="boxed" @show="showReply" @hide="hidePill" /></Teleport>
  <!-- Outside the page, so they stay open, and say so, if the page goes or is replaced, or the run ends, meanwhile. -->
  <DeleteConfirm
    ref="deleteDialog"
    :page="page"
    :gone="deleteGone"
    :replaced="deleteReplaced"
    :busy="deleting"
    :problem="deleteProblem"
    @confirm="confirmDelete"
  />
  <StopConfirm
    ref="stopDialog"
    :busy="stopping"
    :problem="stopProblem"
    :ended="stopEnded"
    :restore-to="stopRestore"
    @stop="stopPageRun"
    @close="stopFor = undefined"
  />
  <MockupHost />
</template>
