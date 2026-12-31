// A tab that runs a web app the service no longer serves (reload-after-update).
//
// Each time the event stream opens, the tab reads the app shell and compares
// the scripts and style sheets it names with its own (D1). When they differ
// the tab is out of date: it says so (`UpdateBar.vue`), and reloads by itself
// only where nothing of yours can be lost by it:
//
// - on going to another screen, which already drops what the old one held
//   (D3), so only what outlasts a screen holds it: `unsent`;
// - in the background, when the tab holds nothing at all (D4): no input,
//   change or click since the screen was opened, whatever it was on, no open
//   dialog, no scroll, and neither kind of hold.
//
// It does so once for each web app (D6), and only while the stream is up
// (D7). It is judged when one of those moments comes, not continuously (D8):
// where a hold ends in between, the bar stays, for you to press.

import { type Ref, computed, ref } from 'vue'
import { hasItems } from '../answer/outbox'
import { connected } from '../live'
import { assetsIn, differs, ownAssets } from './build'

/** Where the tab keeps which web app it last reloaded for. */
const RELOADED_FOR = 'ao-reloaded-for'
const FIRST_RETRY_MS = 1_000
const LONGEST_RETRY_MS = 5_000

export interface UpdateDeps {
  /** Reads the app shell; rejects when it can't be read. */
  read: () => Promise<string>
  /** The scripts and style sheets this tab was loaded with. */
  own: string[]
  /** The event stream is up. */
  connected: Ref<boolean>
  reload: () => void
  /** The tab's session storage; throws when there is none. */
  storage: () => Storage
  document: Document
  /** Something sent isn't stored yet, or was refused. */
  sending: () => boolean
}

/** Reads the app shell the service serves now. */
export async function readShell(): Promise<string> {
  const res = await fetch('/', { cache: 'no-store' })
  if (!res.ok) throw new Error(`the app shell: HTTP ${res.status}`)
  return res.text()
}

/** Watches for a newer web app over `deps` (the real ones, or a test's). */
export function createUpdateWatch(deps: UpdateDeps) {
  const outOfDate = ref(false)
  /** Something was typed, or picked in the form, since the screen was opened. */
  const typed = ref(false)
  /** Or anything was clicked. */
  let touched = false
  /** A reload may lose something you typed or sent: the update bar warns of it. */
  const atRisk = computed(() => typed.value || deps.sending())
  const holds = { unsent: new Set<() => boolean>(), here: new Set<() => boolean>() }
  const held = (kind: keyof typeof holds) => [...holds[kind]].some((fn) => fn())
  /** The assets of the web app served now, once a check has read them. */
  let served: string[] = []
  /** Counts the checks: only the latest one's reads and retries matter. */
  let latest = 0
  let retry: ReturnType<typeof setTimeout> | undefined
  /** The tab is reloading by itself: until it has, nothing more is drawn with this web app. */
  const reloading = ref(false)
  /** You are leaving Agent Office: a browser then says the page is hidden, as it does of a tab in the background. */
  let leaving = false

  /** Reads the shell now, and again after a failed read, until it is read or another check starts. */
  function check(): Promise<void> {
    clearTimeout(retry)
    return attempt(++latest, FIRST_RETRY_MS)
  }

  async function attempt(id: number, wait: number): Promise<void> {
    let html: string
    try {
      html = await deps.read()
    } catch {
      if (id === latest) retry = setTimeout(() => void attempt(id, Math.min(wait * 2, LONGEST_RETRY_MS)), wait)
      return
    }
    if (id !== latest) return
    const now = assetsIn(html)
    // A shell that names nothing says nothing: what was known stays.
    if (now.length > 0) {
      served = now
      outOfDate.value = differs(deps.own, served)
      if (!outOfDate.value) forgetReload()
    }
    reloadIfLeft()
  }

  /** The tab runs what is served, however it came to: the next web app is a new one, one it reloaded for before included. */
  function forgetReload(): void {
    try {
      deps.storage().removeItem(RELOADED_FOR)
    } catch {
      // Then it never reloads by itself either.
    }
  }

  /** Reload, pressed. The count starts again here too: a tab that shares another's stream may load without a check. */
  function reloadNow(): void {
    forgetReload()
    deps.reload()
  }

  /** Reloads an out-of-date tab, unless that would lose something that outlasts its screen. */
  function reloadSelf(): void {
    if (!outOfDate.value || !deps.connected.value || deps.sending() || held('unsent')) return
    const app = served.join()
    try {
      const storage = deps.storage()
      if (storage.getItem(RELOADED_FOR) === app) return
      storage.setItem(RELOADED_FOR, app)
    } catch {
      // It couldn't be told from the next time, so it could go on for ever.
      return
    }
    reloading.value = true
    deps.reload()
  }

  /** Reloads a tab in the background in which you have left nothing. */
  function reloadIfLeft(): void {
    if (leaving || deps.document.visibilityState !== 'hidden' || typed.value || touched) return
    if (window.scrollY > 0 || deps.document.querySelector('dialog[open]') || held('here')) return
    reloadSelf()
  }

  /**
   * The address has changed (the router's `afterEach`). Only another path is
   * another screen: the page list keeps its search in the query.
   */
  function onScreenChange(to: { path: string }, from: { path: string }, failure?: unknown): void {
    if (failure || to.path === from.path) return
    typed.value = touched = false
    // One asked for before that never came, since you stopped it, mustn't leave this screen undrawn too.
    reloading.value = false
    reloadSelf()
  }

  /**
   * Holds reloads the tab would make by itself while `fn` says so, for state
   * no event shows. `unsent` holds every one of them; when in doubt, use it.
   * `here` holds only those in the background: for what leaving the screen
   * drops anyway. Returns a function that lets go.
   */
  function holdReload(kind: 'unsent' | 'here', fn: () => boolean): () => void {
    holds[kind].add(fn)
    return () => {
      holds[kind].delete(fn)
    }
  }

  // Captured, so that no handler can stop one before it counts.
  for (const type of ['input', 'change']) deps.document.addEventListener(type, () => (typed.value = true), true)
  deps.document.addEventListener('click', () => (touched = true), true)
  deps.document.addEventListener('visibilitychange', reloadIfLeft)
  // A reload then would call off your going. `pageshow` is you coming back to a page the browser kept.
  window.addEventListener('pagehide', () => (leaving = true))
  window.addEventListener('pageshow', () => (leaving = false))

  return { outOfDate, atRisk, reloading, check, onScreenChange, reloadNow, holdReload }
}

/** The app's own. Made as `main.ts` starts, when the document still names only what the shell did. */
export const { outOfDate, atRisk, reloading, check, onScreenChange, reloadNow, holdReload } = createUpdateWatch({
  read: readShell,
  own: ownAssets(document),
  connected,
  reload: () => location.reload(),
  storage: () => sessionStorage,
  document,
  sending: hasItems,
})
