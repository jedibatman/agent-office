import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { selectionFinisher } from './finish'

// jsdom has no PointerEvent, so pointer events are plain events carrying a
// `pointerType`, which is all the finisher reads. They are dispatched at an
// element that stops their propagation, as a control in the page may: the
// finisher listens in the capture phase, so it hears them anyway.

let target: HTMLElement

beforeEach(() => {
  target = document.createElement('div')
  for (const type of ['pointerdown', 'pointerup', 'pointercancel', 'pointermove', 'keyup', 'keydown']) {
    target.addEventListener(type, (e) => e.stopPropagation())
  }
  document.body.append(target)
})

function pointer(type: string, pointerType: string): void {
  const e = new Event(type, { bubbles: true })
  Object.assign(e, { pointerType })
  target.dispatchEvent(e)
}

const key = (type: 'keyup' | 'keydown', k = 'Shift') => target.dispatchEvent(new KeyboardEvent(type, { key: k, bubbles: true }))
const changed = () => document.dispatchEvent(new Event('selectionchange'))

let stop: (() => void) | undefined

afterEach(() => {
  stop?.()
  stop = undefined
  target.remove()
  vi.useRealTimers()
})

describe('selectionFinisher', () => {
  it('selection_finishes_on_pointer_up_or_key_up', () => {
    const onFinish = vi.fn()
    stop = selectionFinisher(document, onFinish, { coarse: () => false })
    pointer('pointerdown', 'mouse')
    changed()
    pointer('pointermove', 'mouse')
    changed()
    key('keyup')
    expect(onFinish).not.toHaveBeenCalled()
    pointer('pointerup', 'mouse')
    expect(onFinish).toHaveBeenCalledTimes(1)
    key('keyup')
    expect(onFinish).toHaveBeenCalledTimes(2)
    pointer('pointerdown', 'pen')
    pointer('pointerup', 'pen')
    expect(onFinish).toHaveBeenCalledTimes(3)
    stop()
    stop = undefined
    pointer('pointerdown', 'mouse')
    pointer('pointerup', 'mouse')
    key('keyup')
    expect(onFinish).toHaveBeenCalledTimes(3)
  })

  describe('timed', () => {
    beforeEach(() => {
      vi.useFakeTimers()
    })

    it('keyboard_selection_finishes_once_shift_is_released', () => {
      const onFinish = vi.fn()
      stop = selectionFinisher(document, onFinish, { coarse: () => false })
      // Shift and an arrow, again and again: each arrow's key up comes with Shift still down.
      const shifted = (k: string) => target.dispatchEvent(new KeyboardEvent('keyup', { key: k, shiftKey: true, bubbles: true }))
      for (let i = 0; i < 5; i++) {
        key('keydown', 'ArrowRight')
        changed()
        shifted('ArrowRight')
        vi.advanceTimersByTime(100)
      }
      expect(onFinish).not.toHaveBeenCalled()
      // Shift released: the selection is finished, once.
      key('keyup', 'Shift')
      expect(onFinish).toHaveBeenCalledTimes(1)
      vi.advanceTimersByTime(1_000)
      expect(onFinish).toHaveBeenCalledTimes(1)
    })

    it('touch_selection_finishes_after_quiet', () => {
      const onFinish = vi.fn()
      stop = selectionFinisher(document, onFinish, { coarse: () => false })
      // A long press: down, then cancel, then the handles grow the selection.
      pointer('pointerdown', 'touch')
      pointer('pointercancel', 'touch')
      for (let i = 0; i < 4; i++) {
        changed()
        vi.advanceTimersByTime(100)
      }
      expect(onFinish).not.toHaveBeenCalled()
      vi.advanceTimersByTime(299)
      expect(onFinish).not.toHaveBeenCalled()
      vi.advanceTimersByTime(1)
      expect(onFinish).toHaveBeenCalledTimes(1)
      vi.advanceTimersByTime(1_000)
      expect(onFinish).toHaveBeenCalledTimes(1)
      // A touch pointer up (a tap) finishes nothing by itself.
      pointer('pointerdown', 'touch')
      pointer('pointerup', 'touch')
      expect(onFinish).toHaveBeenCalledTimes(1)

      // A mouse press in the quiet time holds it; its own pointer up finishes.
      changed()
      vi.advanceTimersByTime(200)
      pointer('pointerdown', 'mouse')
      vi.advanceTimersByTime(1_000)
      expect(onFinish).toHaveBeenCalledTimes(1)
      changed()
      vi.advanceTimersByTime(1_000)
      expect(onFinish).toHaveBeenCalledTimes(1)
      pointer('pointerup', 'mouse')
      expect(onFinish).toHaveBeenCalledTimes(2)
      // The last pointer was a mouse now: a quiet selection change finishes nothing.
      changed()
      vi.advanceTimersByTime(1_000)
      expect(onFinish).toHaveBeenCalledTimes(2)
      stop()

      // No pointer seen on a coarse device: the same quiet finish.
      const coarse = vi.fn(() => true)
      const first = vi.fn()
      stop = selectionFinisher(document, first, { coarse, quietMs: 400 })
      changed()
      vi.advanceTimersByTime(399)
      expect(first).not.toHaveBeenCalled()
      vi.advanceTimersByTime(1)
      expect(first).toHaveBeenCalledTimes(1)
      stop()

      // Not coarse, and no pointer seen: nothing.
      const fine = vi.fn()
      stop = selectionFinisher(document, fine, { coarse: () => false })
      changed()
      vi.advanceTimersByTime(1_000)
      expect(fine).not.toHaveBeenCalled()
      // The remover also drops a pending quiet finish.
      const later = vi.fn()
      stop()
      stop = selectionFinisher(document, later, { coarse: () => true })
      changed()
      stop()
      stop = undefined
      vi.advanceTimersByTime(1_000)
      expect(later).not.toHaveBeenCalled()
    })
  })
})
