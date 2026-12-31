<script setup lang="ts">
import { atRisk, outOfDate, reloadNow } from './reload'

// Says that this tab runs a web app that has since been replaced
// (reload-after-update D2), with a button that loads the new one. It sits
// under the top bar in the pinned block, on every screen, until the tab
// reloads: nothing dismisses it. It takes no focus. Screen readers hear it
// through a status in `App.vue`, outside the block, so that raising the block
// never has it read again.
</script>

<template>
  <section v-if="outOfDate" class="update-bar" aria-label="Update">
    <p>
      <!-- On one line, for the spaces between the sentences. -->
      <strong>Agent Office was updated.</strong> <span class="update-how">Reload to use the new version.</span> <span v-if="atRisk" id="update-warning" class="muted">Text you typed and haven't sent may be lost.</span>
    </p>
    <button type="button" class="primary" :aria-describedby="atRisk ? 'update-warning' : undefined" @click="reloadNow">Reload</button>
  </section>
</template>
