<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted } from 'vue'
import { useSettings } from '../live'
import { localDate } from '../text/format'
import Skeleton from '../ui/Skeleton.vue'

// The settings, read-only: they are changed from the Agent Office menu in
// the menu bar (add-menu-bar-app D10, ask-on-pages D3). The view follows them
// live, and a return to this tab reads them again. A setting the service
// doesn't name (an older one) has no card.
const { settings, reload, error } = useSettings()

const state = computed(() => {
  const u = settings.value?.unattended
  if (!u?.on) return 'Off'
  return u.on_ms === null ? 'On' : `On since ${localDate(u.on_ms)}`
})

// Coming back to this tab reads the settings again.
function onVisible(): void {
  if (document.visibilityState === 'visible') void reload()
}
onMounted(() => document.addEventListener('visibilitychange', onVisible))
onBeforeUnmount(() => document.removeEventListener('visibilitychange', onVisible))
</script>

<template>
  <section class="settings">
    <h1>Settings</h1>
    <section v-if="!settings || settings.ask_on_pages" class="card setting" aria-labelledby="ask-on-pages-title">
      <h2 id="ask-on-pages-title">Keep Questions on Pages</h2>
      <p class="muted">
        While this is on, an agent's question cards in Claude Code and Codex are refused, and so are Claude Code's
        end-of-turn questions. The agent is told to ask on a page instead, even for a single yes or no. A question typed
        in a chat message or in an end-of-turn recap can still get through.
      </p>
      <p v-if="!settings && error" class="problem" role="alert">The setting couldn't be read ({{ error.code }}).</p>
      <Skeleton v-else-if="!settings" kind="line" label="Loading the setting" />
      <template v-else>
        <p><strong class="setting-state">{{ settings.ask_on_pages?.on ? 'On' : 'Off' }}</strong></p>
        <p class="muted setting-hint">Change it from the Agent Office menu in the menu bar.</p>
      </template>
    </section>
    <section class="card setting" aria-labelledby="unattended-title">
      <h2 id="unattended-title">Unattended reopen</h2>
      <p class="muted">
        While this is on, an agent can reopen one of its closed sessions to act on your answers, without you watching,
        but only on pages that ask for it. Runs never stop to ask you anything, and end after 15 minutes.
      </p>
      <p v-if="!settings && error" class="problem" role="alert">The setting couldn't be read ({{ error.code }}).</p>
      <Skeleton v-else-if="!settings" kind="line" label="Loading the setting" />
      <template v-else>
        <p><strong class="setting-state">{{ state }}</strong></p>
        <p class="muted setting-hint">Change it from the Agent Office menu in the menu bar.</p>
      </template>
    </section>
  </section>
</template>
