import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Ref } from 'vue'
import { ApiError } from '../api'
import { blocksData, decisionsData, draftData, optionsData, planData } from '../pages/defaults'
import { clearInput, pick, setInput, setNote, setOther, setVerdict } from '../pages/stage'
import type { AnswerView, PageWithAnswers } from '../types'
import PageView from '../views/PageView.vue'
import { type EarlierEdits, keepEarlier, loadEarlier } from './earlier'
import {
  clearStaged,
  clearStagedOf,
  clientIdFor,
  fingerprints,
  fingerprintsAsListed,
  forgetLateText,
  fresh,
  hasChoices,
  itemsOf,
  loadStaged,
  nothingStaged,
  stagedKey,
  writeStaged,
} from './staged'
import type { Staged } from './types'

/** Puts `s` in storage as another tab, or an earlier visit, left it. */
const saveStaged = (pageId: string, s: Partial<Staged>) => localStorage.setItem(stagedKey(pageId), JSON.stringify(s))

// PageView over a page the test sets by hand, and an API the test answers.
const live = vi.hoisted(() => ({ page: undefined as unknown, error: undefined as unknown, newest: undefined as unknown }))
const request = vi.hoisted(() => vi.fn())

vi.mock('../live', async () => {
  const { ref } = await import('vue')
  live.page = ref()
  live.error = ref()
  live.newest = ref(0)
  return {
    connected: ref(true),
    usePage: () => ({ page: live.page, error: live.error, newestVersion: live.newest, reload: () => Promise.resolve() }),
  }
})
vi.mock('vue-router', async () => {
  const { defineComponent, h } = await import('vue')
  return {
    useRoute: () => ({ params: { id: 'p1' } }),
    useRouter: () => ({ push: () => Promise.resolve() }),
    RouterLink: defineComponent({ setup: (_, { slots }) => () => h('a', slots.default?.()) }),
  }
})
vi.mock('../api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../api')>()),
  api: request,
  fetchVersion: (pageId: string, version: number) => request('GET', `/api/pages/${pageId}/versions/${version}`),
}))

const QUESTIONS = { questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'PG' }] }] }

function optionsPage(version: number, state: Record<string, unknown> = {}, created = 0): PageWithAnswers {
  return {
    id: 'p1',
    page_type: 'options',
    title: 'Pick',
    session: 's',
    version,
    data: QUESTIONS,
    state,
    revision: 1,
    created_ms: created,
    updated_ms: created,
    unattended_requested_version: null,
    unattended_requested: false,
    unattended: { requested: false, setting_on: false, run: null },
    owner: { label: 'alpha', turn: 'idle', last_hook_ms: null, run_open: false, open_label: null, not_listening_since_ms: null },
    boot: 'b',
    seq: 1,
    answers: [],
    replies: [],
  }
}

const KEY = 'ao:staged:p1'

/** Storage with no room for kept text: the staged record alone can be written. */
function fullForEarlier() {
  const setItem = Storage.prototype.setItem
  return vi.spyOn(Storage.prototype, 'setItem').mockImplementation(function (this: Storage, key, value) {
    if (key.startsWith('ao:earlier:')) throw new DOMException('full', 'QuotaExceededError')
    setItem.call(this, key, value)
  })
}

/** A person-made answer to version 1, held, submitted with `clientId`. */
function answerOf(data: unknown, clientId = 'c1'): AnswerView {
  return {
    id: 'a1',
    client_id: clientId,
    page: 'p1',
    version: 1,
    page_type: 'options',
    kind: 'answer',
    data,
    anchor: null,
    made_ms: 1,
    made_by_person: true,
    status: 'held',
    taken_ms: null,
    set_aside_ms: null,
    set_aside_reason: null,
  }
}

/** Another tab writes the page's staged work (or removes it), and this tab hears of it. */
async function otherTab(value: unknown): Promise<void> {
  if (value === null) localStorage.removeItem(KEY)
  else localStorage.setItem(KEY, JSON.stringify(value))
  window.dispatchEvent(new StorageEvent('storage', { key: KEY, storageArea: localStorage }))
  await flushPromises()
}

