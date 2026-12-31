import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiError } from '../api'
import { answerData } from '../pages/defaults'
import type { AnswerView, PageType } from '../types'
import AnswerList from './AnswerList.vue'
import { type VersionData, type VersionReads, createVersionReads } from './versions'

const fetchVersion = vi.hoisted(() => vi.fn<(pageId: string, version: number) => Promise<unknown>>())
vi.mock('../api', async (original) => ({ ...(await original<typeof import('../api')>()), fetchVersion }))

const OPTIONS = [{ id: 'gcp', name: 'GCP' }]
const QUESTIONS = [{ id: 'host', title: 'Host', options: OPTIONS }]

/** Each type's data, an answer to it, and what its row says with names and without. */
const TYPES: Partial<Record<PageType, { data: unknown; sent: unknown; named: string; ids: string }>> = {
  options: { data: { questions: QUESTIONS }, sent: { answers: { host: 'gcp' } }, named: 'Host: GCP', ids: 'host: gcp' },
  decisions: {
    data: { asks: [{ id: 'ship', name: 'Ship It', change: 'Ship.', ifRejected: 'It waits.' }] },
    sent: { decisions: { ship: { choice: 'Reject', note: 'Later' } } },
    named: 'Ship It: Reject · Later',
    ids: 'ship: Reject · Later',
  },
  plan: {
    data: { sections: [], questions: QUESTIONS },
    sent: { verdict: 'changes', answers: { host: 'gcp' }, note: 'Slower' },
    named: 'Host: GCP\nVerdict: Request Changes\nNote: Slower',
    ids: 'host: gcp\nVerdict: Request Changes\nNote: Slower',
  },
  draft: {
    data: { drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text: 'Text.' }] },
    sent: { drafts: { pr: { verdict: 'approve', edited: true, text: 'Mine.' } } },
    named: 'The PR: Approve, edited',
    ids: 'pr: Approve, edited',
  },
  blocks: {
    data: { blocks: [{ type: 'choice', id: 'where', label: 'Where', options: OPTIONS }] },
    sent: { values: { where: 'gcp' } },
    named: 'Where: GCP',
    ids: 'where: gcp',
  },
}
const FORMS = Object.keys(TYPES) as PageType[]

const answerOf = (id: string, type: PageType, version: number, kind: AnswerView['kind'] = 'answer'): AnswerView => ({
  id,
  client_id: `c-${id}`,
  kind,
  version,
  page_type: type,
  data: kind === 'answer' ? TYPES[type]!.sent : { text: 'A message' },
  made_by_person: true,
  status: 'held',
  made_ms: version,
} as AnswerView)

const dataFor = (type: PageType) => answerData(type, TYPES[type]?.data ?? {})

function list(type: PageType, answers: AnswerView[], versions: VersionReads) {
  return mount(AnswerList, {
    props: { page: { id: 'p1', created_ms: 0 }, answers, replies: [], version: 9, type, data: dataFor(type), versions },
  })
}
const lines = (view: ReturnType<typeof list>) => view.findAll('.answer-text').map((p) => p.element.textContent)

/** Reads that give what `of` says. */
const readsOf = (of: (version: number) => VersionData | undefined, kept?: VersionData): VersionReads & { read: ReturnType<typeof vi.fn> } => ({
  peek: () => kept,
  keep: () => {},
  read: vi.fn((_page: unknown, version: number) => Promise.resolve(of(version))),
})

describe('answers from another type', () => {
  beforeEach(() => fetchVersion.mockReset())

  it('answer_is_read_as_its_own_type_for_every_pair', async () => {
    for (const made of FORMS) {
      for (const shown of [...FORMS, 'report'] as PageType[]) {
        if (made === shown) continue
        for (const kept of [true, false]) {
          const versions = readsOf(() => (kept ? { type: made, data: dataFor(made) } : undefined))
          const view = list(shown, [answerOf('a', made, 1)], versions)
          const { named, ids } = TYPES[made]!
          // Never blank, not even while its version is read.
          expect(lines(view), `${made} on ${shown}`).toEqual([ids])
          await flushPromises()
          expect(lines(view), `${made} on ${shown}`).toEqual([kept ? named : ids])
          view.unmount()
        }
      }
    }
  })

  it('answers_of_another_type_cost_one_read_a_version', async () => {
    fetchVersion.mockImplementation((_, version) =>
      version === 2
        ? Promise.reject(new ApiError(409, 'version_gone', 'version_gone'))
        : Promise.resolve({ version, page_type: version === 3 ? 'plan' : 'options', data: TYPES[version === 3 ? 'plan' : 'options']!.data }),
    )
    const asked = () => fetchVersion.mock.calls.map((c) => c[1])
    const answers = [
      answerOf('a', 'options', 1),
      answerOf('b', 'options', 1),
      answerOf('c', 'options', 2),
      answerOf('d', 'plan', 3),
      answerOf('e', 'options', 4, 'message'),
    ]
    const view = list('plan', answers, createVersionReads())
    await flushPromises()
    await view.setProps({ answers: [...answers] })
    await flushPromises()
    // Not the plan's own, nor a message's; and the one that has gone isn't asked for again.
    expect(asked()).toEqual([1, 2])
    expect(lines(view)).toEqual(['Host: GCP', 'Host: GCP', 'host: gcp', TYPES.plan!.named, 'A message'])
    // As the page becomes a report, the plan's answer needs its version too.
    await view.setProps({ type: 'report', data: undefined })
    await flushPromises()
    expect(asked()).toEqual([1, 2, 3])
    view.unmount()
  })

  it('failed_read_is_tried_again_at_the_next_read_of_the_page', async () => {
    const answers = [answerOf('a', 'options', 1)]
    fetchVersion.mockRejectedValueOnce(new ApiError(0, 'network', 'network'))
    fetchVersion.mockResolvedValue({ version: 1, page_type: 'options', data: TYPES.options!.data })
    const view = list('plan', answers, createVersionReads())
    await flushPromises()
    // By ids, and not asked again by itself.
    expect(lines(view)).toEqual(['host: gcp'])
    expect(fetchVersion).toHaveBeenCalledTimes(1)
    for (const _ of [1, 2]) {
      await view.setProps({ answers: [...answers] })
      await flushPromises()
      expect(lines(view)).toEqual(['Host: GCP'])
      expect(fetchVersion).toHaveBeenCalledTimes(2)
    }
    view.unmount()
  })

  it('version_in_hand_names_an_answer_at_once', () => {
    const versions = readsOf(() => undefined, { type: 'options', data: dataFor('options') })
    const view = list('plan', [answerOf('a', 'options', 1)], versions)
    expect(lines(view)).toEqual(['Host: GCP'])
    expect(versions.read).not.toHaveBeenCalled()
    view.unmount()
  })
})
