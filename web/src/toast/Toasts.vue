<script setup lang="ts">
import { computed, onScopeDispose, shallowRef, watch } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'
import type { Listing } from '../live'
import { type Toast, ToastQueue, browserTimers } from './toasts'

// Toasts for pages that start waiting on you, at the bottom right of the
// window, newest on top so a new one never moves those already showing.
// They never take focus or change the route: Open is a link the
// person follows, and Dismiss a button the person presses. The pointer and
// focus each hold a toast's countdown while they are on it.
const props = defineProps<{ listing: Listing | undefined }>()

const route = useRoute()
const openPageId = computed(() => (route.name === 'page' ? String(route.params.id ?? '') : null))
const shown = shallowRef<readonly Toast[]>([])
/** Newest first: the stack grows upward from the bottom edge. */
const stacked = computed(() => [...shown.value].reverse())
const queue = new ToastQueue(browserTimers, (toasts) => {
  shown.value = toasts
  // A toast that went drops whatever held it.
  const ids = new Set(toasts.map((t) => t.id))
  for (const id of [...pointerOn]) if (!ids.has(id)) pointerOn.delete(id)
  for (const id of [...focusOn]) if (!ids.has(id)) focusOn.delete(id)
})
/** The toasts the pointer, and focus, are on. */
const pointerOn = new Set<string>()
const focusOn = new Set<string>()

watch(
  [() => props.listing, openPageId],
  ([listing, open]) => {
    if (listing) queue.onListing(listing.waiting, listing.pages, open)
  },
  { immediate: true },
)
onScopeDispose(() => {
  for (const t of queue.toasts) queue.dismiss(t.id)
})

function hold(on: Set<string>, id: string): void {
  if (on.has(id)) return
  on.add(id)
  queue.pause(id)
}

function letGo(on: Set<string>, id: string): void {
  if (!on.delete(id)) return
  queue.resume(id)
}

function onFocusOut(id: string, e: FocusEvent): void {
  const next = e.relatedTarget
  if (next instanceof Node && (e.currentTarget as HTMLElement).contains(next)) return
  letGo(focusOn, id)
}
</script>

<template>
  <div class="toasts" role="status" aria-live="polite" aria-label="Notifications">
    <div
      v-for="toast in stacked"
      :key="toast.id"
      class="toast"
      @pointerenter="hold(pointerOn, toast.id)"
      @pointerleave="letGo(pointerOn, toast.id)"
      @focusin="hold(focusOn, toast.id)"
      @focusout="onFocusOut(toast.id, $event)"
    >
      <Icon class="toast-icon" name="waiting" />
      <p class="toast-text">
        <span class="toast-kind">Waiting on you</span>
        <span class="toast-title">{{ toast.title }}</span>
      </p>
      <Tip class="toast-dismiss" text="Dismiss">
        <button type="button" class="icon-button" :aria-label="`Dismiss ${toast.title}`" @click="queue.dismiss(toast.id)">
          <Icon name="dismiss" />
        </button>
      </Tip>
      <p class="toast-actions">
        <RouterLink :to="{ name: 'page', params: { id: toast.id } }" :aria-label="`Open ${toast.title}`">Open</RouterLink>
      </p>
    </div>
  </div>
</template>