describe('kept staged work', () => {
  beforeEach(() => {
    localStorage.clear()
    request.mockReset()
    ;(live.error as Ref<ApiError | undefined>).value = undefined
  })
  afterEach(() => {
    localStorage.clear()
  })

  it('saves_and_restores_by_page', () => {
    const data = optionsData(QUESTIONS)
    const s = setNote(pick(fresh('options', data, 4), 'q:db', 'pg'), 'page', 'Hi')
    saveStaged('p1', s)
    expect(JSON.parse(localStorage.getItem(KEY) ?? 'null')).toEqual(s)
    expect(loadStaged('p1', 0, 'options')).toEqual(s)
    expect(loadStaged('p2', 0, 'options')).toBeUndefined()
    clearStaged('p1')
    expect(localStorage.getItem(KEY)).toBeNull()
    // Anything unreadable counts as nothing saved.
    localStorage.setItem(KEY, '{not json')
    expect(loadStaged('p1', 0, 'options')).toBeUndefined()
    localStorage.setItem(KEY, JSON.stringify({ ...s, values: { 'q:db': 7 } }))
    expect(loadStaged('p1', 0, 'options')).toBeUndefined()
    localStorage.setItem(KEY, JSON.stringify({ ...s, drafts: { 'd:x': { text: 'a' } } }))
    expect(loadStaged('p1', 0, 'options')).toBeUndefined()
  })

  it('read_staged_keeps_prefilled_from', () => {
    const s = pick(fresh('options', optionsData(QUESTIONS), 2), 'q:db', 'pg')
    saveStaged('p1', { ...s, prefilledFrom: 1 })
    expect(loadStaged('p1', 0, 'options')).toEqual({ ...s, prefilledFrom: 1 })
    // Only a number counts; a record without one loads as before.
    localStorage.setItem(KEY, JSON.stringify({ ...s, prefilledFrom: 'one' }))
    expect(loadStaged('p1', 0, 'options')).toEqual(s)
    saveStaged('p1', s)
    expect(loadStaged('p1', 0, 'options')).toEqual(s)
  })

  it('staged_record_from_other_creation_is_not_restored', async () => {
    const data = optionsData(QUESTIONS)
    // Staged on a page created at 100, which was deleted; the id was published again at 200.
    const old = pick(fresh('options', data, 3, undefined, 100), 'q:db', 'pg')
    expect(old.created).toBe(100)
    saveStaged('p1', old)
    expect(loadStaged('p1', 100, 'options')).toEqual(old)
    expect(loadStaged('p1', 200, 'options')).toBeUndefined()

    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(4, {}, 200)
    const view = mount(PageView)
    await flushPromises()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(false)
    // The next save replaces the old record with work for this page.
    await view.get('#page-note').setValue('New')
    await flushPromises()
    const kept = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Record<string, unknown>
    expect(kept).toMatchObject({ version: 4, created: 200, values: {}, notes: { page: 'New' } })
    view.unmount()
  })

  it('staged_record_without_created_restores', async () => {
    const data = optionsData(QUESTIONS)
    // Written before staged work knew its page's creation time.
    const old = pick(fresh('options', data, 1), 'q:db', 'pg')
    expect(old.created).toBeUndefined()
    saveStaged('p1', old)
    expect(loadStaged('p1', 200, 'options')).toEqual(old)

    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1, {}, 200)
    const view = mount(PageView)
    await flushPromises()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    view.unmount()
  })

  it('stored_prints_are_refreshed_only_for_work_known_to_be_this_pages', async () => {
    const data = optionsData(QUESTIONS)
    const page = live.page as Ref<PageWithAnswers | undefined>
    const older = { 'q:db': '00000000' }
    // Work with no creation time may be from a deleted page with this id, so its prints stay its own.
    for (const [created, prints] of [[200, fingerprints(data)], [undefined, older]] as const) {
      saveStaged('p1', { ...pick(fresh('options', data, 1, undefined, created), 'q:db', 'pg'), prints: older })
      page.value = undefined
      const view = mount(PageView)
      // The page always comes after the view: what it starts with is then saved.
      page.value = optionsPage(1, {}, 200)
      await flushPromises()
      expect(JSON.parse(localStorage.getItem(KEY) ?? 'null')).toMatchObject({ created: 200, values: { 'q:db': 'pg' }, prints })
      view.unmount()
    }
  })

  it('stored_work_from_an_older_version_keeps_its_prints_to_compare', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    saveStaged('p1', pick(fresh('options', optionsData(QUESTIONS), 1, undefined, 200), 'q:db', 'pg'))
    page.value = undefined
    const view = mount(PageView)
    // With version 2's prints in place of its own, the pick would stay on a question that changed.
    page.value = { ...optionsPage(2, {}, 200), data: { questions: [{ ...QUESTIONS.questions[0], title: 'Another question' }] } }
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()
  })

  it('restored_plan_approval_outlives_an_unchanged_version', async () => {
    // A plan's header print covers its title: without it, the refreshed print would no longer match.
    const page = live.page as Ref<PageWithAnswers | undefined>
    const data = { sections: [{ heading: 'Steps', body: 'Do it.' }], questions: [] }
    const plan = (version: number): PageWithAnswers => ({ ...optionsPage(version, {}, 200), page_type: 'plan', data })
    saveStaged('p1', setVerdict(fresh('plan', planData(data), 1, 'Pick', 200), 'page', 'approve'))
    page.value = undefined
    const view = mount(PageView)
    page.value = plan(1)
    await flushPromises()
    page.value = plan(2)
    await flushPromises()
    expect(JSON.parse(localStorage.getItem(KEY) ?? 'null')).toMatchObject({ version: 2, verdicts: { page: 'approve' } })
    view.unmount()
  })

  it('recreated_page_without_404_drops_staged_work', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1, {}, 100)
    const view = mount(PageView)
    await flushPromises()
    const radioInput = () => view.get('input[type=radio]').element as HTMLInputElement
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    expect(loadStaged('p1', 100, 'options')?.values).toEqual({ 'q:db': 'pg' })
    // Deleted and published again between two reads: this tab never sees a 404.
    page.value = optionsPage(2, {}, 200)
    await flushPromises()
    expect(radioInput().checked).toBe(false)
    expect(localStorage.getItem(KEY)).toBeNull()
    // A normal new version of that page carries the pick over.
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    page.value = optionsPage(3, {}, 200)
    await flushPromises()
    expect(radioInput().checked).toBe(true)
    expect(loadStaged('p1', 200, 'options')).toMatchObject({ version: 3, created: 200, values: { 'q:db': 'pg' } })
    view.unmount()
  })

  it('not_found_then_recreated_drops_staged_work', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    const error = live.error as Ref<ApiError | undefined>
    page.value = optionsPage(1, {}, 100)
    const view = mount(PageView)
    await flushPromises()
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    // Gone, then back under the same id; its creation time doesn't tell them apart here.
    error.value = new ApiError(404, 'not_found', 'not_found')
    page.value = undefined
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    error.value = undefined
    page.value = optionsPage(2, {}, 100)
    await flushPromises()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(false)
    view.unmount()
  })

  it('clears_on_success_closed_or_gone', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    const error = live.error as Ref<ApiError | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const stagePick = async () => {
      await view.get('input[type=radio]').setValue(true)
      await flushPromises()
      expect(loadStaged('p1', 0, 'options')?.values).toEqual({ 'q:db': 'pg' })
    }

    // Accepted: gone from storage.
    await stagePick()
    request.mockResolvedValueOnce({ id: 'ans-1' })
    await view.get('button.primary').trigger('click')
    await flushPromises()
    expect(request).toHaveBeenCalledWith('POST', '/api/pages/p1/answers', expect.objectContaining({ kind: 'answer', version: 1 }))
    expect(localStorage.getItem(KEY)).toBeNull()

    // Closed by the agent (on the next version: the answer to version 1 stays on its form).
    page.value = optionsPage(2)
    await flushPromises()
    await stagePick()
    page.value = optionsPage(2, { closed: true })
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()

    // Gone from the service.
    page.value = optionsPage(3)
    await flushPromises()
    await stagePick()
    error.value = new ApiError(404, 'not_found', 'not_found')
    page.value = undefined
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()
  })

  it('second_tab_reuses_client_id', async () => {
    const data = optionsData(QUESTIONS)
    const work = pick(fresh('options', data, 1), 'q:db', 'pg')
    const mint = () => 'NEW'
    // The same work on the same version, already on its way: its id.
    expect(clientIdFor({ ...work, sending: 'OLD' }, work, mint)).toBe('OLD')
    // Key order doesn't matter, only what is staged.
    expect(clientIdFor({ ...setNote(work, 'page', 'a'), sending: 'OLD' }, { ...work, notes: { page: 'a' } }, mint)).toBe('OLD')
    // Other work, another version, or nothing on its way: a new id.
    expect(clientIdFor({ ...setNote(work, 'page', 'b'), sending: 'OLD' }, work, mint)).toBe('NEW')
    expect(clientIdFor({ ...work, version: 2, sending: 'OLD' }, work, mint)).toBe('NEW')
    expect(clientIdFor(work, work, mint)).toBe('NEW')
    expect(clientIdFor(undefined, work, mint)).toBe('NEW')

    // A tab that opens the page while another tab's answer waits sends it with the same id.
    saveStaged('p1', { ...work, sending: 'FROM-TAB-A' })
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    request.mockResolvedValueOnce({ id: 'ans-1' })
    await view.get('button.primary').trigger('click')
    await flushPromises()
    expect(request).toHaveBeenCalledWith('POST', '/api/pages/p1/answers', expect.objectContaining({ client_id: 'FROM-TAB-A' }))
    expect(localStorage.getItem(KEY)).toBeNull()

    // A press with no answer on its way keeps its new id with the staged work, for another tab to use
    // (on the next version: the answer to version 1 stays on its form, read-only).
    page.value = optionsPage(2)
    await flushPromises()
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    let reply: (value: unknown) => void = () => {}
    request.mockReturnValueOnce(new Promise((done) => (reply = done)))
    await view.get('button.primary').trigger('click')
    await flushPromises()
    const sent = request.mock.calls.at(-1)?.[2] as { client_id: string }
    expect(sent.client_id).not.toBe('FROM-TAB-A')
    expect(loadStaged('p1', 0, 'options')?.sending).toBe(sent.client_id)
    // Refused: the id is let go, so the next Submit is a new answer.
    reply(Promise.reject(new ApiError(422, 'invalid_data', 'no')))
    await flushPromises()
    expect(loadStaged('p1', 0, 'options')?.sending).toBeUndefined()
    expect(loadStaged('p1', 0, 'options')?.values).toEqual({ 'q:db': 'pg' })
    view.unmount()
  })

  it('other_tab_pending_shows_through_storage', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const radioInput = () => view.get('input[type=radio]').element as HTMLInputElement
    const submit = () => view.get('button.primary').element as HTMLButtonElement
    const choices = () => view.get('fieldset.choices input[type=radio]').element as HTMLInputElement
    const elsewhere = () => view.find('.outbox-state.elsewhere').exists()
    expect(submit().disabled).toBe(false)

    // Another tab presses Submit: this one shows what it sends and says so, but stays usable.
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    expect(radioInput().checked).toBe(true)
    expect(view.get('.outbox-state.elsewhere').text()).toBe('Submitted in another tab')
    expect(choices().disabled).toBe(false)
    expect(submit().disabled).toBe(false)

    // Refused there: the id is let go.
    await otherTab(work)
    expect(elsewhere()).toBe(false)

    // Saved there: its record goes, and this tab shows that work until the page lists the answer.
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    expect(elsewhere()).toBe(true)
    await otherTab(null)
    expect(elsewhere()).toBe(false)
    expect(radioInput().checked).toBe(true)
    page.value = { ...optionsPage(1), answers: [answerOf({ answers: { db: 'pg' } }, 'FROM-TAB-A')] }
    await flushPromises()
    // Listed: your answer, read-only, and nothing staged.
    expect(radioInput().checked).toBe(true)
    expect(choices().disabled).toBe(true)
    expect(localStorage.getItem(KEY)).toBeNull()
    expect(request).not.toHaveBeenCalled()

    // What came from another tab isn't written back: a clear that races in stays cleared.
    localStorage.setItem(KEY, JSON.stringify({ ...work, sending: 'FROM-TAB-A' }))
    window.dispatchEvent(new StorageEvent('storage', { key: KEY, storageArea: localStorage }))
    localStorage.removeItem(KEY)
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()
  })

  it('adopted_work_resent_after_its_record_clears_keeps_its_id', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    // Another tab sends this work, and its reply clears the record before this tab's next page read.
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    await otherTab(null)
    // Sent from here too, it is the same answer: the service stores it once.
    request.mockResolvedValueOnce({ id: 'ans-1' })
    await view.get('button.primary').trigger('click')
    await flushPromises()
    expect(request).toHaveBeenCalledWith('POST', '/api/pages/p1/answers', expect.objectContaining({ client_id: 'FROM-TAB-A' }))
    view.unmount()
  })

  it('reply_for_a_replaced_page_leaves_the_new_page_alone', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1, {}, 100)
    const view = mount(PageView)
    await flushPromises()
    const radioInput = () => view.get('input[type=radio]').element as HTMLInputElement
    const choices = () => view.get('fieldset.choices input[type=radio]').element as HTMLInputElement
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    let reply: (value: unknown) => void = () => {}
    request.mockReturnValueOnce(new Promise((done) => (reply = done)))
    await view.get('button.primary').trigger('click')
    await flushPromises()
    // Deleted and published again under the id before the reply: another page.
    page.value = optionsPage(1, {}, 200)
    await flushPromises()
    expect(radioInput().checked).toBe(false)
    saveStaged('p1', { ...setNote(fresh('options', optionsData(QUESTIONS), 1, undefined, 200), 'page', 'New page') })
    reply({ id: 'ans-1' })
    await flushPromises()
    // The answer was the old page's: nothing of it shows or locks here, and the new page's record stays.
    expect(radioInput().checked).toBe(false)
    expect(choices().disabled).toBe(false)
    expect(loadStaged('p1', 200, 'options')?.notes).toEqual({ page: 'New page' })
    // Nor does it say anything about an answer here.
    expect(view.findAll('[role=status]').map((el) => el.text()).join('')).toBe('')
    view.unmount()
  })

  it('reply_leaves_a_newer_send_from_another_tab_in_storage', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    let reply: (value: unknown) => void = () => {}
    request.mockReturnValueOnce(new Promise((done) => (reply = done)))
    await view.get('button.primary').trigger('click')
    await flushPromises()
    const sent = (request.mock.calls.at(-1)?.[2] as { client_id: string }).client_id
    // Another tab changes the work and sends it before this tab's reply.
    const newer = { ...setNote(pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg'), 'page', 'Later'), sending: 'FROM-TAB-B' }
    await otherTab(newer)
    expect(sent).not.toBe('FROM-TAB-B')
    reply({ id: 'ans-1' })
    await flushPromises()
    // This tab's answer was saved, but storage holds the other tab's send, which stays.
    expect(loadStaged('p1', 0, 'options')?.sending).toBe('FROM-TAB-B')
    expect(loadStaged('p1', 0, 'options')?.notes).toEqual({ page: 'Later' })
    view.unmount()
  })

  it('reply_leaves_newer_unsent_work_in_storage', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    let reply: (value: unknown) => void = () => {}
    request.mockReturnValueOnce(new Promise((done) => (reply = done)))
    await view.get('button.primary').trigger('click')
    await flushPromises()
    // Another tab changes the work (not sent yet) before this tab's reply.
    await otherTab(setNote(pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg'), 'page', 'Later'))
    reply({ id: 'ans-1' })
    await flushPromises()
    // This tab's answer was saved; the other tab's newer work stays in storage.
    expect(loadStaged('p1', 0, 'options')?.notes).toEqual({ page: 'Later' })
    expect(loadStaged('p1', 0, 'options')?.sending).toBeUndefined()
    view.unmount()
  })

  it('stale_reply_for_a_replaced_page_says_nothing', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1, {}, 100)
    const view = mount(PageView)
    await flushPromises()
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    let reply: (value: unknown) => void = () => {}
    request.mockReturnValueOnce(new Promise((done) => (reply = done)))
    await view.get('button.primary').trigger('click')
    await flushPromises()
    page.value = optionsPage(1, {}, 200)
    await flushPromises()
    reply(Promise.reject(new ApiError(409, 'stale_version', 'stale')))
    await flushPromises()
    expect(view.findAll('[role=status]').map((el) => el.text()).join('')).toBe('')
    expect(view.find('[role=alert]').exists()).toBe(false)
    view.unmount()
  })

  it('stored_copy_of_listed_answer_is_cleared_on_load', async () => {
    // Saved without `sending` (changed back to the answer in a tab that then closed, say).
    saveStaged('p1', pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg'))
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = { ...optionsPage(1), answers: [answerOf({ answers: { db: 'pg' } })] }
    const view = mount(PageView)
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    // Your answer, read-only.
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    expect((view.get('fieldset.choices input[type=radio]').element as HTMLInputElement).disabled).toBe(true)
    view.unmount()
  })

  it('sent_copy_is_kept_while_only_an_older_send_is_listed', async () => {
    // The same picks went again under a new id after the first answer was set aside.
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    saveStaged('p1', { ...work, sending: 'NEW' })
    const page = live.page as Ref<PageWithAnswers | undefined>
    const older = { ...answerOf({ answers: { db: 'pg' } }, 'OLD'), status: 'set_aside' as const }
    page.value = { ...optionsPage(1), answers: [older] }
    const view = mount(PageView)
    await flushPromises()
    expect(loadStaged('p1', 0, 'options')?.sending).toBe('NEW')
    // A later read listing only the older send leaves it too.
    page.value = { ...optionsPage(1), answers: [{ ...older }] }
    await flushPromises()
    expect(loadStaged('p1', 0, 'options')?.sending).toBe('NEW')
    view.unmount()
  })

  it('sent_copy_equal_to_your_answer_from_elsewhere_is_cleared', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    expect(view.find('.outbox-state.elsewhere').exists()).toBe(true)
    // The same picks arrive as your answer under another id (another browser, say): the copy is just your answer.
    page.value = { ...optionsPage(1), answers: [answerOf({ answers: { db: 'pg' } }, 'ELSEWHERE')] }
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    expect(view.find('.outbox-state.elsewhere').exists()).toBe(false)
    expect((view.get('fieldset.choices input[type=radio]').element as HTMLInputElement).disabled).toBe(true)
    view.unmount()
  })

  it('edit_during_other_tab_note_survives_its_save', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    expect(view.find('.outbox-state.elsewhere').exists()).toBe(true)
    // You type a note: that is new work, not what the other tab sent.
    await view.get('#page-note').setValue('Mine')
    await flushPromises()
    expect(view.find('.outbox-state.elsewhere').exists()).toBe(false)
    // The other tab's answer is saved and it clears storage: your note stays, here and in storage.
    await otherTab(null)
    expect((view.get('#page-note').element as HTMLTextAreaElement).value).toBe('Mine')
    expect(loadStaged('p1', 0, 'options')?.notes).toEqual({ page: 'Mine' })
    // That kept your edit once; a later clear made by hand in another tab stands.
    await otherTab(null)
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()
  })

  it('clear_in_other_tab_is_not_undone', async () => {
    saveStaged('p1', pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg'))
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    // You clear the page's staged work in another tab; this one, untouched, doesn't bring it back.
    await otherTab(null)
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()
  })

  it('silent_other_tab_does_not_lock_submit', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const elsewhere = () => view.find('.outbox-state.elsewhere').exists()
    // Another tab presses Submit, then closes before any reply: no event ever follows.
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    expect(elsewhere()).toBe(true)
    // This tab can still send, with the same id, so the service stores one answer.
    request.mockResolvedValueOnce({ id: 'ans-1' })
    await view.get('button.primary').trigger('click')
    await flushPromises()
    expect(request).toHaveBeenCalledWith('POST', '/api/pages/p1/answers', expect.objectContaining({ client_id: 'FROM-TAB-A' }))
    expect(elsewhere()).toBe(false)

    // A new version shown drops the note, since that answer was for the old one.
    await otherTab({ ...work, sending: 'FROM-TAB-B' })
    expect(elsewhere()).toBe(true)
    page.value = optionsPage(2)
    await flushPromises()
    expect(elsewhere()).toBe(false)
    view.unmount()
  })

  it('used_up_copy_of_a_set_aside_answer_is_cleared', async () => {
    // A tab saved this answer and closed before its reply; the answer was then set aside.
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    saveStaged('p1', { ...work, sending: 'OLD' })
    const page = live.page as Ref<PageWithAnswers | undefined>
    const setAside = { ...answerOf({ answers: { db: 'pg' } }, 'OLD'), status: 'set_aside' as const }
    page.value = { ...optionsPage(1), answers: [setAside] }
    const view = mount(PageView)
    await flushPromises()
    // Its id is used up: nothing staged, and the form shows that answer, open.
    expect(localStorage.getItem(KEY)).toBeNull()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    expect((view.get('fieldset.choices input[type=radio]').element as HTMLInputElement).disabled).toBe(false)
    request.mockResolvedValueOnce({ id: 'ans-2' })
    await view.get('button.primary').trigger('click')
    await flushPromises()
    const sent = request.mock.calls.at(-1)?.[2] as { client_id: string }
    expect(sent.client_id).not.toBe('OLD')
    view.unmount()
  })

  it('adopted_work_whose_answer_is_set_aside_is_cleared', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    // Another tab sends this work; its answer is saved and set aside before this tab's next read.
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    await otherTab(null)
    const setAside = { ...answerOf({ answers: { db: 'pg' } }, 'FROM-TAB-A'), status: 'set_aside' as const }
    page.value = { ...optionsPage(1), answers: [setAside] }
    await flushPromises()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    expect((view.get('fieldset.choices input[type=radio]').element as HTMLInputElement).disabled).toBe(false)
    request.mockResolvedValueOnce({ id: 'ans-2' })
    await view.get('button.primary').trigger('click')
    await flushPromises()
    const sent = request.mock.calls.at(-1)?.[2] as { client_id: string }
    expect(sent.client_id).not.toBe('FROM-TAB-A')
    view.unmount()
  })

  it('saved_copy_clears_only_its_own_record', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    // The other tab's answer is saved, and it stages new work before this tab's next read.
    await otherTab(setNote(work, 'page', 'Next'))
    page.value = { ...optionsPage(1), answers: [answerOf({ answers: { db: 'pg' } }, 'FROM-TAB-A')] }
    await flushPromises()
    // This tab shows the answer; the other tab's new work stays in storage.
    expect((view.get('fieldset.choices input[type=radio]').element as HTMLInputElement).disabled).toBe(true)
    expect(loadStaged('p1', 0, 'options')?.notes).toEqual({ page: 'Next' })
    view.unmount()
  })

  it('late_reply_keeps_change_answer', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const choices = () => view.get('fieldset.choices input[type=radio]').element as HTMLInputElement
    const change = () => view.get('button.change-answer')
    await view.get('input[type=radio]').setValue(true)
    await flushPromises()
    let reply: (value: unknown) => void = () => {}
    request.mockReturnValueOnce(new Promise((done) => (reply = done)))
    await view.get('button.primary').trigger('click')
    await flushPromises()
    // The page read lists the answer before its reply arrives, and you press Change Answer.
    const sent = request.mock.calls.at(-1)?.[2] as { client_id: string }
    page.value = { ...optionsPage(1), answers: [answerOf({ answers: { db: 'pg' } }, sent.client_id)] }
    await flushPromises()
    expect(change().attributes('aria-disabled')).toBeUndefined()
    await change().trigger('click')
    await flushPromises()
    expect(change().attributes('aria-disabled')).toBe('true')
    reply({ id: 'a1' })
    await flushPromises()
    // The reply doesn't lock the form again: you are still changing your answer.
    expect(change().attributes('aria-disabled')).toBe('true')
    expect(choices().disabled).toBe(false)
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    view.unmount()
  })
})

