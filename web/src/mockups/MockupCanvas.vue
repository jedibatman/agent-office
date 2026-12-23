<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ApiError } from '../api'
import MockupStatus from './MockupStatus.vue'
import { type Box, type ImageState, assetBlob, decode, forgetAsset } from './images'
import { useMockupPage } from './scope'

// One image, drawn on a canvas from its fetched bytes, never from a URL
// (add-option-mockups D7, D17). It is decoded to fit `box`; the stylesheet
// sizes the canvas, at most its own pixels and at most the room it has. With
// an `alt` or `labelledBy` it is a named image and says why when it can't be
// drawn. With neither it is part of a button, which can't hold Try Again: the
// button's owner hears `state` and says why itself.
const props = defineProps<{ asset: string; box: Box; alt?: string; labelledBy?: string; front?: boolean }>()
const emit = defineEmits<{ state: [s: ImageState] }>()

const page = useMockupPage()
const pageId = page?.id()
const canvas = ref<HTMLCanvasElement>()
const state = ref<ImageState>('loading')
const named = computed(() => props.alt !== undefined || props.labelledBy !== undefined)
/** The draw under way: a newer one, or the component going, aborts it. */
let current: AbortController | undefined

function become(next: ImageState): void {
  state.value = next
  emit('state', next)
}

async function draw(): Promise<void> {
  current?.abort()
  const mine = (current = new AbortController())
  const { asset, front } = props
  if (pageId === undefined) return
  let blob: Blob | undefined
  try {
    blob = await assetBlob(pageId, asset)
    if (mine.signal.aborted) return
    const bitmap = await decode(blob, props.box, { front, signal: mine.signal })
    try {
      const el = canvas.value
      if (mine.signal.aborted || !el) return
      el.width = bitmap.width
      el.height = bitmap.height
      el.getContext('2d')?.drawImage(bitmap, 0, 0)
    } finally {
      // The canvas has its own copy now.
      bitmap.close()
    }
    become('drawn')
  } catch (e) {
    if (mine.signal.aborted) return
    // Bytes that came but wouldn't decode aren't worth keeping.
    if (blob) forgetAsset(pageId, asset)
    become(e instanceof ApiError && e.status === 404 ? 'missing' : 'failed')
  }
}

/** Empties the canvas, letting go of its pixels. */
function clear(): void {
  if (canvas.value) canvas.value.width = canvas.value.height = 0
}

/** Fetches the image once more. */
function retry(): void {
  become('loading')
  void draw()
}

onMounted(draw)
watch(
  () => props.asset,
  () => {
    clear()
    become('loading')
    void draw()
  },
  { flush: 'post' },
)
/** Draws again over the old picture; an image that couldn't be drawn waits for Try Again. */
function redraw(): void {
  if (state.value === 'drawn' || state.value === 'loading') void draw()
}
watch(() => [props.box.width, props.box.height], redraw, { flush: 'post' })
/** A new version may bring a lost image back: look again, saying it is lost until it is drawn. */
watch(
  () => page?.version(),
  () => {
    if (state.value === 'missing') void draw()
  },
  { flush: 'post' },
)

/** Hears the screen's pixel ratio change, as when the window moves to another screen. A query names one ratio, so each change needs a new one. */
let ratio: MediaQueryList | undefined
function watchRatio(): void {
  ratio?.removeEventListener('change', onRatio)
  ratio = window.matchMedia?.(`(resolution: ${window.devicePixelRatio}dppx)`)
  ratio?.addEventListener('change', onRatio)
}
function onRatio(): void {
  watchRatio()
  redraw()
}
onMounted(watchRatio)

onBeforeUnmount(() => {
  ratio?.removeEventListener('change', onRatio)
  current?.abort()
  clear()
})

defineExpose({ retry })
</script>

<template>
  <span class="mockup-image">
    <canvas
      ref="canvas"
      class="mockup-canvas"
      width="0"
      height="0"
      :hidden="state === 'missing' || state === 'failed'"
      :role="named ? 'img' : undefined"
      :aria-label="alt"
      :aria-labelledby="labelledBy"
      :data-ao-mockup="state"
    ></canvas>
    <MockupStatus v-if="named && (state === 'missing' || state === 'failed')" :state="state" :alt="alt" @retry="retry" />
  </span>
</template>
