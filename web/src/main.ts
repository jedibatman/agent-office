import './theme.css'
import './code/code.css'
import './mockups/mockups.css'
import { createApp } from 'vue'
import App from './App.vue'
import { retryNow } from './answer/outbox'
import { api, readPreviews } from './api'
import { adoptColours } from './code/colours'
import { startWhenIdle } from './code/highlight'
import { PAGE_STORE, createPageStore } from './data/pageStore'
import { onStreamOpen, subscribe } from './live'
import { makeRouter } from './router'
import { notifyPaired } from './share'
import { check, onScreenChange } from './update/reload'

const PAIR = '#pair='

/**
 * Trades a `#pair=<code>` fragment for the session cookie. The fragment
 * leaves the address bar (and history) before any request is made.
 */
async function pairFromFragment(): Promise<void> {
  if (!location.hash.startsWith(PAIR)) return
  const code = location.hash.slice(PAIR.length)
  history.replaceState(null, '', location.pathname + location.search)
  try {
    await api('POST', '/api/pair', { code })
    notifyPaired()
  } catch {
    // A refused code has set `unpaired`, so the app shows how to pair.
  }
}

// Token colours live in one constructed sheet the document adopts.
adoptColours(document)
await pairFromFragment()
// Unsent answers go at once when the event stream comes back.
onStreamOpen(retryNow)
// The service may be another one by then, with another web app.
onStreamOpen(() => void check())
const router = makeRouter()
router.afterEach(onScreenChange)
// One page store for the app: previews read in batches, kept current from the stream.
const pageStore = createPageStore({ request: readPreviews, subscribe })
createApp(App).use(router).provide(PAGE_STORE, pageStore).mount('#app')
// The code highlighter loads at idle, after the first draw; code shows plain until then.
startWhenIdle()