describe('staged work and its type', () => {
  beforeEach(() => {
    localStorage.clear()
    clearStaged('p1')
  })
  afterEach(() => {
    vi.restoreAllMocks()
    localStorage.clear()
  })

  const QS = [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'PG' }] }]
  const PLAN = planData({ sections: [{ heading: 'One', body: 'a' }], questions: QS })
  /** A work's typed text, as far as these tests type any: its page note. */
  const texts = (s: Staged): EarlierEdits =>
    s.notes.page === undefined ? {} : { 't:Page note': [{ version: s.version, text: s.notes.page }] }
  const onOptions = (version: number, note: string) =>
    setNote(pick(fresh('options', optionsData(QUESTIONS), version, undefined, 7), 'q:db', 'pg'), 'page', note)
  const onPlan = (version: number, note: string) =>
    setNote(setVerdict(fresh('plan', PLAN, version, undefined, 7), 'page', 'approve'), 'page', note)
  const kept = () => (loadEarlier('p1', 7)['t:Page note'] ?? []).map((e) => e.text)
  const stored = () => JSON.parse(localStorage.getItem(KEY) ?? 'null') as Staged | null

  it('type_survives_a_save_and_a_load', () => {
    writeStaged('p1', 7, onPlan(2, 'Hi'), texts)
    expect(stored()?.type).toBe('plan')
    // Whatever the page is now, the work says what it was made on.
    expect(loadStaged('p1', 7, 'options')).toEqual(onPlan(2, 'Hi'))
    expect(nothingStaged('report', 3)).toMatchObject({ type: 'report', version: 3, values: {}, notes: {} })
  })

  it('record_without_a_type_gets_the_pages', () => {
    const before: Partial<Staged> = { ...onPlan(2, 'Hi') }
    delete before.type
    saveStaged('p1', before)
    expect(loadStaged('p1', 7, 'plan')).toEqual(onPlan(2, 'Hi'))
    // It counts as the same type as the work that replaces it: no text to keep.
    writeStaged('p1', 7, onOptions(3, 'New'), texts)
    expect(stored()?.notes.page).toBe('New')
    expect(kept()).toEqual([])
    // One that isn't a type at all can't be read.
    saveStaged('p1', { ...before, type: 7 as unknown as 'plan' })
    expect(loadStaged('p1', 7, 'plan')).toBeUndefined()
  })

  it('write_keeps_the_text_of_an_older_type', () => {
    saveStaged('p1', onOptions(1, 'Typed'))
    writeStaged('p1', 7, onPlan(2, 'New'), texts)
    expect(stored()).toEqual(onPlan(2, 'New'))
    expect(kept()).toEqual(['Typed'])
  })

  it('clear_keeps_the_text_of_an_older_type', () => {
    saveStaged('p1', onOptions(1, 'Typed'))
    clearStagedOf('p1', 7, fresh('plan', PLAN, 2, undefined, 7), texts)
    expect(stored()).toBeNull()
    expect(kept()).toEqual(['Typed'])
    // Of the work's own type it is cleared as ever.
    saveStaged('p1', onPlan(2, 'Mine'))
    clearStagedOf('p1', 7, fresh('plan', PLAN, 2, undefined, 7), texts)
    expect(stored()).toBeNull()
    expect(kept()).toEqual(['Typed'])
  })

  it('late_tab_leaves_a_newer_type_alone', () => {
    const newer = onPlan(2, 'New')
    saveStaged('p1', newer)
    // Typing: one kept text, however many keys it took.
    for (const note of ['L', 'La', 'Late']) writeStaged('p1', 7, onOptions(1, note), texts)
    expect(stored()).toEqual(newer)
    expect(kept()).toEqual(['Late'])
    // Taken back in that tab, it goes, and the record stays.
    clearStagedOf('p1', 7, fresh('options', optionsData(QUESTIONS), 1, undefined, 7), texts)
    expect(stored()).toEqual(newer)
    expect(kept()).toEqual([])
  })

  it('late_text_leaves_the_same_text_kept_before_it', () => {
    saveStaged('p1', onPlan(2, 'New'))
    keepEarlier('p1', 7, { 't:Page note': [{ version: 1, text: 'Same' }] })
    writeStaged('p1', 7, onOptions(1, 'Same'), texts)
    writeStaged('p1', 7, onOptions(1, 'Same, and more'), texts)
    expect(kept().sort()).toEqual(['Same', 'Same, and more'])
  })

  it('late_text_goes_back_into_its_record_when_the_newer_one_goes', () => {
    saveStaged('p1', onPlan(2, 'New'))
    writeStaged('p1', 7, onOptions(1, 'Lat'), texts)
    localStorage.removeItem(KEY)
    writeStaged('p1', 7, onOptions(1, 'Late'), texts)
    expect(stored()?.notes.page).toBe('Late')
    expect(kept()).toEqual([])
  })

  it('text_kept_before_forgetting_stays', () => {
    const write = () => writeStaged('p1', 7, onOptions(1, 'Again'), texts)
    const clear = () => clearStagedOf('p1', 7, fresh('options', optionsData(QUESTIONS), 1, undefined, 7), texts)
    for (const late of [write, clear]) {
      localStorage.clear()
      saveStaged('p1', onPlan(2, 'New'))
      writeStaged('p1', 7, onOptions(1, 'Late'), texts)
      forgetLateText('p1')
      late()
      expect(kept()).toContain('Late')
    }
  })

  it('text_stays_once_its_work_has_moved_on', () => {
    saveStaged('p1', onPlan(2, 'New'))
    writeStaged('p1', 7, onOptions(1, 'Late'), texts)
    // The tab holds other work now: whatever it does, that text isn't its to take out.
    writeStaged('p1', 7, onPlan(2, 'Newer'), texts)
    expect(kept()).toEqual(['Late'])
  })

  it('deleted_pages_record_is_written_over', () => {
    const old = { ...onOptions(1, 'Of the old page'), created: 3 }
    saveStaged('p1', old)
    writeStaged('p1', 7, onPlan(2, 'New'), texts)
    expect(stored()).toEqual(onPlan(2, 'New'))
    expect(kept()).toEqual([])
    saveStaged('p1', old)
    clearStagedOf('p1', 7, fresh('plan', PLAN, 2, undefined, 7), texts)
    expect(stored()).toBeNull()
    expect(kept()).toEqual([])
  })

  it('full_storage_keeps_the_record_whose_text_it_cannot_keep', () => {
    const old = onOptions(1, 'Typed')
    for (const act of [
      () => writeStaged('p1', 7, onPlan(2, 'New'), texts),
      () => clearStagedOf('p1', 7, fresh('plan', PLAN, 2, undefined, 7), texts),
    ]) {
      saveStaged('p1', old)
      const full = fullForEarlier()
      act()
      expect(stored()).toEqual(old)
      // With room again, the same write goes through.
      full.mockRestore()
      act()
      expect(stored()).not.toEqual(old)
      expect(kept()).toEqual(['Typed'])
      localStorage.clear()
    }
    // A tab behind that couldn't keep its text has none to take back later.
    saveStaged('p1', onPlan(2, 'New'))
    const full = fullForEarlier()
    writeStaged('p1', 7, onOptions(1, 'Late'), texts)
    full.mockRestore()
    keepEarlier('p1', 7, { 't:Page note': [{ version: 1, text: 'Late' }] })
    clearStagedOf('p1', 7, fresh('options', optionsData(QUESTIONS), 1, undefined, 7), texts)
    expect(kept()).toEqual(['Late'])
  })

  it('same_picks_on_another_type_are_not_the_same_send', () => {
    const work = pick(fresh('options', optionsData(QUESTIONS), 1), 'q:db', 'pg')
    expect(clientIdFor({ ...work, type: 'plan', sending: 'OLD' }, work, () => 'NEW')).toBe('NEW')
  })

  it('fingerprints_are_as_stored_before_types', () => {
    // A print that changes drops every unsent pick at the update that changes it.
    const prints = {
      options: fingerprints(optionsData({ questions: QS })),
      decisions: fingerprints(decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c' }] })),
      plan: fingerprints(PLAN, 'The Plan'),
      draft: fingerprints(draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 't' }] })),
      blocks: fingerprints(blocksData({ blocks: [{ type: 'text', body: 'Hi' }, { type: 'field', id: 'f', label: 'F' }] })),
    }
    expect(prints).toEqual({
      options: { 'q:db': 'f3c8587f' },
      decisions: { 'a:x': 'db1b04ee' },
      plan: { 'p:summary': 'a762dca3', 'q:db': 'f3c8587f', 's:0': '2d6a2263' },
      draft: { 'd:pr': '6edf41f5' },
      blocks: { 'c:root/0': '36993059', 'i:f': 'feb120c7' },
    })
  })

  it('frames_are_sorted_by_code_unit', () => {
    // The same in every browser and language: a capital first, and `é` after `z`.
    const labels = ['é', 'a', 'z', 'B']
    const of = (list: string[]) => optionsData({ questions: [{ id: 'q', title: 'Q', options: [{ id: 'o', name: 'O', images: list.map((label) => ({ asset: 'a', alt: label, label })) }] }] })
    expect(fingerprints(of(labels))).toEqual(fingerprintsAsListed(of(['B', 'a', 'z', 'é'])))
    expect(fingerprintsAsListed(of(labels))).not.toEqual(fingerprints(of(labels)))
  })
})

