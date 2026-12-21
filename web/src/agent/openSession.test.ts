import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { ApiError, openSession } from '../api'
import { useOpenSession } from './openSession'

vi.mock('../api', async (original) => ({ ...(await original<typeof import('../api')>()), openSession: vi.fn() }))

const sent = vi.mocked(openSession)

describe('open session', () => {
  beforeEach(() => {
    sent.mockReset()
  })
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('ignores_a_second_press_while_opening', async () => {
    let done!: () => void
    sent.mockReturnValueOnce(new Promise((resolve) => (done = () => resolve({ opened: true }))))
    const problem = ref('')
    const { opening, open } = useOpenSession(() => 'p1', problem)

    const first = open()
    expect(opening.value).toBe(true)
    await open()
    expect(sent.mock.calls).toEqual([['p1']])

    done()
    await first
    expect(opening.value).toBe(false)
    expect(problem.value).toBe('')

    // Once the reply is in, a press opens again.
    sent.mockResolvedValueOnce({ opened: true })
    await open()
    expect(sent).toHaveBeenCalledTimes(2)
  })

  it('says_not_opened_with_the_code', async () => {
    const problem = ref('')
    const { opening, open } = useOpenSession(() => 'p1', problem)

    sent.mockRejectedValueOnce(new ApiError(500, 'open_failed', 'the launcher failed'))
    await open()
    expect(problem.value).toBe('Not opened (open_failed)')
    expect(opening.value).toBe(false)

    // Anything without a code of its own reads as the network.
    sent.mockRejectedValueOnce(new TypeError('odd'))
    await open()
    expect(problem.value).toBe('Not opened (network)')
  })

  it('clears_the_problem_on_the_next_press', async () => {
    // Pin and open share a row's line, so the message may be the pin's.
    const problem = ref('Not pinned (network)')
    let done!: () => void
    sent.mockReturnValueOnce(new Promise((resolve) => (done = () => resolve({ opened: true }))))
    const { open } = useOpenSession(() => 'p1', problem)

    const press = open()
    expect(problem.value).toBe('')
    done()
    await press
    expect(problem.value).toBe('')
  })
})
