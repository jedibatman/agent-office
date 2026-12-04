// Toasts for pages that start waiting on you, without moving anything: the
// queue only decides which toasts show; what shows them is the caller's.
//
// The tab's first listing read is the baseline: pages already waiting then
// never toast. After that, a page toasts when it enters `waiting`, unless it
// is the page the tab shows. A toast hides after `TOAST_MS`, its countdown
// paused while the pointer or focus is on it, and goes as soon as its page
// stops waiting or the tab opens it. At most `MAX_TOASTS` show; a newer one
// replaces the oldest.
//
// Nothing an agent does takes away a toast the pointer or focus is on, so
// focus never drops to the page because of it: a held toast whose page
// stops waiting goes once nothing holds it, and a newer toast replaces the
// oldest one not held. With every other toast held, the newer one shows
// anyway, over the cap, until a hold ends.

import type { PageSummary } from '../types'

export const TOAST_MS = 10_000
export const MAX_TOASTS = 3

export interface Toast {
  /** The page's id. */
  id: string
  title: string
}

/** The clock and timers the queue runs on (the browser's, or a test's). */
export interface ToastTimers {
  now(): number
  setTimeout(fn: () => void, ms: number): unknown
  clearTimeout(handle: unknown): void
}

/** The browser's clock and timers. */
export const browserTimers: ToastTimers = {
  now: () => Date.now(),
  setTimeout: (fn, ms) => window.setTimeout(fn, ms),
  clearTimeout: (handle) => window.clearTimeout(handle as number),
}

interface Entry extends Toast {
  /** Countdown time left, as of `since` when running. */
  left: number
  since: number
  /** How many of pointer and focus hold it. */
  holds: number
  /** Its page stopped waiting while it was held: it goes when the hold ends. */
  leaving: boolean
  timer: unknown
}

export class ToastQueue {
  private entries: Entry[] = []
  private waiting: Set<string> | undefined

  /** `onChange` hears the toasts, oldest first, each time they change. */
  constructor(
    private readonly timers: ToastTimers,
    private readonly onChange: (toasts: readonly Toast[]) => void,
  ) {}

  /** The toasts showing, oldest first. */
  get toasts(): readonly Toast[] {
    return this.entries.map(({ id, title }) => ({ id, title }))
  }

  /**
   * Takes a listing read (or a change of the page the tab shows). The first
   * call only sets the baseline. Pages entering `waiting` together toast
   * oldest first by `updated_ms`, then id, so the newest stay under the cap.
   */
  onListing(waiting: readonly string[], pages: readonly PageSummary[], openPageId: string | null): void {
    const previous = this.waiting
    const now = new Set(waiting)
    this.waiting = now
    let changed = false
    for (const e of [...this.entries]) {
      // The tab opening the page is the person's own move: it goes at once.
      if (e.id === openPageId || (!now.has(e.id) && e.holds === 0)) changed = this.remove(e.id) || changed
      else e.leaving = !now.has(e.id)
    }
    if (previous) {
      const entering = pages
        .filter((p) => now.has(p.id) && !previous.has(p.id) && p.id !== openPageId && !this.find(p.id))
        .sort((a, b) => a.updated_ms - b.updated_ms || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
      for (const p of entering) {
        this.add(p.id, p.title)
        changed = true
      }
    }
    if (changed) this.emit()
  }

  /** Holds a toast's countdown (the pointer or focus is on it). */
  pause(id: string): void {
    const e = this.find(id)
    if (!e) return
    e.holds += 1
    if (e.holds > 1) return
    this.timers.clearTimeout(e.timer)
    e.left -= this.timers.now() - e.since
  }

  /**
   * Lets go of one hold. Once nothing holds it, it goes if its page stopped
   * waiting meanwhile, else its countdown runs again; toasts over the cap go.
   */
  resume(id: string): void {
    const e = this.find(id)
    if (!e || e.holds === 0) return
    e.holds -= 1
    if (e.holds > 0) return
    if (e.leaving) this.remove(id)
    else this.run(e)
    const trimmed = this.trim()
    if (e.leaving || trimmed) this.emit()
  }

  /** Hides a toast now. */
  dismiss(id: string): void {
    if (this.remove(id)) this.emit()
  }

  private add(id: string, title: string): void {
    const e: Entry = { id, title, left: TOAST_MS, since: 0, holds: 0, leaving: false, timer: undefined }
    this.entries.push(e)
    this.run(e)
    this.trim(e)
  }

  /**
   * Over the cap, takes away the oldest toasts not held, never `keep` (the
   * one just added). Whether any went.
   */
  private trim(keep?: Entry): boolean {
    let any = false
    while (this.entries.length > MAX_TOASTS) {
      const oldest = this.entries.find((x) => x.holds === 0 && x !== keep)
      if (!oldest) break
      this.remove(oldest.id)
      any = true
    }
    return any
  }

  private run(e: Entry): void {
    e.since = this.timers.now()
    e.timer = this.timers.setTimeout(() => this.dismiss(e.id), Math.max(0, e.left))
  }

  private find(id: string): Entry | undefined {
    return this.entries.find((e) => e.id === id)
  }

  /** Takes a toast away with its timer; whether there was one. */
  private remove(id: string): boolean {
    const i = this.entries.findIndex((e) => e.id === id)
    if (i < 0) return false
    const [e] = this.entries.splice(i, 1)
    if (e) this.timers.clearTimeout(e.timer)
    return true
  }

  private emit(): void {
    this.onChange(this.toasts)
  }
}