describe('reading what typed text was for', () => {
  const page = () => live.page as Ref<PageWithAnswers | undefined>
  const planPage = (version: number, answers: AnswerView[] = []): PageWithAnswers => ({
    ...optionsPage(version),
    page_type: 'plan',
    data: { sections: [], ...QUESTIONS },
    answers,
  })
  /** What the panel lists, as `label: text`. */
  const listed = (view: ReturnType<typeof mount>) =>
    view.findAll('.kept-text li').map((li) => `${li.get('.kept-name').text()}: ${li.get('.kept-words').text()}`)
  const readsOf = (version: number) => request.mock.calls.filter((c) => String(c[1]).endsWith(`/versions/${version}`)).length
  /** Work on version 1, on its way under a client id the page doesn't list. */
  const sent = { ...setOther(fresh('options', optionsData(QUESTIONS), 1, undefined, 0), 'q:db', 'Neither'), sending: 'X' }
  let answer: (reply: unknown) => void = () => {}
  let refuse: (e: unknown) => void = () => {}

  beforeEach(() => {
    localStorage.clear()
    request.mockReset()
    request.mockImplementation((method: string, path: string) =>
      path.includes('/versions/')
        ? new Promise((done, fail) => {
            answer = done
            refuse = fail
          })
        : Promise.resolve(method === 'POST' ? { id: 'a1' } : undefined),
    )
    ;(live.error as Ref<ApiError | undefined>).value = undefined
  })
  afterEach(() => {
    vi.restoreAllMocks()
    localStorage.clear()
  })

  it('held_work_waits_for_its_version_with_the_form_empty', async () => {
    for (const read of ['answered', 'refused']) {
      localStorage.clear()
      saveStaged('p1', sent)
      // You answered version 1 from another browser, so the restore waits to compare the two.
      page().value = { ...optionsPage(2), answers: [answerOf({ answers: { db: 'pg' } }, 'other')] }
      const view = mount(PageView)
      await flushPromises()
      page().value = planPage(3, [answerOf({ answers: { db: 'pg' } }, 'other')])
      await flushPromises()
      // Still that work, so nothing of it shows, and nothing can be sent or changed.
      expect(listed(view)).toEqual([])
      expect(view.get('.submit-row button.primary').attributes('disabled')).toBeDefined()
      const radios = view.findAll('.answer-form input[type=radio]').map((r) => r.element as HTMLInputElement)
      expect(radios.every((r) => r.matches(':disabled') && !r.checked)).toBe(true)
      // Until it is taken apart, storage holds it.
      expect(loadStaged('p1', 0, 'plan')).toMatchObject({ type: 'options', other: { 'q:db': 'Neither' } })
      expect(readsOf(1)).toBe(1)

      if (read === 'answered') answer({ version: 1, page_type: 'options', data: QUESTIONS })
      else refuse(new ApiError(409, 'version_gone', 'version_gone'))
      await flushPromises()
      expect(listed(view)).toEqual([read === 'answered' ? 'Other text for Database: Neither' : 'Other text: Neither'])
      expect(localStorage.getItem(KEY)).toBeNull()
      expect(view.findAll('.answer-form input[type=radio]').every((r) => !r.element.matches(':disabled'))).toBe(true)
      // Submit stays off until you have seen the change of type.
      expect(view.get('.submit-row button.primary').attributes('disabled')).toBeDefined()
      await view.get('.type-line button').trigger('click')
      expect(view.get('.submit-row button.primary').attributes('disabled')).toBeUndefined()
      view.unmount()
      request.mockClear()
    }
  })

  it('work_saved_while_its_version_is_read_leaves_no_text', async () => {
    saveStaged('p1', sent)
    page().value = planPage(2)
    const view = mount(PageView)
    await flushPromises()
    expect(readsOf(1)).toBe(1)
    // The answer it was sent as is listed before the read is done.
    page().value = planPage(2, [answerOf({ other: { db: 'Neither' } }, 'X')])
    await flushPromises()
    answer({ version: 1, page_type: 'options', data: QUESTIONS })
    await flushPromises()
    expect(listed(view)).toEqual([])
    expect(localStorage.length).toBe(0)
    view.unmount()
  })

  it('stored_work_waits_without_holding_the_form', async () => {
    const { sending: _, ...unsent } = sent
    saveStaged('p1', unsent)
    page().value = planPage(2)
    const view = mount(PageView)
    await flushPromises()
    // The form is yours at once; the record stays until its text has its name.
    expect((view.get('.answer-form input[type=radio]').element as HTMLInputElement).disabled).toBe(false)
    expect(loadStaged('p1', 0, 'plan')?.type).toBe('options')
    // A pick meanwhile takes its place, with its text kept first.
    await view.get('.answer-form input[type=radio]').setValue(true)
    await flushPromises()
    expect(loadStaged('p1', 0, 'plan')).toMatchObject({ type: 'plan', values: { 'q:db': 'pg' } })
    answer({ version: 1, page_type: 'options', data: QUESTIONS })
    await flushPromises()
    expect(listed(view)).toEqual(['Other text: Neither'])
    expect((view.get('.answer-form input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    view.unmount()
  })

  it('work_carried_past_a_type_it_never_saw_is_not_listed_too', async () => {
    const plan = fresh('plan', planData({ sections: [], ...QUESTIONS }), 2, undefined, 0)
    // Another tab drew the page as a plan and left a note there, or a pick; this one only sees it back as options.
    for (const [theirs, theirText] of [
      [setNote(plan, 'page', 'On the plan'), ['Page note: On the plan']],
      [pick(plan, 'q:db', 'pg'), []],
    ] as const) {
      localStorage.clear()
      page().value = optionsPage(1)
      const view = mount(PageView)
      await flushPromises()
      await view.get('#page-note').setValue('Mine')
      await flushPromises()
      await otherTab(theirs)
      page().value = optionsPage(3)
      await flushPromises()
      answer({ version: 2, page_type: 'plan', data: { sections: [], ...QUESTIONS } })
      await flushPromises()
      expect((view.get('#page-note').element as HTMLTextAreaElement).value).toBe('Mine')
      expect(loadStaged('p1', 0, 'options')).toMatchObject({ type: 'options', version: 3, notes: { page: 'Mine' } })
      expect(listed(view)).toEqual(theirText)
      expect(Object.values(loadEarlier('p1', 0)).flat()).toHaveLength(theirText.length)
      view.unmount()
    }
  })

  it('a_report_takes_apart_work_it_never_saw_made', async () => {
    // jsdom has no composed ranges, which the comments on a report's body read.
    Object.assign(Selection.prototype, { getComposedRanges: () => [] })
    const report = (version: number): PageWithAnswers => ({ ...optionsPage(version), page_type: 'report', data: { format: 'markdown' } as never })
    page().value = report(1)
    const view = mount(PageView)
    await flushPromises()
    // The page was a plan on version 2, in another tab.
    await otherTab(setNote(fresh('plan', planData({ sections: [], ...QUESTIONS }), 2, undefined, 0), 'page', 'On the plan'))
    page().value = report(3)
    await flushPromises()
    answer({ version: 2, page_type: 'plan', data: { sections: [], ...QUESTIONS } })
    await flushPromises()
    expect(listed(view)).toEqual(['Page note: On the plan'])
    expect(localStorage.getItem(KEY)).toBeNull()
    // So Dismiss is the end of it.
    await view.get('.kept-dismiss').trigger('click')
    page().value = report(4)
    await flushPromises()
    expect(listed(view)).toEqual([])
    view.unmount()
  })

  it('untouched_pre_fill_leaves_no_text', async () => {
    const answers = [answerOf({ answers: { db: 'pg' }, note: 'Sent before' })]
    page().value = { ...optionsPage(2), answers }
    const view = mount(PageView)
    await flushPromises()
    answer({ version: 1, page_type: 'options', data: QUESTIONS })
    await flushPromises()
    expect(view.find('.prefill-line').exists()).toBe(true)
    expect(loadStaged('p1', 0, 'options')?.notes).toEqual({ page: 'Sent before' })
    page().value = planPage(3, answers)
    await flushPromises()
    expect(listed(view)).toEqual([])
    expect(localStorage.length).toBe(0)
    view.unmount()
  })

  it('unchanged_standing_answer_leaves_no_text', async () => {
    const answers = [answerOf({ answers: { db: 'pg' }, note: 'As sent' })]
    page().value = { ...optionsPage(1), answers }
    const view = mount(PageView)
    await flushPromises()
    await view.get('button.change-answer').trigger('click')
    await flushPromises()
    expect((view.get('#page-note').element as HTMLTextAreaElement).value).toBe('As sent')
    page().value = planPage(2, answers)
    await flushPromises()
    expect(listed(view)).toEqual([])
    expect(localStorage.length).toBe(0)
    view.unmount()
  })

  it('newer_stored_work_is_left_alone_by_a_late_read', async () => {
    page().value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    // The page went on to a third version in another tab, options again, while this tab's read of the second was on its way.
    const newer = setNote(fresh('options', optionsData(QUESTIONS), 3, undefined, 0), 'page', 'Newer')
    await otherTab(newer)
    page().value = planPage(2)
    await flushPromises()
    expect(JSON.parse(localStorage.getItem(KEY) ?? 'null')).toEqual(newer)
    expect(listed(view)).toEqual([])
    expect(readsOf(3)).toBe(0)
    view.unmount()
  })

  it('submit_before_the_edits_are_moved_takes_none_out', async () => {
    keepEarlier('p1', 0, { 'd:pr': [{ version: 1, text: 'My edit' }] })
    page().value = planPage(2)
    const view = mount(PageView)
    await flushPromises()
    expect(readsOf(1)).toBe(1)
    const verdict = view.findAll('.verdict input[type=radio]')
    await view.get('.answer-form input[type=radio]').setValue(true)
    await verdict[0]!.setValue(true)
    await view.get('.submit-row button.primary').trigger('click')
    await flushPromises()
    const body = request.mock.calls.find((c) => c[0] === 'POST')?.[2] as { client_id: string }
    // Saved, and listed, before the read that names the edit is done.
    page().value = planPage(2, [{ ...answerOf({}, body.client_id), version: 2, page_type: 'plan' }])
    await flushPromises()
    answer({ version: 1, page_type: 'draft', data: { drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text: 'Agent' }] } })
    await flushPromises()
    expect(listed(view)).toEqual(['Your edit of The PR: My edit'])
    view.unmount()
  })

  it('full_storage_loses_no_typed_text', async () => {
    const note = () => (view.get('#page-note').element as HTMLTextAreaElement).value
    page().value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    await view.get('#page-note').setValue('Typed')
    await flushPromises()
    const old = localStorage.getItem(KEY)
    const full = fullForEarlier()
    // Listed from memory, while storage still has the work it came from; every read tries again.
    for (const version of [2, 3]) {
      page().value = planPage(version)
      await flushPromises()
      expect(listed(view)).toEqual(['Page note: Typed'])
      expect(localStorage.getItem(KEY)).toBe(old)
      expect(note()).toBe('')
    }
    await view.get('#page-note').setValue('On the plan')
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBe(old)
    expect(note()).toBe('On the plan')
    full.mockRestore()
    // With room again, both are stored.
    page().value = planPage(4)
    await flushPromises()
    expect(listed(view)).toEqual(['Page note: Typed'])
    expect(loadEarlier('p1', 0)).toEqual({ 't:Page note': [{ version: 1, text: 'Typed' }] })
    expect(loadStaged('p1', 0, 'plan')).toMatchObject({ type: 'plan', version: 4, notes: { page: 'On the plan' } })
    view.unmount()
  })

  it('full_storage_loses_no_earlier_edit', async () => {
    const edits = { 'd:pr': [{ version: 1, text: 'My edit' }] }
    keepEarlier('p1', 0, edits)
    const full = fullForEarlier()
    page().value = planPage(2)
    const view = mount(PageView)
    await flushPromises()
    answer({ version: 1, page_type: 'draft', data: { drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text: 'Agent' }] } })
    await flushPromises()
    expect(listed(view)).toEqual(['Your edit of The PR: My edit'])
    expect(loadEarlier('p1', 0)).toEqual(edits)
    full.mockRestore()
    page().value = planPage(3)
    await flushPromises()
    expect(listed(view)).toEqual(['Your edit of The PR: My edit'])
    expect(Object.keys(loadEarlier('p1', 0))).toEqual(['t:Your edit of The PR'])
    view.unmount()
  })

  it('pre_fill_waits_for_stored_work_to_be_named', async () => {
    const plan = planData({ sections: [], ...QUESTIONS })
    saveStaged('p1', setOther(fresh('plan', plan, 2, undefined, 0), 'q:db', 'Neither'))
    const asked: Record<string, (reply: unknown) => void> = {}
    request.mockImplementation((_: string, path: string) => new Promise((done) => (asked[path.slice(-1)] = done)))
    page().value = { ...optionsPage(3), answers: [answerOf({ answers: { db: 'pg' } })] }
    const view = mount(PageView)
    await flushPromises()
    expect(Object.keys(asked)).toEqual(['2'])
    asked['2']!({ version: 2, page_type: 'plan', data: { sections: [], ...QUESTIONS } })
    await flushPromises()
    expect(listed(view)).toEqual(['Other text for Database: Neither'])
    // Then the form starts from your last answer of its own type.
    asked['1']!({ version: 1, page_type: 'options', data: QUESTIONS })
    await flushPromises()
    expect(view.find('.prefill-line').exists()).toBe(true)
    view.unmount()
  })
})

