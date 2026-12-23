// The images of the page on screen (add-option-mockups D17): their bytes,
// fetched once and kept in memory only, while the version on screen names
// them, and the one queue that decodes them. A 4,096 by 4,096 image is 64 MiB
// once decoded, however few bytes it has, so decodes run one at a time and
// keep only what is drawn.

import { fetchAsset } from '../api'

/** What a drawn image is at; tests read it from `data-ao-mockup`. */
export type ImageState = 'loading' | 'drawn' | 'missing' | 'failed'

/** A size in CSS pixels. */
export interface Box {
  width: number
  height: number
}

/** Each page's images by id, while the page is on screen. */
const pages = new Map<string, Map<string, Promise<Blob>>>()

/** The bytes of `asset` on the page: one fetch per pair until it is let go. A fetch that fails isn't kept. */
export function assetBlob(pageId: string, asset: string): Promise<Blob> {
  const kept = pages.get(pageId) ?? new Map<string, Promise<Blob>>()
  pages.set(pageId, kept)
  const known = kept.get(asset)
  if (known) return known
  const blob = fetchAsset(pageId, asset)
  kept.set(asset, blob)
  blob.catch(() => {
    if (kept.get(asset) === blob) kept.delete(asset)
  })
  return blob
}

/** Lets go of one image's bytes, which wouldn't decode, so asking again fetches it again. */
export function forgetAsset(pageId: string, asset: string): void {
  pages.get(pageId)?.delete(asset)
}

/**
 * Lets go of the page's images that `data`, a new version's, doesn't name. A
 * fetch on its way still answers the canvas that asked, which has gone too.
 */
export function keepNamed(pageId: string, data: unknown): void {
  const kept = pages.get(pageId)
  if (!kept?.size) return
  // An id is the image's own hash, so finding its text is enough, whatever the page's type.
  const text = JSON.stringify(data)
  for (const asset of kept.keys()) if (!text.includes(asset)) kept.delete(asset)
}

/** Lets go of every image of a page you have left. */
export function forgetPage(pageId: string): void {
  pages.delete(pageId)
}

/** Decodes waiting their turn, next first. */
const waiting: (() => Promise<void>)[] = []
let running = false

function runNext(): void {
  const job = running ? undefined : waiting.shift()
  if (!job) return
  running = true
  void job().finally(() => {
    running = false
    runNext()
  })
}

/** Decodes `blob` whole, then makes it no larger than `box` at the screen's pixel ratio, keeping its shape. */
async function decodeToFit(blob: Blob, box: Box, signal: AbortSignal | undefined): Promise<ImageBitmap> {
  const full = await createImageBitmap(blob)
  let keepFull = false
  try {
    signal?.throwIfAborted()
    // Zoomed out, the ratio is under 1: a pixel for each CSS pixel still lets the canvas fill its box.
    const ratio = Math.max(1, window.devicePixelRatio)
    const scale = Math.min((box.width * ratio) / full.width, (box.height * ratio) / full.height)
    if (scale >= 1) {
      keepFull = true
      return full
    }
    return await createImageBitmap(full, {
      resizeWidth: Math.max(1, Math.round(full.width * scale)),
      resizeHeight: Math.max(1, Math.round(full.height * scale)),
      resizeQuality: 'high',
    })
  } finally {
    if (!keepFull) full.close()
  }
}

/**
 * Decodes `blob` for a box, never larger than the image itself. Every call
 * joins one queue and runs alone; `front` (the full-size view) goes ahead of
 * all but the one running. The caller closes the bitmap. Once `signal`
 * aborts, the call rejects and no bitmap is left open.
 */
export function decode(blob: Blob, box: Box, opts: { front?: boolean; signal?: AbortSignal } = {}): Promise<ImageBitmap> {
  const { front = false, signal } = opts
  return new Promise((resolve, reject) => {
    const job = async () => {
      try {
        signal?.throwIfAborted()
        const bitmap = await decodeToFit(blob, box, signal)
        if (signal?.aborted) {
          bitmap.close()
          reject(signal.reason as Error)
        } else resolve(bitmap)
      } catch (e) {
        reject(e as Error)
      }
    }
    if (front) waiting.unshift(job)
    else waiting.push(job)
    runNext()
  })
}
