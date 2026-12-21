import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick, ref } from 'vue'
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
    vi.unstubAllGlobals()
  })

  it('ignores_a_second_press_while_opening', async () => {
    let done!: () => void
    sent.mockReturnValueOnce(new Promise((resolve) => (done = () => resolve({ opened: true }))))
    const problem = ref('')
    const { opening, open } = useOpenSession(() => 'p1', () => 'Open', problem)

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
    const { opening, open } = useOpenSession(() => 'p1', () => 'Open', problem)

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
    const { open } = useOpenSession(() => 'p1', () => 'Open', problem)

    const press = open()
    expect(problem.value).toBe('')
    done()
    await press
    expect(problem.value).toBe('')
  })

  it('keeps_a_withdrawn_control_until_focus_leaves', async () => {
    const button = {} as HTMLElement
    const active = { activeElement: button as unknown }
    vi.stubGlobal('document', active)
    const event = { currentTarget: button } as unknown as FocusEvent
    const live = ref<string | null>('Open')
    const { label, withdrawn, onFocus, onBlur, open } = useOpenSession(() => 'p1', () => live.value, ref(''))

    // Without focus the control goes as soon as there is nothing to open.
    live.value = null
    await nextTick()
    expect(label.value).toBe(null)

    live.value = 'Open'
    onFocus()
    live.value = null
    await nextTick()
    expect(label.value).toBe('Open')
    expect(withdrawn.value).toBe(true)
    await open()
    expect(sent).not.toHaveBeenCalled()

    // The app coming forward blurs the window, not the button: it stays the document's focus.
    onBlur(event)
    await nextTick()
    expect(label.value).toBe('Open')

    active.activeElement = null
    onBlur(event)
    await nextTick()
    expect(label.value).toBe(null)
  })
})
