<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ApiError, setUnattended } from '../api'
import { useSettings } from '../live'

// The unattended setting. Turning it on asks the native dialog on the Mac,
// so the view waits for that reply; turning it off needs no confirm. The
// setting shown is always the one read from the service: a reply only
// adds the result line, and a reload or a return to this tab reads again.
const { settings, reload, error } = useSettings()

const on = computed(() => settings.value?.unattended.on)
/** A request is on its way. */
const busy = ref(false)
/** Waiting for the dialog's reply. */
const asking = ref(false)
/** The last Turn On's result, and the setting it left. */
const result = ref<{ text: string; on: boolean }>()
const problem = ref('')

// The result stands until the setting changes from what it left.
watch(on, (now) => {
  if (result.value && now !== undefined && now !== result.value.on) result.value = undefined
})

function codeOf(e: unknown): string {
  return e instanceof ApiError ? e.code : 'network'
}

async function turnOn(): Promise<void> {
  if (busy.value) return
  busy.value = true
  asking.value = true
  problem.value = ''
  result.value = undefined
  try {
    const reply = await setUnattended(true)
    result.value = reply.on && reply.confirmed ? { text: 'On', on: true } : { text: 'Not turned on', on: reply.on }
  } catch (e) {
    problem.value = `The setting couldn't be changed (${codeOf(e)}).`
  } finally {
    busy.value = false
    asking.value = false
    void reload()
  }
}

async function turnOff(): Promise<void> {
  if (busy.value) return
  busy.value = true
  problem.value = ''
  result.value = undefined
  try {
    await setUnattended(false)
  } catch (e) {
    problem.value = `The setting couldn't be changed (${codeOf(e)}).`
  } finally {
    busy.value = false
    void reload()
  }
}

function onVisible(): void {
  if (document.visibilityState === 'visible') void reload()
}
onMounted(() => {
  window.addEventListener('focus', onVisible)
  document.addEventListener('visibilitychange', onVisible)
})
onBeforeUnmount(() => {
  window.removeEventListener('focus', onVisible)
  document.removeEventListener('visibilitychange', onVisible)
})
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
      <p v-else-if="!settings" class="muted">Loading…</p>
      <div v-else class="setting-row">
        <span>Status: <strong class="setting-state">{{ on ? 'On' : 'Off' }}</strong></span>
        <button v-if="on" type="button" :disabled="busy" @click="turnOff">Turn Off</button>
        <button v-else type="button" class="primary" :disabled="busy" @click="turnOn">Turn On</button>
      </div>
      <p v-if="asking" class="setting-result" role="status">Confirm in the dialog on your Mac</p>
      <p v-else-if="result" class="setting-result" role="status">{{ result.text }}</p>
      <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
    </section>
  </section>
</template>
