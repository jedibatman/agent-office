<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import MockupCanvas from './MockupCanvas.vue'
import type { Box } from './images'
import type { ViewerItem } from './scope'

// The full-size view (add-option-mockups D18): a native <dialog> shown with
// showModal(), so the backdrop, the inert page and the top layer come from
// the browser. It shows one item's mock-up at a time, steps through the items
// that have one, switches frames, and picks the item shown. It opens only
// through `open()`, from the person's own click or key press. Nothing an
// agent does closes it, steps it or moves focus: when its item's images go it
// says so, and a control that goes while it has focus stays, unavailable,
// until focus leaves it.
const props = defineProps<{
  items: ViewerItem[]
  pickable: (id: string) => boolean
  picked: (id: string) => boolean
}>()
const emit = defineEmits<{ pick: [id: string]; closed: [lastId: string] }>()

const REMOVED = 'This mock-up was removed in a new version.'

const id = useId()
const dialog = ref<HTMLDialogElement>()
const stage = ref<HTMLElement>()
const closeButton = ref<HTMLButtonElement>()
const isOpen = ref(false)
const shownId = ref('')
const wanted = ref(0)
/** The item last stepped to, for the live region. */
const said = ref('')

const shownItems = computed(() => props.items.filter((i) => i.images.length > 0))
const at = computed(() => shownItems.value.findIndex((i) => i.id === shownId.value))
/** The item shown; undefined once a new version took its images. */
const item = computed(() => shownItems.value[at.value])
/** Its name, kept once it has gone. */
const heading = computed<string>((before) => item.value?.name ?? before ?? '')
const frame = computed(() => Math.min(wanted.value, (item.value?.images.length ?? 1) - 1))
const image = computed(() => item.value?.images[frame.value])
const canStep = computed(() => at.value >= 0 && shownItems.value.length > 1)
const canPick = computed(() => item.value !== undefined && props.pickable(shownId.value))

/** The control that has focus, by its `data-control`, and its text. */
const focused = ref<{ control: string; text: string }>()

const frames = computed(() => {
  const images = item.value?.images ?? []
  const buttons = images.length > 1 ? images.map((f, i) => ({ i, label: f.label ?? `${i + 1}`, gone: false })) : []
  const held = /^frame-(\d+)$/.exec(focused.value?.control ?? '')?.[1]
  if (held !== undefined && focused.value && !buttons[Number(held)]) buttons.push({ i: Number(held), label: focused.value.text, gone: true })
  return buttons
})
const drawn = (available: boolean, control: string) => available || focused.value?.control === control

/** Shows item `itemId` on its first frame. Only the person's own click or key press calls this. */
async function open(itemId: string): Promise<void> {
  if (isOpen.value) return
  shownId.value = itemId
  wanted.value = 0
  said.value = ''
  isOpen.value = true
  await nextTick()
  if (!dialog.value) return
  dialog.value.showModal()
  measure()
  document.addEventListener('keydown', onKeydown)
  focusClose()
}

/** Focuses Close, which a low window has below the picture, without scrolling the picture away. */
function focusClose(): void {
  closeButton.value?.focus({ preventScroll: true })
}

function reset(): void {
  document.removeEventListener('keydown', onKeydown)
  isOpen.value = false
  focused.value = undefined
  box.value = undefined
}

/** Closes the view; its owner puts focus on the thumbnail of the item shown last. */
function close(): void {
  if (!isOpen.value) return
  const last = shownId.value
  reset()
  // The browser gives focus back to what opened it, which stands if that thumbnail has gone.
  dialog.value?.close()
  emit('closed', last)
}

function step(by: 1 | -1): void {
  const next = canStep.value ? shownItems.value[at.value + by] : undefined
  if (!next) return
  shownId.value = next.id
  wanted.value = 0
  said.value = `${next.name}, ${at.value + 1} of ${shownItems.value.length}`
}

function show(index: number): void {
  if (item.value?.images[index]) wanted.value = index
}

function pick(): void {
  if (canPick.value) emit('pick', shownId.value)
}

/**
 * Keys, heard on the document: focus may be nowhere (a click on the picture
 * drops it). Another dialog above the view keeps its own keys, and arrows and
 * digits typed in a text box are typing.
 */
function onKeydown(e: KeyboardEvent): void {
  const here = document.activeElement
  const el = dialog.value
  if (!el || (here && here !== document.body && !el.contains(here))) return
  if (e.key === 'Tab') return wrap(e, el)
  if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.isComposing) return
  if (e.key === 'Escape') close()
  else if (here?.matches('input, textarea, select, [contenteditable]')) return
  else if (e.key === 'ArrowLeft') step(-1)
  else if (e.key === 'ArrowRight') step(1)
  else if (/^[1-4]$/.test(e.key)) show(Number(e.key) - 1)
  else return
  e.preventDefault()
}

