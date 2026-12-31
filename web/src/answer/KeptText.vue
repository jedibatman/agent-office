<script setup lang="ts">
import { onScopeDispose, ref, useId } from 'vue'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'
import { SAID_MS, type Said, copyText } from '../ui/copy'
import type { EarlierEdit } from './earlier'

// What you had typed on a page that has become another type, to copy into the
// new form (change-page-type D11). A click anywhere on a text copies all of
// it; its icon does the same from the keyboard and by touch. It is yours, not
// the page's, so it is marked `data-ao-ui`: no comment can be made on it.
defineProps<{ entries: { label: string; edit: EarlierEdit }[] }>()
const emit = defineEmits<{ dismiss: [] }>()
const headingId = useId()

const keyOf = (entry: { label: string; edit: EarlierEdit }) => JSON.stringify([entry.label, entry.edit.version, entry.edit.text])

/** The text last copied, by its key, and what became of that, for `SAID_MS`. */
const said = ref<{ key: string; words: Said }>()
const tipOf = (entry: { label: string; edit: EarlierEdit }) => (said.value?.key === keyOf(entry) ? said.value.words : 'Click to copy')
let quiet: ReturnType<typeof setTimeout> | undefined
onScopeDispose(() => clearTimeout(quiet))

async function copy(key: string, text: string): Promise<void> {
  const words = await copyText(text)
  said.value = { key, words }
  clearTimeout(quiet)
  quiet = setTimeout(() => (said.value = undefined), SAID_MS)
}

/** How far the pointer goes, in pixels, before a press is a drag. */
const DRAG_PX = 3
let pressed = { x: 0, y: 0 }

function onPress(e: PointerEvent): void {
  pressed = { x: e.clientX, y: e.clientY }
}

/**
 * A click that ends a drag across part of the text has selected it, and
 * copies nothing. A selection alone doesn't say so: one made before is still
 * there when a plain click on it comes.
 */
function onClick(e: MouseEvent, key: string, text: string): void {
  const dragged = Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) > DRAG_PX
  if (dragged && getSelection()?.isCollapsed === false) return
  void copy(key, text)
}
</script>

<template>
  <section class="kept-text card" :aria-labelledby="headingId" data-ao-ui>
    <div class="card-head">
      <h2 :id="headingId">What You Had Typed</h2>
      <button type="button" class="kept-dismiss" @click="emit('dismiss')">Dismiss</button>
    </div>
    <p class="muted">The page changed type, and none of this is on the new page. Click a text to copy it.</p>
    <ul>
      <li v-for="entry in entries" :key="keyOf(entry)">
        <p class="kept-label">
          <span class="kept-name">{{ entry.label }}</span> <span class="kept-version muted">Version {{ entry.edit.version }}</span>
        </p>
        <div class="kept-row">
          <Tip :text="tipOf(entry)">
            <!-- The icon beside it is the control for the keyboard and a screen reader. -->
            <span class="kept-words" @pointerdown="onPress" @click="onClick($event, keyOf(entry), entry.edit.text)">{{
              entry.edit.text
            }}</span>
          </Tip>
          <Tip :text="tipOf(entry)">
            <button
              type="button"
              class="icon-button"
              :aria-label="`Copy ${entry.label}`"
              @click="copy(keyOf(entry), entry.edit.text)"
            >
              <Icon :name="said?.key === keyOf(entry) && said.words === 'Copied' ? 'copied' : 'copy'" />
            </button>
          </Tip>
        </div>
      </li>
    </ul>
    <span class="sr-only" role="status" aria-live="polite">{{ said?.words }}</span>
  </section>
</template>
