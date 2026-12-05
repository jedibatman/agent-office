<script setup lang="ts">
import Icon from '../icons/Icon.vue'
import { clockTime } from '../text/format'
import type { RunBrief } from '../types'

// Shown while the page's owner session has an open unattended run that no
// Stop has landed on (the server marks such a run `stopped`, so a reload or
// another tab doesn't bring it back during the kill grace). Stop asks
// first: the page view opens its confirm step (`StopConfirm.vue`), kept
// outside this banner so it stays if the run ends while it is open.
defineProps<{ run: RunBrief }>()
const emit = defineEmits<{ ask: [] }>()
</script>

<template>
  <section class="card run-banner" aria-label="Unattended run">
    <div class="run-row">
      <p class="run-line"><Icon name="unattended" />Running unattended since {{ clockTime(run.started_ms) }}</p>
      <button type="button" @click="emit('ask')"><Icon name="stop" />Stop</button>
    </div>
  </section>
</template>
