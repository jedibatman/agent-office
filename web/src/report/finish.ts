// When a selection is finished (add-comment-popover D2, D24). The Comment
// control shows only then, never mid-drag: a mouse or pen selection finishes
// on its pointer up, and a keyboard one (caret browsing) on a key up while no
// pointer is down and Shift isn't held, so a selection grown with Shift and
// the arrows finishes once, when Shift goes up. Touch sends no pointer up
// for a selection: a long press ends in pointer cancel, and a handle drag
// sends no pointer events at all. So a selection whose last pointer was
// touch, or, with no pointer seen, one on a coarse-pointer device, finishes
// once `selectionchange` has been quiet for a while.

/** How long a touch selection must go unchanged to count as finished (D24). */
const QUIET_MS = 400

type Kind = 'mouse' | 'touch'

/**
 * Calls `onFinish` on a mouse or pen `pointerup`, on `keyup` while no pointer
 * is down and Shift isn't held, and, when the last pointer was touch or none was seen and
 * `coarse()` holds, once `selectionchange` has been quiet for `quietMs`
 * (default 400). Returns a remover.
 */
export function selectionFinisher(
  doc: Document,
  onFinish: () => void,
  options: { quietMs?: number; coarse?: () => boolean } = {},
): () => void {
  const quietMs = options.quietMs ?? QUIET_MS
  const coarse = options.coarse ?? (() => false)
  /** The kind of the last pointer pressed, pen counted as mouse. */
  let last: Kind | undefined
  /** A mouse or pen button is down. */
  let down = false
  let timer: ReturnType<typeof setTimeout> | undefined

  const kindOf = (e: Event): Kind => ((e as PointerEvent).pointerType === 'touch' ? 'touch' : 'mouse')

  function quiet(): void {
    if (timer !== undefined) clearTimeout(timer)
    timer = undefined
  }

  function onDown(e: Event): void {
    last = kindOf(e)
    if (last === 'mouse') {
      down = true
      quiet()
    }
  }

  function onUp(e: Event): void {
    if (kindOf(e) !== 'mouse') return
    down = false
    onFinish()
  }

  function onCancel(e: Event): void {
    if (kindOf(e) === 'mouse') down = false
  }

  /** A key let go while Shift is still held is a step of a keyboard selection; it finishes once Shift goes up. */
  function onKeyUp(e: Event): void {
    if (!down && !(e as KeyboardEvent).shiftKey) onFinish()
  }

  function onChange(): void {
    if (down || !(last === 'touch' || (last === undefined && coarse()))) return
    quiet()
    timer = setTimeout(() => {
      timer = undefined
      if (!down) onFinish()
    }, quietMs)
  }

  const listeners: [string, (e: Event) => void][] = [
    ['pointerdown', onDown],
    ['pointerup', onUp],
    ['pointercancel', onCancel],
    ['keyup', onKeyUp],
    ['selectionchange', onChange],
  ]
  // Captured, so a control that stops a pointer event's bubbling still finishes the selection.
  for (const [type, fn] of listeners) doc.addEventListener(type, fn, true)
  return () => {
    quiet()
    for (const [type, fn] of listeners) doc.removeEventListener(type, fn, true)
  }
}
