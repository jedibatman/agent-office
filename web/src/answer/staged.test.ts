import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Ref } from 'vue'
import { ApiError } from '../api'
import { optionsData } from '../pages/defaults'
import { pick, setNote } from '../pages/stage'
import type { AnswerView, PageWithAnswers } from '../types'
import PageView from '../views/PageView.vue'
import { clearStaged, clientIdFor, fresh, loadStaged, saveStaged } from './staged'

// PageView over a page the test sets by hand, and an API the test answers.
const live = vi.hoisted(() => ({ page: undefined as unknown, error: undefined as unknown, newest: undefined as unknown }))
const request = vi.hoisted(() => vi.fn())

vi.mock('../live', async () => {
  const { ref } = await import('vue')
  live.page = ref()
  live.error = ref()
  live.newest = ref(0)
  return {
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
    owner: { label: 'alpha', turn: 'idle', last_hook_ms: null, run_open: false },
    boot: 'b',
    seq: 1,
    answers: [],
  }
}

const KEY = 'ao:staged:p1'

/** A person-made answer to version 1, held, submitted with `clientId`. */
function answerOf(data: unknown, clientId = 'c1'): AnswerView {
  return {
    id: 'a1',
    client_id: clientId,
    page: 'p1',
    version: 1,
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
    const s = setNote(pick(fresh(data, 4), 'q:db', 'pg'), 'page', 'Hi')
    saveStaged('p1', s)
    expect(JSON.parse(localStorage.getItem(KEY) ?? 'null')).toEqual(s)
    expect(loadStaged('p1', 0)).toEqual(s)
    expect(loadStaged('p2', 0)).toBeUndefined()
    clearStaged('p1')
    expect(localStorage.getItem(KEY)).toBeNull()
    // Anything unreadable counts as nothing saved.
    localStorage.setItem(KEY, '{not json')
    expect(loadStaged('p1', 0)).toBeUndefined()
    localStorage.setItem(KEY, JSON.stringify({ ...s, values: { 'q:db': 7 } }))
    expect(loadStaged('p1', 0)).toBeUndefined()
    localStorage.setItem(KEY, JSON.stringify({ ...s, drafts: { 'd:x': { text: 'a' } } }))
    expect(loadStaged('p1', 0)).toBeUndefined()
  })

  it('read_staged_keeps_prefilled_from', () => {
    const s = pick(fresh(optionsData(QUESTIONS), 2), 'q:db', 'pg')
    saveStaged('p1', { ...s, prefilledFrom: 1 })
    expect(loadStaged('p1', 0)).toEqual({ ...s, prefilledFrom: 1 })
    // Only a number counts; a record without one loads as before.
    localStorage.setItem(KEY, JSON.stringify({ ...s, prefilledFrom: 'one' }))
    expect(loadStaged('p1', 0)).toEqual(s)
    saveStaged('p1', s)
    expect(loadStaged('p1', 0)).toEqual(s)
  })

  it('staged_record_from_other_creation_is_not_restored', async () => {
    const data = optionsData(QUESTIONS)
    // Staged on a page created at 100, which was deleted; the id was published again at 200.
    const old = pick(fresh(data, 3, undefined, 100), 'q:db', 'pg')
    expect(old.created).toBe(100)
    saveStaged('p1', old)
    expect(loadStaged('p1', 100)).toEqual(old)
    expect(loadStaged('p1', 200)).toBeUndefined()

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
    const old = pick(fresh(data, 1), 'q:db', 'pg')
    expect(old.created).toBeUndefined()
    saveStaged('p1', old)
    expect(loadStaged('p1', 200)).toEqual(old)

    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1, {}, 200)
    const view = mount(PageView)
    await flushPromises()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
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
    expect(loadStaged('p1', 100)?.values).toEqual({ 'q:db': 'pg' })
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
    expect(loadStaged('p1', 200)).toMatchObject({ version: 3, created: 200, values: { 'q:db': 'pg' } })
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
      expect(loadStaged('p1', 0)?.values).toEqual({ 'q:db': 'pg' })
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
    const work = pick(fresh(data, 1), 'q:db', 'pg')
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
    expect(loadStaged('p1', 0)?.sending).toBe(sent.client_id)
    // Refused: the id is let go, so the next Submit is a new answer.
    reply(Promise.reject(new ApiError(422, 'invalid_data', 'no')))
    await flushPromises()
    expect(loadStaged('p1', 0)?.sending).toBeUndefined()
    expect(loadStaged('p1', 0)?.values).toEqual({ 'q:db': 'pg' })
    view.unmount()
  })

  it('other_tab_pending_shows_through_storage', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const radioInput = () => view.get('input[type=radio]').element as HTMLInputElement
    const submit = () => view.get('button.primary').element as HTMLButtonElement
    const choices = () => view.get('fieldset.choices').element as HTMLFieldSetElement
    const elsewhere = () => view.find('.outbox-state.elsewhere').exists()
    expect(submit().disabled).toBe(false)

    // Another tab presses Submit: this one shows what it sends and says so, but stays usable.
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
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
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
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
    const choices = () => view.get('fieldset.choices').element as HTMLFieldSetElement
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
    saveStaged('p1', { ...setNote(fresh(optionsData(QUESTIONS), 1, undefined, 200), 'page', 'New page') })
    reply({ id: 'ans-1' })
    await flushPromises()
    // The answer was the old page's: nothing of it shows or locks here, and the new page's record stays.
    expect(radioInput().checked).toBe(false)
    expect(choices().disabled).toBe(false)
    expect(loadStaged('p1', 200)?.notes).toEqual({ page: 'New page' })
    // Nor does it say anything about an answer here.
    expect(view.find('[role=status]').exists()).toBe(false)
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
    expect(view.find('[role=status]').exists()).toBe(false)
    expect(view.find('[role=alert]').exists()).toBe(false)
    view.unmount()
  })

  it('stored_copy_of_listed_answer_is_cleared_on_load', async () => {
    // Saved without `sending` (changed back to the answer in a tab that then closed, say).
    saveStaged('p1', pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg'))
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = { ...optionsPage(1), answers: [answerOf({ answers: { db: 'pg' } })] }
    const view = mount(PageView)
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    // Your answer, read-only.
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    expect((view.get('fieldset.choices').element as HTMLFieldSetElement).disabled).toBe(true)
    view.unmount()
  })

  it('sent_copy_is_kept_while_only_an_older_send_is_listed', async () => {
    // The same picks went again under a new id after the first answer was set aside.
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
    saveStaged('p1', { ...work, sending: 'NEW' })
    const page = live.page as Ref<PageWithAnswers | undefined>
    const older = { ...answerOf({ answers: { db: 'pg' } }, 'OLD'), status: 'set_aside' as const }
    page.value = { ...optionsPage(1), answers: [older] }
    const view = mount(PageView)
    await flushPromises()
    expect(loadStaged('p1', 0)?.sending).toBe('NEW')
    // A later read listing only the older send leaves it too.
    page.value = { ...optionsPage(1), answers: [{ ...older }] }
    await flushPromises()
    expect(loadStaged('p1', 0)?.sending).toBe('NEW')
    view.unmount()
  })

  it('sent_copy_equal_to_your_answer_from_elsewhere_is_cleared', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    expect(view.find('.outbox-state.elsewhere').exists()).toBe(true)
    // The same picks arrive as your answer under another id (another browser, say): the copy is just your answer.
    page.value = { ...optionsPage(1), answers: [answerOf({ answers: { db: 'pg' } }, 'ELSEWHERE')] }
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    expect(view.find('.outbox-state.elsewhere').exists()).toBe(false)
    expect((view.get('fieldset.choices').element as HTMLFieldSetElement).disabled).toBe(true)
    view.unmount()
  })

  it('edit_during_other_tab_note_survives_its_save', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    expect(view.find('.outbox-state.elsewhere').exists()).toBe(true)
    // You type a note: that is new work, not what the other tab sent.
    await view.get('#page-note').setValue('Mine')
    await flushPromises()
    expect(view.find('.outbox-state.elsewhere').exists()).toBe(false)
    // The other tab's answer is saved and it clears storage: your note stays, here and in storage.
    await otherTab(null)
    expect((view.get('#page-note').element as HTMLTextAreaElement).value).toBe('Mine')
    expect(loadStaged('p1', 0)?.notes).toEqual({ page: 'Mine' })
    // That kept your edit once; a later clear made by hand in another tab stands.
    await otherTab(null)
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()
  })

  it('clear_in_other_tab_is_not_undone', async () => {
    saveStaged('p1', pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg'))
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
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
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
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
    saveStaged('p1', { ...work, sending: 'OLD' })
    const page = live.page as Ref<PageWithAnswers | undefined>
    const setAside = { ...answerOf({ answers: { db: 'pg' } }, 'OLD'), status: 'set_aside' as const }
    page.value = { ...optionsPage(1), answers: [setAside] }
    const view = mount(PageView)
    await flushPromises()
    // Its id is used up: nothing staged, and the form shows that answer, open.
    expect(localStorage.getItem(KEY)).toBeNull()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    expect((view.get('fieldset.choices').element as HTMLFieldSetElement).disabled).toBe(false)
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
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    await otherTab(null)
    const setAside = { ...answerOf({ answers: { db: 'pg' } }, 'FROM-TAB-A'), status: 'set_aside' as const }
    page.value = { ...optionsPage(1), answers: [setAside] }
    await flushPromises()
    expect((view.get('input[type=radio]').element as HTMLInputElement).checked).toBe(true)
    expect((view.get('fieldset.choices').element as HTMLFieldSetElement).disabled).toBe(false)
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
    const work = pick(fresh(optionsData(QUESTIONS), 1), 'q:db', 'pg')
    await otherTab({ ...work, sending: 'FROM-TAB-A' })
    // The other tab's answer is saved, and it stages new work before this tab's next read.
    await otherTab(setNote(work, 'page', 'Next'))
    page.value = { ...optionsPage(1), answers: [answerOf({ answers: { db: 'pg' } }, 'FROM-TAB-A')] }
    await flushPromises()
    // This tab shows the answer; the other tab's new work stays in storage.
    expect((view.get('fieldset.choices').element as HTMLFieldSetElement).disabled).toBe(true)
    expect(loadStaged('p1', 0)?.notes).toEqual({ page: 'Next' })
    view.unmount()
  })

  it('late_reply_keeps_change_answer', async () => {
    const page = live.page as Ref<PageWithAnswers | undefined>
    page.value = optionsPage(1)
    const view = mount(PageView)
    await flushPromises()
    const choices = () => view.get('fieldset.choices').element as HTMLFieldSetElement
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

describe('pre-fill', () => {
  const versionOne = (_method: string, path: string) =>
    Promise.resolve(path.endsWith('/versions/1') ? { version: 1, data: QUESTIONS } : undefined)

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
    expect(loadStaged('p1', 0)?.prefilledFrom).toBe(1)

    // Version 2 is answered in another browser: its answer shows, and the pre-fill goes.
    const elsewhere = { ...answerOf({ answers: { db: 'pg' }, note: 'From elsewhere' }), id: 'a2', version: 2 }
    page.value = { ...answered, answers: [...answered.answers, elsewhere] }
    await flushPromises()
    expect(view.find('.prefill-line').exists()).toBe(false)
    expect((view.get('#page-note').element as HTMLTextAreaElement).value).toBe('From elsewhere')
    expect((view.get('fieldset.choices').element as HTMLFieldSetElement).disabled).toBe(true)
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()

    // A stored pre-fill on load is dropped the same way.
    saveStaged('p1', { ...pick(fresh(optionsData(QUESTIONS), 2), 'q:db', 'pg'), prefilledFrom: 1 })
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
