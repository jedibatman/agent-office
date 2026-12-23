<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { TIP_DELAY_MS } from '../icons/Tip.vue'
import { keyboardFocus } from '../text/focus'
import { realMove } from '../ui/pointer'
import { TOOLS } from './roving'
import { VERBS, type Verb } from './verbs'

// The one tooltip all the item icons share (add-comments-everywhere D3), so a
// page of hundreds of icons has no tooltip each. It behaves as `Tip` does:
// after the pointer has rested on an icon, or at once on keyboard focus; gone
// when the pointer or focus leaves, and on Escape; it stays while the pointer
// is on it, and goes when its icon is taken from the page. It says the icon's word, which its accessible name starts with,
// so it is hidden from assistive technology. Drawn in the top layer, in page
// coordinates, so showing it changes nothing in the page.

const props = defineProps<{ host: HTMLElement | undefined }>()

/** Space between the tip and the window's edge. */
const MARGIN = 8

const el = ref<HTMLElement>()
/** The icon it is for. */
const at = shallowRef<HTMLElement>()
const place = ref<Record<string, string>>({})
let timer: ReturnType<typeof setTimeout> | undefined
/** The icon the pointer is on, shown or still resting. */
let over: HTMLElement | undefined
/** The icon Escape hid it for: not again until the pointer or focus leaves. */
let dismissed: HTMLElement | undefined

const iconOf = (target: EventTarget | null) =>
  target instanceof Element ? (target.closest<HTMLElement>(`${TOOLS} button`) ?? undefined) : undefined

const onTip = (target: EventTarget | null) => target instanceof Node && el.value?.contains(target) === true

function clear(): void {
  if (timer !== undefined) clearTimeout(timer)
  timer = undefined
}

function show(icon: HTMLElement): void {
  if (icon === dismissed || !icon.isConnected) return
  at.value = icon
  void nextTick(() => {
    const tip = el.value
    if (!tip || at.value !== icon) return
    tip.showPopover()
    const box = icon.getBoundingClientRect()
    const width = tip.offsetWidth
    const max = document.documentElement.clientWidth - MARGIN - width
    const left = Math.max(MARGIN, Math.min(box.left + box.width / 2 - width / 2, max))
    place.value = { left: `${left + window.scrollX}px`, top: `${box.bottom + window.scrollY}px` }
  })
}

function hide(): void {
  clear()
  at.value = undefined
}

/** Each real move over an icon starts the rest over, until the tip shows. */
function onMove(e: PointerEvent): void {
  if (onTip(e.target)) return
  const icon = iconOf(e.target)
  if (icon !== over) {
    over = icon
    dismissed = undefined
    hide()
  }
  if (!icon || at.value === icon || e.pointerType === 'touch' || !realMove(e)) return
  clear()
  timer = setTimeout(() => show(icon), TIP_DELAY_MS)
}

/** The pointer left the page's text, or the tip; between the tip and its icon, the tip stays. */
function onLeave(e: PointerEvent): void {
  if (onTip(e.relatedTarget) || (at.value !== undefined && iconOf(e.relatedTarget) === at.value)) return
  over = undefined
  dismissed = undefined
  hide()
}

function onFocusIn(e: FocusEvent): void {
  const icon = iconOf(e.target)
  if (icon && keyboardFocus(icon)) show(icon)
}

function onFocusOut(e: FocusEvent): void {
  if (!iconOf(e.target)) return
  if (over === undefined) dismissed = undefined
  hide()
}

/** A press does what the icon says, so the tip has nothing left to tell. */
function onDown(e: PointerEvent): void {
  dismissed = iconOf(e.target)
  hide()
}

function onKey(e: KeyboardEvent): void {
  if (e.key !== 'Escape' || e.defaultPrevented) return
  dismissed = at.value
  hide()
}
/** Watches the page only while the tip shows. */
const removals = new MutationObserver(() => {
  if (at.value?.isConnected === false) hide()
})
watch(at, (now) => {
  removals.disconnect()
  if (now) {
    document.addEventListener('keydown', onKey)
    if (props.host) removals.observe(props.host, { childList: true, subtree: true })
  } else document.removeEventListener('keydown', onKey)
})

watch(
  () => props.host,
  (host, _, onCleanup) => {
    if (!host) return
    const heard: [string, (e: never) => void][] = [
      ['pointermove', onMove],
      ['pointerleave', onLeave],
      ['pointerdown', onDown],
      ['focusin', onFocusIn],
      ['focusout', onFocusOut],
    ]
    for (const [type, listener] of heard) host.addEventListener(type, listener as EventListener)
    onCleanup(() => {
      for (const [type, listener] of heard) host.removeEventListener(type, listener as EventListener)
    })
  },
  { immediate: true },
)
onBeforeUnmount(() => {
  clear()
  removals.disconnect()
  document.removeEventListener('keydown', onKey)
})
</script>

<template>
  <span v-if="at" ref="el" class="tip comment-tip" popover="manual" aria-hidden="true" :style="place" @pointerleave="onLeave">{{
    VERBS[at.dataset.verb as Verb].word
  }}</span>
</template>