describe('pre-fill', () => {
  const versionOne = (_method: string, path: string) =>
    Promise.resolve(path.endsWith('/versions/1') ? { version: 1, page_type: 'options', data: QUESTIONS } : undefined)

  beforeEach(() => {
    localStorage.clear()
    request.mockReset()
    ;(live.error as Ref<ApiError | undefined>).value = undefined
  })
  afterEach(() => {
    localStorage.clear()
  })

  it('untouched_prefill_gives_way_to_an_answer_from_elsewhere', async () => {
    request.mockImplementation(versionOne)
    const page = live.page as Ref<PageWithAnswers | undefined>
    const answered = { ...optionsPage(2), answers: [answerOf({ answers: { db: 'pg' } })] }
    page.value = answered
    const view = mount(PageView)
    await flushPromises()
    expect(view.find('.prefill-line').exists()).toBe(true)
    expect(loadStaged('p1', 0, 'options')?.prefilledFrom).toBe(1)

    // Version 2 is answered in another browser: its answer shows, and the pre-fill goes.
    const elsewhere = { ...answerOf({ answers: { db: 'pg' }, note: 'From elsewhere' }), id: 'a2', version: 2 }
    page.value = { ...answered, answers: [...answered.answers, elsewhere] }
    await flushPromises()
    expect(view.find('.prefill-line').exists()).toBe(false)
    expect((view.get('#page-note').element as HTMLTextAreaElement).value).toBe('From elsewhere')
    expect((view.get('fieldset.choices input[type=radio]').element as HTMLInputElement).disabled).toBe(true)
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()

    // A stored pre-fill on load is dropped the same way.
    saveStaged('p1', { ...pick(fresh('options', optionsData(QUESTIONS), 2), 'q:db', 'pg'), prefilledFrom: 1 })
    const again = mount(PageView)
    await flushPromises()
    expect(again.find('.prefill-line').exists()).toBe(false)
    expect((again.get('#page-note').element as HTMLTextAreaElement).value).toBe('From elsewhere')
    expect(localStorage.getItem(KEY)).toBeNull()
    again.unmount()
  })

  it('dropped_answer_copy_prefills_without_a_read', async () => {
    request.mockImplementation(versionOne)
    const page = live.page as Ref<PageWithAnswers | undefined>
    const answers = [answerOf({ answers: { db: 'pg' } })]
    page.value = { ...optionsPage(1), answers }
    const view = mount(PageView)
    await flushPromises()
    // Change Answer, then version 2 arrives with nothing changed: the work is just your answer.
    await view.get('button.change-answer').trigger('click')
    await flushPromises()
    page.value = { ...optionsPage(2), answers }
    await flushPromises()
    // Pre-picked from version 1's data already read with the page, not read again.
    expect(view.find('.prefill-line').exists()).toBe(true)
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    expect(request.mock.calls.some((c) => String(c[1]).endsWith('/versions/1'))).toBe(false)
    view.unmount()
  })
})

