<script setup lang="ts">
import Icon from '../icons/Icon.vue'
import type { IconName } from '../icons/map'
import Tip from '../icons/Tip.vue'
import { type Layout, layout, setLayout } from './layout'

// The Layout switch (add-card-layout D2): two toggle buttons, List and Cards,
// over the layout this browser keeps. Pressing the pressed one does
// nothing; focus stays on the button pressed.
const CHOICES: readonly { value: Layout; name: string; icon: IconName }[] = [
  { value: 'list', name: 'List', icon: 'layoutList' },
  { value: 'cards', name: 'Cards', icon: 'layoutCards' },
]
</script>

<template>
  <div class="layout-switch" role="group" aria-label="Layout">
    <Tip v-for="choice in CHOICES" :key="choice.value" :text="choice.name">
      <button
        type="button"
        class="icon-button"
        :aria-label="choice.name"
        :aria-pressed="layout === choice.value ? 'true' : 'false'"
        @click="setLayout(choice.value)"
      >
        <Icon :name="choice.icon" />
      </button>
    </Tip>
  </div>
</template>
