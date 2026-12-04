import { createApp } from 'vue'
import App from './App.vue'
import { api } from './api'
import { makeRouter } from './router'
import { notifyPaired } from './share'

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

await pairFromFragment()
createApp(App).use(makeRouter()).mount('#app')
