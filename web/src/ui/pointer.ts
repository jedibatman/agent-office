// Whether a pointer move is the person's. The browser also sends a move
// when the layout shifts under a still pointer (a row or tile sliding in
// under it); that one comes at the last place seen, so it isn't counted.

/**
 * Where the pointer last moved, anywhere, in screen pixels. Heard on the
 * document as the move bubbles up, so a control's own handler still sees
 * the place before this move.
 */
let lastMove: { x: number; y: number } | undefined
let tracking = false

/** Starts following the pointer; call it before the first `realMove` check. */
export function trackPointer(): void {
  if (tracking) return
  tracking = true
  document.addEventListener('pointermove', (e) => {
    lastMove = { x: e.screenX, y: e.screenY }
  })
}

/** A move to a new screen position, not one the browser sent because the layout moved. */
export function realMove(e: PointerEvent): boolean {
  return lastMove?.x !== e.screenX || lastMove.y !== e.screenY
}
