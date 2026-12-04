import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Ref } from 'vue'
import { ApiError } from '../api'
import { optionsData } from '../pages/defaults'
import { pick, setNote } from '../pages/stage'
import type { PageWithAnswers } from '../types'
import PageView from '../views/PageView.vue'
import { clearStaged, fresh, loadStaged, saveStaged } from './staged'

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
vi.mock('vue-router', () => ({ useRoute: () => ({ params: { id: 'p1' } }) }))
vi.mock('../api', async (importOriginal) => ({ ...(await importOriginal<typeof import('../api')>()), api: request }))

const QUESTIONS = { questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'PG' }] }] }

function optionsPage(version: number, state: Record<string, unknown> = {}): PageWithAnswers {
  return {
    id: 'p1',
    page_type: 'options',
    title: 'Pick',
    session: 's',
    version,
    data: QUESTIONS,
    state,
    revision: 1,
    created_ms: 0,
    unattended_requested_version: null,
    confirmed_version: null,
    boot: 'b',
    seq: 1,
    answers: [],
  }
}

const KEY = 'ao:staged:p1'

describe('kept staged work', () => {
  beforeEach(() => {
    localStorage.clear()
    request.mockReset()
  })
  afterEach(() => {
    localStorage.clear()
  })

  it('saves_and_restores_by_page', () => {
    const data = optionsData(QUESTIONS)
    const s = setNote(pick(fresh(data, 4), 'q:db', 'pg'), 'page', 'Hi')
    saveStaged('p1', s)
    expect(JSON.parse(localStorage.getItem(KEY) ?? 'null')).toEqual(s)
    expect(loadStaged('p1')).toEqual(s)
    expect(loadStaged('p2')).toBeUndefined()
    clearStaged('p1')
    expect(localStorage.getItem(KEY)).toBeNull()
    // Anything unreadable counts as nothing saved.
    localStorage.setItem(KEY, '{not json')
    expect(loadStaged('p1')).toBeUndefined()
    localStorage.setItem(KEY, JSON.stringify({ ...s, values: { 'q:db': 7 } }))
    expect(loadStaged('p1')).toBeUndefined()
    localStorage.setItem(KEY, JSON.stringify({ ...s, drafts: { 'd:x': { text: 'a' } } }))
    expect(loadStaged('p1')).toBeUndefined()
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
      expect(loadStaged('p1')?.values).toEqual({ 'q:db': 'pg' })
    }

    // Accepted: gone from storage.
    await stagePick()
    request.mockResolvedValueOnce({ id: 'ans-1' })
    await view.get('button.primary').trigger('click')
    await flushPromises()
    expect(request).toHaveBeenCalledWith('POST', '/api/pages/p1/answers', expect.objectContaining({ kind: 'answer', version: 1 }))
    expect(localStorage.getItem(KEY)).toBeNull()

    // Closed by the agent.
    await stagePick()
    page.value = optionsPage(1, { closed: true })
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()

    // Gone from the service.
    page.value = optionsPage(2)
    await flushPromises()
    await stagePick()
    error.value = new ApiError(404, 'not_found', 'not_found')
    page.value = undefined
    await flushPromises()
    expect(localStorage.getItem(KEY)).toBeNull()
    view.unmount()
  })
})