const OPTS = [
  { id: 'a', name: 'A' },
  { id: 'b', name: 'B' },
]

/** A blocks page with one input of each value shape, nested groups and unnamed content. */
const BLOCKS = {
  blocks: [
    { type: 'text', body: 'Intro' },
    { type: 'choice', id: 'pick', label: 'Pick', options: OPTS, other: true, showIf: { input: 'pick', answered: true } },
    {
      type: 'group',
      id: 'g',
      title: 'G',
      blocks: [
        { type: 'table', columns: ['A'], rows: [['x']] },
        { type: 'field', id: 'f', label: 'F' },
        {
          type: 'group',
          title: 'Inner',
          blocks: [
            { type: 'callout', id: 'warn', tone: 'warning', body: 'Careful' },
            { type: 'toggle', id: 't', label: 'T' },
          ],
        },
      ],
    },
    { type: 'multi', id: 'tags', label: 'Tags', options: OPTS },
    { type: 'number', id: 'n', label: 'N', default: 1 },
    { type: 'date', id: 'd', label: 'D', default: '2026-12-06' },
    {
      type: 'rows',
      id: 'rows',
      label: 'Rows',
      columns: ['Step'],
      rows: [
        { id: 'r1', cells: [1] },
        { id: 'r2', cells: [2] },
      ],
      choices: ['Keep', 'Drop'],
      note: true,
    },
  ],
}