/** Tab stays inside, wrapping at either end: the browser would let it leave for its own toolbar. */
function wrap(e: KeyboardEvent, el: HTMLElement): void {
  const stops = [...el.querySelectorAll<HTMLElement>('button')]
  const here = stops.indexOf(document.activeElement as HTMLElement)
  if (here === (e.shiftKey ? 0 : stops.length - 1) || here < 0) {
    e.preventDefault()
    stops.at(e.shiftKey ? -1 : 0)?.focus()
  }
}

/** A close request the keys didn't catch. */
function onCancel(e: Event): void {
  e.preventDefault()
  close()
}

/** Closed by the browser without `close()`: keep in step. The event comes a moment late, when the view may be open again. */
function onNativeClose(): void {
  if (!isOpen.value || dialog.value?.open) return
  const last = shownId.value
  reset()
  emit('closed', last)
}

/** Whether the last press landed on the backdrop: the dialog itself, outside its body. */
let pressedBackdrop = false
function onPointerdown(e: PointerEvent): void {
  pressedBackdrop = e.target === dialog.value
}
function onClick(e: MouseEvent): void {
  if (pressedBackdrop && e.target === dialog.value) close()
  pressedBackdrop = false
}

function onFocusin(e: FocusEvent): void {
  const el = e.target as HTMLElement
  focused.value = el.dataset.control === undefined ? undefined : { control: el.dataset.control, text: el.textContent ?? '' }
}
function onFocusout(e: FocusEvent): void {
  // The window losing focus isn't the control losing it.
  if (document.activeElement !== e.target) focused.value = undefined
}

/** Focus in the picture's place is on a Try Again that is about to go: Close takes it. */
function keepFocus(): void {
  if (stage.value?.contains(document.activeElement)) focusClose()
}
watch(() => image.value?.asset, keepFocus)

/** The room the picture has, once the view is on screen; followed as the window or the caption changes it. */
const box = ref<Box>()
function measure(): void {
  const el = stage.value
  if (!el || !dialog.value?.open) return
  if (box.value?.width !== el.clientWidth || box.value.height !== el.clientHeight) {
    box.value = { width: el.clientWidth, height: el.clientHeight }
  }
}
const sizes = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(measure)
watch(stage, (el, old) => {
  if (old) sizes?.unobserve(old)
  if (el) sizes?.observe(el)
})

onBeforeUnmount(() => {
  sizes?.disconnect()
  document.removeEventListener('keydown', onKeydown)
})

defineExpose({ open, close, isOpen })
</script>

<template>
  <dialog
    ref="dialog"
    class="mockup-view"
    :aria-labelledby="`${id}-name`"
    @cancel="onCancel"
    @close="onNativeClose"
    @pointerdown="onPointerdown"
    @click="onClick"
    @focusin="onFocusin"
    @focusout="onFocusout"
  >
    <div v-if="isOpen" class="mockup-view-body">
      <div class="mockup-view-head">
        <h2 :id="`${id}-name`">{{ heading }}</h2>
        <span v-if="canStep" class="mockup-place" data-ao-ui>{{ at + 1 }} of {{ shownItems.length }}</span>
      </div>
      <div ref="stage" class="mockup-stage">
        <p v-if="!image" class="muted" data-ao-ui>{{ REMOVED }}</p>
        <MockupCanvas
          v-else-if="box"
          :asset="image.asset"
          :box="box"
          :labelled-by="`${id}-caption`"
          front
          @state="keepFocus"
        />
      </div>
      <p v-if="image" :id="`${id}-caption`" class="mockup-caption">{{ image.alt }}</p>
      <div v-if="frames.length > 0" class="mockup-frames" role="group" aria-label="Frames">
        <button
          v-for="f in frames"
          :key="f.i"
          type="button"
          data-ao-ui
          :data-control="`frame-${f.i}`"
          :aria-pressed="!f.gone && f.i === frame"
          :aria-disabled="f.gone || undefined"
          @click="show(f.i)"
        >{{ f.label }}</button>
      </div>
      <div class="mockup-actions">
        <button
          v-if="drawn(canStep, 'previous')"
          type="button"
          data-ao-ui
          data-control="previous"
          :aria-disabled="!canStep || at === 0 || undefined"
          @click="step(-1)"
        >Previous</button>
        <button
          v-if="drawn(canPick, 'pick')"
          type="button"
          class="mockup-pick"
          data-ao-ui
          data-control="pick"
          :aria-pressed="item !== undefined && picked(shownId)"
          :aria-disabled="!canPick || undefined"
          @click="pick"
        >Pick This</button>
        <button
          v-if="drawn(canStep, 'next')"
          type="button"
          data-ao-ui
          data-control="next"
          :aria-disabled="!canStep || at === shownItems.length - 1 || undefined"
          @click="step(1)"
        >Next</button>
        <button ref="closeButton" type="button" class="mockup-close" data-ao-ui @click="close">Close</button>
      </div>
      <p class="sr-only" aria-live="polite" data-ao-ui>{{ item ? said : REMOVED }}</p>
    </div>
  </dialog>
</template>
