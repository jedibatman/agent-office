<script setup lang="ts">
import { onBeforeUnmount, ref, useId } from 'vue'
import { focusInOrLost } from '../text/focus'

// The frame of every confirm step (design.md D12): a native <dialog> shown
// with showModal(), so the backdrop, the inert page behind and the top
// layer come from the browser. Focus starts on Cancel; Tab and Shift-Tab
// wrap inside; Escape and Cancel close it; a click on the backdrop does
// nothing; on close focus goes back to the control that opened it (or to
// `restoreTo`), if focus was still in the dialog or nowhere.
//
// It opens only through `open()`, which its owner calls from the person's
// own click or key handler; no watcher, event or timer calls it.
const props = withDefaults(
  defineProps<{
    /** The visible heading, which names the dialog. */
    title?: string
    /** The name when there is no heading. */
    label?: string
    describedBy?: string
    role?: 'alertdialog' | 'dialog'
    cancelLabel?: string
    /** Cancel and Escape do nothing (a request is on its way). */
    cancelDisabled?: boolean
    /** Takes focus on close instead of the opener. */
    restoreTo?: HTMLElement
  }>(),
  { role: 'alertdialog', cancelLabel: 'Cancel', cancelDisabled: false },
)
const emit = defineEmits<{ close: [] }>()

const headingId = useId()
const el = ref<HTMLDialogElement>()
const cancelButton = ref<HTMLButtonElement>()
const isOpen = ref(false)
/** What had focus when it opened. */
let opener: HTMLElement | undefined

/** Shows the dialog with focus on Cancel. Only the person's own click or key handler calls this. */
function open(): void {
  const dialog = el.value
  if (!dialog || dialog.open) return
  opener = document.activeElement instanceof HTMLElement ? document.activeElement : undefined
  dialog.showModal()
  isOpen.value = true
  document.addEventListener('keydown', onTab)
  cancelButton.value?.focus()
}

function stopTabbing(): void {
  document.removeEventListener('keydown', onTab)
}

/**
 * Closes the dialog. Focus goes to `restoreTo` or the opener, when it was
 * in the dialog or nowhere; `focus: false` leaves it to the caller.
 */
function close(focus = true): void {
  const dialog = el.value
  if (!dialog || !isOpen.value) return
  const focusWasIn = focusInOrLost(dialog)
  isOpen.value = false
  stopTabbing()
  dialog.close()
  const target = [props.restoreTo, opener].find((t) => t?.isConnected)
  opener = undefined
  if (focus && focusWasIn) target?.focus()
  emit('close')
}

function dismiss(): void {
  if (!props.cancelDisabled) close()
}

/** The controls Tab moves between, in order. */
function tabStops(dialog: HTMLDialogElement): HTMLElement[] {
  const all = dialog.querySelectorAll<HTMLElement>('a, button, input, select, textarea, summary, [tabindex]')
  return Array.from(all).filter(
    (c) => !(c as HTMLButtonElement).disabled && c.tabIndex >= 0 && c.getClientRects().length > 0,
  )
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape') return
  // Taken here, so the browser's own close and any page-wide Escape
  // handler (a tooltip's) leave it alone.
  e.preventDefault()
  dismiss()
}

/**
 * Tab while open, heard on the document: focus may be on the body (a
 * button disabled while busy drops it there). The browser lets Tab leave
 * a modal for its own toolbar; keep it inside, wrapping at either end and
 * coming back in from outside.
 */
function onTab(e: KeyboardEvent): void {
  const dialog = el.value
  if (e.key !== 'Tab' || !dialog) return
  const stops = tabStops(dialog)
  const first = stops[0]
  const last = stops[stops.length - 1]
  if (!first || !last) return
  const active = document.activeElement
  const outside = !(active instanceof Node && dialog.contains(active))
  if (!e.shiftKey && (active === last || outside)) {
    e.preventDefault()
    first.focus()
  } else if (e.shiftKey && (active === first || active === dialog || outside)) {
    e.preventDefault()
    last.focus()
  }
}

/** A close request the keydown didn't catch (another platform's back gesture, say). */
function onCancel(e: Event): void {
  e.preventDefault()
  dismiss()
}

/** Closed by the browser without `close()`: keep the state in step. */
function onNativeClose(): void {
  if (!isOpen.value) return
  stopTabbing()
  isOpen.value = false
  opener = undefined
  emit('close')
}

/** A press on the backdrop (the dialog itself, outside its content) keeps focus where it is. */
function onMousedown(e: MouseEvent): void {
  if (e.target === el.value) e.preventDefault()
}

onBeforeUnmount(() => {
  stopTabbing()
  isOpen.value = false
  opener = undefined
})

defineExpose({ open, close, isOpen })
</script>

<template>
  <dialog
    ref="el"
    class="confirm-dialog"
    :role="role"
    :aria-labelledby="title ? headingId : undefined"
    :aria-label="title ? undefined : label"
    :aria-describedby="describedBy"
    @keydown="onKeydown"
    @cancel="onCancel"
    @close="onNativeClose"
    @mousedown="onMousedown"
  >
    <!-- Drawn only while open, so a closed dialog leaves no copy of its text in the page. Cancel is
         always there, to take focus the moment it opens. -->
    <template v-if="isOpen">
      <h2 v-if="title" :id="headingId">{{ title }}</h2>
      <slot />
    </template>
    <div class="confirm-actions">
      <button ref="cancelButton" type="button" :disabled="cancelDisabled" @click="dismiss">{{ cancelLabel }}</button>
      <slot v-if="isOpen" name="actions" />
    </div>
  </dialog>
</template>
