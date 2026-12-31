import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { createUpdateWatch, readShell } from './reload'

// When an out-of-date tab reloads by itself (reload-after-update D3 to D8).
// What each kind of work looks like on screen is checked in the browser
// (`update.spec.ts`).

const OWN = ['/assets/index-1.css', '/assets/index-1.js']
const shell = (n: number | string) => `<script src="/assets/index-${n}.js"></script><link href="/assets/index-${n}.css">`
const LIST = { path: '/' }
const PAGE = { path: '/pages/p1' }

let visibility: DocumentVisibilityState
let undo: (() => void)[] = []

beforeEach(() => {
  vi.useFakeTimers()
  sessionStorage.clear()
  visibility = 'visible'
  vi.spyOn(document, 'visibilityState', 'get').mockImplementation(() => visibility)
  vi.stubGlobal('scrollY', 0)
  // Each watch listens on the document and the window for good, so what one test adds is taken off after it.
  for (const target of [document, window]) {
    const add = target.addEventListener.bind(target) as Document['addEventListener']
    vi.spyOn(target as Document, 'addEventListener').mockImplementation((...args: Parameters<typeof add>) => {
      add(...args)
      undo.push(() => target.removeEventListener(...args))
    })
  }
})

afterEach(() => {
  for (const fn of undo) fn()
  undo = []
  document.body.replaceChildren()
  vi.useRealTimers()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

/** A tab that runs the web app `OWN`, and is served `served` (an Error is a read that fails). */
function tab(...served: (string | Error)[]) {
  const reload = vi.fn()
  const connected = ref(true)
  const sending = ref(false)
  let storage: () => Storage = () => sessionStorage
  const read = vi.fn(async () => {
    const next = served.length > 1 ? served.shift() : served[0]
    if (next instanceof Error) throw next
    return next ?? ''
  })
  const watch = createUpdateWatch({ read, own: OWN, connected, reload, storage: () => storage(), document, sending: () => sending.value })
  return {
    ...watch,
    read,
    reload,
    connected,
    sending,
    served,
    noStorage: () => {
      storage = () => {
        throw new DOMException('denied', 'SecurityError')
      }
    },
  }
}

/** The tab goes to the background. */
function hide(): void {
  visibility = 'hidden'
  document.dispatchEvent(new Event('visibilitychange'))
}

describe('noticing', () => {
  it('is_out_of_date_until_the_shell_is_its_own_again', async () => {
    const t = tab(shell(1), shell(2), '<p>Not built.</p>', shell(1))
    await t.check()
    expect(t.outOfDate.value).toBe(false)
    await t.check()
    expect(t.outOfDate.value).toBe(true)
    // A shell that names nothing says nothing, either way.
    await t.check()
    expect(t.outOfDate.value).toBe(true)
    await t.check()
    expect(t.outOfDate.value).toBe(false)
  })

  it('a_failed_shell_read_is_tried_again', async () => {
    const down = new Error('down')
    const t = tab(down, down, down, down, down, shell(2))
    await t.check()
    // After 1, 2, 4, 5 and 5 s.
    for (const [i, wait] of [1_000, 2_000, 4_000, 5_000, 5_000].entries()) {
      expect(t.outOfDate.value).toBe(false)
      await vi.advanceTimersByTimeAsync(wait - 1)
      expect(t.read).toHaveBeenCalledTimes(i + 1)
      await vi.advanceTimersByTimeAsync(1)
      expect(t.read).toHaveBeenCalledTimes(i + 2)
    }
    expect(t.outOfDate.value).toBe(true)
    // Read: nothing more is asked until the stream opens again.
    await vi.advanceTimersByTimeAsync(60_000)
    expect(t.read).toHaveBeenCalledTimes(6)
  })

  it('the_latest_check_counts', async () => {
    const answers: ((html: string) => void)[] = []
    const t = tab()
    t.read.mockImplementation(() => new Promise<string>((done) => answers.push(done)))
    const first = t.check()
    const second = t.check()
    answers[1]?.(shell(2))
    await second
    answers[0]?.(shell(1))
    await first
    expect(t.outOfDate.value).toBe(true)
    // Nor does an earlier check's retry run beside it.
    t.read.mockReset().mockRejectedValueOnce(new Error('down')).mockResolvedValue(shell(2))
    await t.check()
    await t.check()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(t.read).toHaveBeenCalledTimes(2)
  })

  it('a_reply_that_is_not_a_success_cannot_be_read', async () => {
    const fetched = vi.fn(async () => new Response(shell(2), { status: 503 }))
    vi.stubGlobal('fetch', fetched)
    await expect(readShell()).rejects.toThrow('503')
    fetched.mockResolvedValue(new Response(shell(2)))
    expect(await readShell()).toBe(shell(2))
    expect(fetched).toHaveBeenLastCalledWith('/', { cache: 'no-store' })
  })
})

describe('going to another screen', () => {
  it('reloads_an_out_of_date_tab', async () => {
    const t = tab(shell(1), shell(2))
    await t.check()
    t.onScreenChange(PAGE, LIST)
    expect(t.reload).not.toHaveBeenCalled()
    await t.check()
    // The search is in the query, a link to the page already open changes nothing, and a refused change is none.
    t.onScreenChange(PAGE, PAGE)
    t.onScreenChange(LIST, PAGE, new Error('aborted'))
    expect(t.reload).not.toHaveBeenCalled()
    t.onScreenChange(LIST, PAGE)
    expect(t.reload).toHaveBeenCalledTimes(1)
  })

  it('leaves_what_the_old_screen_held_behind', async () => {
    const t = tab(shell(2))
    await t.check()
    document.body.click()
    vi.stubGlobal('scrollY', 300)
    t.holdReload('here', () => true)
    t.onScreenChange(PAGE, LIST)
    expect(t.reload).toHaveBeenCalledTimes(1)
  })

  it('waits_for_what_outlasts_the_screen', async () => {
    const t = tab(shell(2))
    await t.check()
    const release = t.holdReload('unsent', () => true)
    t.onScreenChange(PAGE, LIST)
    release()
    t.sending.value = true
    t.onScreenChange(LIST, PAGE)
    expect(t.reload).not.toHaveBeenCalled()
    t.sending.value = false
    t.onScreenChange(PAGE, LIST)
    expect(t.reload).toHaveBeenCalledTimes(1)
  })
})

describe('in the background', () => {
  it('reloads_when_it_goes_out_of_date_there', async () => {
    const t = tab(shell(2))
    hide()
    await t.check()
    expect(t.reload).toHaveBeenCalledTimes(1)
  })

  it('reloads_when_it_goes_there_out_of_date', async () => {
    const t = tab(shell(2))
    await t.check()
    expect(t.reload).not.toHaveBeenCalled()
    hide()
    expect(t.reload).toHaveBeenCalledTimes(1)
  })

  it('waits_while_anything_is_left_in_it', async () => {
    const t = tab(shell(2))
    await t.check()
    const box = document.createElement('input')
    document.body.append(box)
    const waits = (what: string) => {
      hide()
      expect(t.reload, what).not.toHaveBeenCalled()
      visibility = 'visible'
    }
    /** Starts a screen afresh, which this one's `unsent` hold keeps from reloading. */
    const afresh = () => {
      const release = t.holdReload('unsent', () => true)
      t.onScreenChange(PAGE, LIST)
      release()
    }
    for (const type of ['input', 'change', 'click']) {
      box.dispatchEvent(new Event(type, { bubbles: true }))
      waits(type)
      afresh()
    }
    // One that its own handler stops counts too.
    box.addEventListener('click', (e) => e.stopPropagation())
    box.click()
    waits('a stopped click')
    afresh()

    const dialog = document.createElement('dialog')
    dialog.setAttribute('open', '')
    document.body.append(dialog)
    waits('an open dialog')
    dialog.remove()
    vi.stubGlobal('scrollY', 1)
    waits('a scrolled page')
    vi.stubGlobal('scrollY', 0)
    for (const kind of ['here', 'unsent'] as const) {
      const release = t.holdReload(kind, () => true)
      waits(kind)
      release()
    }
    t.sending.value = true
    waits('an answer on its way')
    t.sending.value = false

    hide()
    expect(t.reload).toHaveBeenCalledTimes(1)
  })

  it('a_tab_you_are_leaving_is_not_in_the_background', async () => {
    const t = tab(shell(2))
    await t.check()
    // As a browser tells it: the page is hidden only once it is being left.
    window.dispatchEvent(new Event('pagehide'))
    hide()
    await t.check()
    expect(t.reload).not.toHaveBeenCalled()
    // Back again, from the browser's own cache of pages.
    visibility = 'visible'
    window.dispatchEvent(new Event('pageshow'))
    hide()
    expect(t.reload).toHaveBeenCalledTimes(1)
  })

  it('is_judged_again_when_the_stream_reopens', async () => {
    const t = tab(shell(2))
    let held = true
    t.holdReload('here', () => held)
    hide()
    await t.check()
    held = false
    await vi.advanceTimersByTimeAsync(60_000)
    expect(t.reload).not.toHaveBeenCalled()
    await t.check()
    expect(t.reload).toHaveBeenCalledTimes(1)
  })
})

describe('any reload by itself', () => {
  it('no_reload_while_reconnecting', async () => {
    const t = tab(shell(2))
    await t.check()
    t.connected.value = false
    t.onScreenChange(PAGE, LIST)
    hide()
    expect(t.reload).not.toHaveBeenCalled()
    t.connected.value = true
    await t.check()
    expect(t.reload).toHaveBeenCalledTimes(1)
  })

  it('reloads_once_for_the_same_web_app', async () => {
    const t = tab(shell(2))
    await t.check()
    t.onScreenChange(PAGE, LIST)
    expect(t.reload).toHaveBeenCalledTimes(1)
    // The tab as it is after that reload, still not what is served.
    const again = tab(shell(2), shell(3), shell(2))
    await again.check()
    again.onScreenChange(LIST, PAGE)
    hide()
    expect(again.reload).not.toHaveBeenCalled()
    expect(again.outOfDate.value).toBe(true)
    // Another web app is another reload, and so is going back to the last but one.
    await again.check()
    expect(again.reload).toHaveBeenCalledTimes(1)
    await again.check()
    expect(again.reload).toHaveBeenCalledTimes(2)
  })

  it('a_reload_you_press_starts_the_count_again', async () => {
    const t = tab(shell(2))
    await t.check()
    t.onScreenChange(PAGE, LIST)
    expect(t.reload).toHaveBeenCalledTimes(1)
    // The web app it was loaded with is served again: you reload into it, and it is what the tab runs.
    const back = tab(shell(1), shell(2))
    await back.check()
    expect(back.outOfDate.value).toBe(false)
    await back.check()
    back.onScreenChange(LIST, PAGE)
    expect(back.reload).toHaveBeenCalledTimes(1)
  })

  it('says_it_is_reloading_before_it_does', async () => {
    const t = tab(shell(2))
    await t.check()
    t.reload.mockImplementation(() => expect(t.reloading.value).toBe(true))
    t.holdReload('unsent', () => false)
    expect(t.reloading.value).toBe(false)
    t.onScreenChange(PAGE, LIST)
    expect(t.reload).toHaveBeenCalledTimes(1)
  })

  it('a_reload_you_press_drops_the_record_without_a_check', async () => {
    const t = tab(shell(2))
    await t.check()
    t.onScreenChange(PAGE, LIST)
    expect(sessionStorage.getItem('ao-reloaded-for')).not.toBeNull()
    t.reloadNow()
    expect(t.reload).toHaveBeenCalledTimes(2)
    expect(sessionStorage.getItem('ao-reloaded-for')).toBeNull()
  })

  it('a_stopped_reload_leaves_only_its_own_screen_undrawn', async () => {
    const t = tab(shell(2))
    await t.check()
    t.onScreenChange(PAGE, LIST)
    expect(t.reloading.value).toBe(true)
    // You stopped it, and go on: it isn't tried again for this web app.
    t.onScreenChange(LIST, PAGE)
    expect(t.reload).toHaveBeenCalledTimes(1)
    expect(t.reloading.value).toBe(false)
  })

  it('no_reload_without_session_storage', async () => {
    const t = tab(shell(2))
    await t.check()
    t.noStorage()
    t.onScreenChange(PAGE, LIST)
    expect(t.reload).not.toHaveBeenCalled()
    // Your own press needs none, nor waits for anything.
    t.connected.value = false
    t.sending.value = true
    t.reloadNow()
    expect(t.reload).toHaveBeenCalledTimes(1)
  })
})

describe('the warning', () => {
  it('shows_for_what_was_typed_or_sent_and_not_for_a_click', () => {
    const t = tab(shell(2))
    const box = document.createElement('input')
    document.body.append(box)
    box.click()
    t.holdReload('unsent', () => true)
    expect(t.atRisk.value).toBe(false)
    t.sending.value = true
    expect(t.atRisk.value).toBe(true)
    t.sending.value = false
    expect(t.atRisk.value).toBe(false)
    for (const type of ['input', 'change']) {
      box.dispatchEvent(new Event(type, { bubbles: true }))
      expect(t.atRisk.value, type).toBe(true)
      t.onScreenChange(PAGE, PAGE)
      expect(t.atRisk.value, `${type}, then a search`).toBe(true)
      t.onScreenChange(PAGE, LIST)
      expect(t.atRisk.value, `${type}, then another screen`).toBe(false)
    }
  })
})
