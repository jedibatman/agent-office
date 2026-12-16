<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted } from 'vue'
import { useSettings } from '../live'
import { localDate } from '../text/format'
import Skeleton from '../ui/Skeleton.vue'

// The unattended setting, read-only: it is changed from the Agent Office
// menu in the menu bar (add-menu-bar-app D10). The view follows the setting
// live, and a return to this tab reads it again.
const { settings, reload, error } = useSettings()

const state = computed(() => {
  const u = settings.value?.unattended
  if (!u?.on) return 'Off'
  return u.on_ms === null ? 'On' : `On since ${localDate(u.on_ms)}`
})

// Coming back to this tab reads the setting again.
function onVisible(): void {
  if (document.visibilityState === 'visible') void reload()
}
onMounted(() => document.addEventListener('visibilitychange', onVisible))
onBeforeUnmount(() => document.removeEventListener('visibilitychange', onVisible))
</script>

<template>
  <section class="settings">
    <h1>Settings</h1>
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
