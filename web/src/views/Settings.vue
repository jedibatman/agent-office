<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ApiError, setUnattended } from '../api'
import { useSettings } from '../live'
import ConfirmDialog from '../ui/ConfirmDialog.vue'
import Skeleton from '../ui/Skeleton.vue'

// The unattended setting. Turning it on asks the native dialog on the Mac,
// so the view waits for that reply, with a modal pointing there
// (add-visual-identity D15); turning it off needs no confirm. The modal's
// Close dismisses only the modal: the Mac's dialog still decides. The setting
// shown is always the one read from the service: a reply only adds the result
// line, and a reload or a return to this tab reads again.
const { settings, reload, error } = useSettings()

const on = computed(() => settings.value?.unattended.on)
/** A request is on its way. */
const busy = ref(false)
/** Waiting for the dialog's reply. */
const asking = ref(false)
/** The last Turn On's result, and the setting it left. */
const result = ref<{ text: string; on: boolean }>()
const problem = ref('')
const CONFIRMING = 'Confirm in the dialog on your Mac'
/** The modal shown while the Mac's dialog is up. */
const waitDialog = ref<InstanceType<typeof ConfirmDialog>>()
/** The result line, where focus goes when the modal closes. */
const resultLine = ref<HTMLElement>()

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
  // Opened here, in Turn On's own click or key press.
  waitDialog.value?.open()
  try {
    const reply = await setUnattended(true)
    // On is On, however it got there (another tab's dialog, say).
    result.value = reply.on ? { text: 'On', on: true } : { text: 'Not turned on', on: false }
  } catch (e) {
    problem.value = `The setting couldn't be changed (${codeOf(e)}).`
  } finally {
    busy.value = false
    asking.value = false
    waitDialog.value?.close()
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
      <div v-else class="setting-row">
        <span>Status: <strong class="setting-state">{{ on ? 'On' : 'Off' }}</strong></span>
        <button v-if="on" type="button" :disabled="busy" @click="turnOff">Turn Off</button>
        <button v-else type="button" class="primary" :disabled="busy" @click="turnOn">Turn On</button>
      </div>
      <!-- One element through asking, result and problem: the waiting modal's close puts focus here. -->
      <div v-if="asking || result || problem" ref="resultLine" class="setting-outcome" tabindex="-1">
        <p v-if="asking || result" class="setting-result" role="status">{{ asking ? CONFIRMING : result?.text }}</p>
        <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
      </div>
    </section>
    <ConfirmDialog ref="waitDialog" role="dialog" title="Confirm on your Mac" cancel-label="Close" :restore-to="resultLine">
      <p>Confirm in the dialog on your Mac. This closes once you answer there.</p>
    </ConfirmDialog>
  </section>
</template>
