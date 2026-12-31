<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, RouterView, useRoute } from 'vue-router'
import Finder from './find/Finder.vue'
import Icon from './icons/Icon.vue'
import Tip from './icons/Tip.vue'
import { useListing } from './live'
import Toasts from './toast/Toasts.vue'
import { trackTopInset } from './top/inset'
import { keepOnTop } from './top/raise'
import UpdateBar from './update/UpdateBar.vue'
import { outOfDate, reloading } from './update/reload'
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

// The block that stays at the window's top on every screen: the top bar, and
// the update bar under it (reload-after-update D2). The Not Paired screen has none.
const pinnedTop = ref<HTMLElement>()
const route = useRoute()
let onTop: ReturnType<typeof keepOnTop> | undefined
watch(pinnedTop, (block, _, onCleanup) => {
  if (!block) return
  // Shown first: a closed popover has no height.
  const kept = keepOnTop(block)
  const untrack = trackTopInset(block)
  onTop = kept
  onCleanup(() => {
    onTop = undefined
    untrack()
    kept.stop()
  })
})
// Once the screen left has been taken away, and any dialog open on it.
watch(() => route.fullPath, () => onTop?.recheck(), { flush: 'post' })
</script>

<template>
  <NotPaired v-if="unpaired" />
  <template v-else>
    <!-- In the top layer, above the comment cards and page previews there. What it says is said outside it,
         so that raising it, which hides and shows it, never has it read again. -->
    <div ref="pinnedTop" class="pinned-top" popover="manual">
      <header class="top">
        <RouterLink class="brand" to="/">
          <!-- The app icon, drawn by app.css as a background: no source attribute in a component. -->
          <span class="brand-mark" aria-hidden="true"></span>
          <span class="brand-name">Agent Office</span>
        </RouterLink>
        <nav class="nav">
          <!-- app.css draws each tip only where it hides the label. -->
          <Tip text="All Pages">
            <RouterLink to="/"><Icon name="allPages" :size="18" /><span class="nav-label">All Pages</span></RouterLink>
          </Tip>
          <Tip text="Waiting on You">
            <RouterLink to="/waiting">
              <!-- The space keeps the name and text "Waiting on You (n)". -->
              <Icon name="waitingOnYou" :size="18" /><span class="nav-label">Waiting on You</span> <span class="nav-count">({{ waitingCount }})</span>
            </RouterLink>
          </Tip>
          <Tip text="Settings">
            <RouterLink to="/settings"><Icon name="settings" :size="18" /><span class="nav-label">Settings</span></RouterLink>
          </Tip>
        </nav>
        <template v-if="!connected">
          <!-- Said by the status below. -->
          <p class="offline" aria-hidden="true">Reconnecting…</p>
          <!-- What a narrow window shows instead of the words. -->
          <Tip class="offline-icon" text="Reconnecting…">
            <span role="img" aria-label="Reconnecting…" tabindex="0"><Icon name="reconnecting" :size="18" /></span>
          </Tip>
        </template>
      </header>
      <UpdateBar />
    </div>
    <p class="offline-said sr-only" role="status">{{ connected ? '' : 'Reconnecting…' }}</p>
    <p class="update-said sr-only" role="status">{{ outOfDate ? 'Agent Office was updated. Reload to use the new version.' : '' }}</p>
    <main class="main">
      <!-- Not while the tab reloads by itself: the old web app would draw the new screen first, and could use up its change marks. -->
      <RouterView v-if="!reloading" />
    </main>
    <Toasts :listing="listing" />
    <Finder ref="finder" :listing="listing" />
  </template>
</template>