describe('block staging', () => {
  beforeEach(() => localStorage.clear())
  afterEach(() => localStorage.clear())

  it('staged_inputs_survive_storage', () => {
    const data = blocksData(BLOCKS)
    let s = fresh('blocks', data, 3)
    s = setInput(s, 'i:pick', 'a')
    s = setInput(s, 'i:f', 'Some text')
    s = setInput(s, 'i:n', 2.5)
    s = setInput(s, 'i:t', false)
    s = setInput(s, 'i:tags', ['a', 'b'])
    s = setInput(s, 'i:rows', { r1: { choice: 'Keep', note: 'Fine' }, r2: { choice: 'Drop' } })
    s = clearInput(s, 'i:d')
    s = setNote(s, 'page', 'Hi')
    saveStaged('p1', s)
    const back = loadStaged('p1', 0, 'blocks')!
    expect(back).toEqual(s)
    // Each value keeps its type: a number stays a number, a cleared input stays null.
    expect(back.inputs).toEqual({
      'i:pick': 'a',
      'i:f': 'Some text',
      'i:n': 2.5,
      'i:t': false,
      'i:tags': ['a', 'b'],
      'i:rows': { r1: { choice: 'Keep', note: 'Fine' }, r2: { choice: 'Drop' } },
      'i:d': null,
    })
    // Other text lives in `other` under the input's key.
    const other = setOther(s, 'i:pick', 'Mine')
    saveStaged('p1', other)
    expect(loadStaged('p1', 0, 'blocks')).toEqual(other)

    // A value of a shape no input takes is dropped from `inputs`; the rest of the record stays.
    const strays = {
      'i:obj': { a: 1 },
      'i:mixed': ['a', 1],
      'i:row': { r1: { choice: 1 } },
      'i:extra': { r1: { choice: 'Keep', why: 'x' } },
      'i:note': { r1: { choice: 'Keep', note: null } },
    }
    localStorage.setItem(KEY, JSON.stringify({ ...s, inputs: { ...s.inputs, ...strays } }))
    expect(loadStaged('p1', 0, 'blocks')).toEqual(s)
    // `inputs` that isn't a map of values is dropped whole, the record kept.
    const withoutInputs = { ...s }
    delete withoutInputs.inputs
    for (const inputs of [['a'], 'a', 7]) {
      localStorage.setItem(KEY, JSON.stringify({ ...s, inputs }))
      expect(loadStaged('p1', 0, 'blocks'), JSON.stringify(inputs)).toEqual(withoutInputs)
    }
    // The outline is kept only when it is a list of `{key, parent}` strings.
    const withoutOutline = { ...s }
    delete withoutOutline.outline
    for (const outline of [{}, [{ key: 'i:f' }], [{ key: 'i:f', parent: 1 }], ['i:f']]) {
      localStorage.setItem(KEY, JSON.stringify({ ...s, outline }))
      expect(loadStaged('p1', 0, 'blocks'), JSON.stringify(outline)).toEqual(withoutOutline)
    }
  })

  it('block_fingerprints_and_items', () => {
    const data = blocksData(BLOCKS)
    const items = itemsOf(data)
    // Inputs by id; content by id, or by its parent's key and its index among the parent's blocks.
    expect([...items.keys()]).toEqual([
      'c:root/0',
      'i:pick',
      'c:g',
      'c:c:g/0',
      'i:f',
      'c:c:g/2',
      'c:warn',
      'i:t',
      'i:tags',
      'i:n',
      'i:d',
      'i:rows',
    ])
    // An input is its whole definition, showIf included; content is the block as shown.
    expect(items.get('i:pick')).toEqual(data.blocks[1])
    expect(items.get('c:root/0')).toEqual(data.blocks[0])
    // A group is its own fields only, never its children.
    expect(items.get('c:g')).toEqual({ type: 'group', title: 'G', folded: false })

    // The outline: every block's key and its parent group's key, in reading order.
    const s = fresh('blocks', data, 1)
    expect(s.outline).toEqual([
      { key: 'c:root/0', parent: 'root' },
      { key: 'i:pick', parent: 'root' },
      { key: 'c:g', parent: 'root' },
      { key: 'c:c:g/0', parent: 'c:g' },
      { key: 'i:f', parent: 'c:g' },
      { key: 'c:c:g/2', parent: 'c:g' },
      { key: 'c:warn', parent: 'c:c:g/2' },
      { key: 'i:t', parent: 'c:c:g/2' },
      { key: 'i:tags', parent: 'root' },
      { key: 'i:n', parent: 'root' },
      { key: 'i:d', parent: 'root' },
      { key: 'i:rows', parent: 'root' },
    ])
    // Inputs start empty: defaults are never stored.
    expect(s.inputs).toEqual({})
    expect(hasChoices(s)).toBe(false)
    expect(hasChoices(setInput(s, 'i:f', 'x'))).toBe(true)
    // Clearing an input is a choice of yours too, so it is kept.
    expect(hasChoices(clearInput(s, 'i:n'))).toBe(true)

    // An edit inside a group changes the edited block's print, not the group's.
    const prints = fingerprints(data)
    const inner = structuredClone(BLOCKS)
    ;(inner.blocks[2] as { blocks: { rows?: unknown }[] }).blocks[0]!.rows = [['y']]
    const innerPrints = fingerprints(blocksData(inner))
    expect(innerPrints['c:g']).toBe(prints['c:g'])
    expect(innerPrints['c:c:g/0']).not.toBe(prints['c:c:g/0'])
    // The group's own title does change its print, and only its print.
    const titled = structuredClone(BLOCKS)
    ;(titled.blocks[2] as { title: string }).title = 'Renamed'
    const titledPrints = fingerprints(blocksData(titled))
    expect(Object.keys(titledPrints).filter((k) => titledPrints[k] !== prints[k])).toEqual(['c:g'])
    // An input's showIf is part of its print.
    const shown = structuredClone(BLOCKS)
    ;(shown.blocks[1] as { showIf: unknown }).showIf = { input: 'pick', answered: false }
    const shownPrints = fingerprints(blocksData(shown))
    expect(Object.keys(shownPrints).filter((k) => shownPrints[k] !== prints[k])).toEqual(['i:pick'])
  })

  it('block_work_changes_the_client_id', () => {
    const data = blocksData(BLOCKS)
    const s = setInput(fresh('blocks', data, 1), 'i:n', 4)
    const mint = () => 'new-id'
    // The same work on its way: its id.
    expect(clientIdFor({ ...s, sending: 'sent-id' }, s, mint)).toBe('sent-id')
    // Work that differs only in its input values is other work.
    expect(clientIdFor({ ...s, sending: 'sent-id' }, setInput(s, 'i:n', 5), mint)).toBe('new-id')
    expect(clientIdFor({ ...s, sending: 'sent-id' }, clearInput(s, 'i:n'), mint)).toBe('new-id')
    expect(clientIdFor({ ...s, sending: 'sent-id' }, setInput(s, 'i:f', 'x'), mint)).toBe('new-id')
  })
})
