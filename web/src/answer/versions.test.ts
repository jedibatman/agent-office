import { afterEach, describe, expect, it, vi } from 'vitest'
import { ApiError } from '../api'
import { optionsData } from '../pages/defaults'
import type { PageType } from '../types'
import { createVersionReads } from './versions'

type Reply = { version: number; page_type: PageType; data: unknown }
const fetchVersion = vi.hoisted(() => vi.fn<(pageId: string, version: number) => Promise<Reply>>())
vi.mock('../api', async (original) => ({ ...(await original<typeof import('../api')>()), fetchVersion }))

const PAGE = { id: 'p1', created_ms: 7 }
const RAW = { questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'PG' }] }] }
const reply = (version: number, page_type: PageType = 'options', data: unknown = RAW): Reply => ({ version, page_type, data })

describe('earlier versions', () => {
  afterEach(() => fetchVersion.mockReset())

  it('read_gives_the_data_with_its_own_type', async () => {
    fetchVersion.mockResolvedValue(reply(1))
    const reads = createVersionReads()
    expect(reads.peek(PAGE, 1)).toBeUndefined()
    const got = await reads.read(PAGE, 1)
    expect(got?.type).toBe('options')
    expect(got?.data).toMatchObject({ questions: [{ id: 'db', title: 'Database' }] })
    expect(reads.peek(PAGE, 1)).toBe(got)
    // Kept, so the service is asked once.
    expect(await reads.read(PAGE, 1)).toBe(got)
    expect(fetchVersion.mock.calls).toEqual([['p1', 1]])
  })

  it('a_version_you_cannot_answer_has_a_type_and_no_data', async () => {
    fetchVersion.mockResolvedValue(reply(1, 'report', { format: 'markdown' }))
    expect(await createVersionReads().read(PAGE, 1)).toEqual({ type: 'report', data: undefined })
  })

  it('a_version_in_hand_is_not_read', async () => {
    const reads = createVersionReads()
    reads.keep(PAGE, 2, 'options', optionsData(RAW))
    expect(reads.peek(PAGE, 2)).toMatchObject({ type: 'options', data: { questions: [{ id: 'db' }] } })
    expect((await reads.read(PAGE, 2))?.type).toBe('options')
    expect(fetchVersion).not.toHaveBeenCalled()
  })

  it('two_reads_at_once_ask_once', async () => {
    let answer = (_: Reply) => {}
    fetchVersion.mockReturnValue(new Promise((done) => (answer = done)))
    const reads = createVersionReads()
    const both = [reads.read(PAGE, 1), reads.read(PAGE, 1)]
    answer(reply(1))
    const [one, two] = await Promise.all(both)
    expect(one).toBe(two)
    expect(fetchVersion).toHaveBeenCalledTimes(1)
  })

  it('a_failed_read_is_tried_again', async () => {
    fetchVersion.mockRejectedValueOnce(new ApiError(0, 'network', 'network'))
    const reads = createVersionReads()
    expect(await reads.read(PAGE, 1)).toBeUndefined()
    expect(reads.peek(PAGE, 1)).toBeUndefined()
    fetchVersion.mockResolvedValue(reply(1))
    expect((await reads.read(PAGE, 1))?.type).toBe('options')
    expect(fetchVersion).toHaveBeenCalledTimes(2)
  })

  it('a_version_that_has_gone_is_asked_for_once', async () => {
    fetchVersion.mockRejectedValue(new ApiError(409, 'version_gone', 'version_gone'))
    const reads = createVersionReads()
    expect(await reads.read(PAGE, 1)).toBeUndefined()
    expect(await reads.read(PAGE, 1)).toBeUndefined()
    expect(reads.peek(PAGE, 1)).toBeUndefined()
    expect(fetchVersion).toHaveBeenCalledTimes(1)
  })

  it('a_page_published_again_under_the_id_has_its_own_versions', async () => {
    const reads = createVersionReads()
    reads.keep(PAGE, 1, 'options', optionsData(RAW))
    expect(reads.peek({ ...PAGE, created_ms: 8 }, 1)).toBeUndefined()
    expect(reads.peek({ ...PAGE, id: 'p2' }, 1)).toBeUndefined()
    expect(reads.peek(PAGE, 2)).toBeUndefined()
  })
})
