<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { RouterLink, RouterView } from 'vue-router'
import Finder from './find/Finder.vue'
import Icon from './icons/Icon.vue'
import { useListing } from './live'
import Toasts from './toast/Toasts.vue'
import NotPaired from './views/NotPaired.vue'

const { listing, connected, unpaired } = useListing()
const waitingCount = computed(() => listing.value?.waiting.length ?? 0)
const finder = ref<InstanceType<typeof Finder>>()

// Command-K or Ctrl-K opens the finder from any screen; nothing else does.
// Pressed again while it is open, or while a confirm dialog waits for a
// button, it does nothing.
function onKeydown(e: KeyboardEvent): void {
  if (e.key.toLowerCase() !== 'k' || !(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return
  if (!finder.value) return
  e.preventDefault()
  if (document.querySelector('dialog.confirm-dialog[open]')) return
  finder.value.open()
}
onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <NotPaired v-if="unpaired" />
  <template v-else>
    <header class="top">
      <RouterLink class="brand" to="/">
        <!-- The app icon, drawn by app.css as a background: no source attribute in a component. -->
        <span class="brand-mark" aria-hidden="true"></span>
        <span>Agent Office</span>
      </RouterLink>
      <nav class="nav">
        <RouterLink to="/"><Icon name="allPages" :size="18" /><span>All Pages</span></RouterLink>
        <RouterLink to="/waiting">
          <!-- The space keeps the name and text "Waiting on You (n)". -->
          <Icon name="waitingOnYou" :size="18" /><span>Waiting on You</span> <span class="nav-count">({{ waitingCount }})</span>
        </RouterLink>
        <RouterLink to="/settings"><Icon name="settings" :size="18" /><span>Settings</span></RouterLink>
      </nav>
      <p v-if="!connected" class="offline" role="status">Reconnecting…</p>
    </header>
    <main class="main">
      <RouterView />
    </main>
    <Toasts :listing="listing" />
    <Finder ref="finder" :listing="listing" />
  </template>
</template>
