// Keeps the pinned block on top (reload-after-update D2). The block is a
// popover, since comment cards, compose boxes and page previews are, and the
// top layer draws the last one shown over the others whatever their
// `z-index`. So each time another popover opens, the block is hidden and
// shown again in one step, which puts it last and draws nothing in between.
//
// It is put off while focus is in the block, which hiding would drop, until
// focus leaves; and while a modal dialog is open, which the block would cover
// without taking a press, until the last one closes. A dialog taken from the
// page while open fires no `close`, so what was put off is looked at again
// after each screen change (`recheck`).

/** Shows `block`, a `popover="manual"`, and keeps it over every other popover. */
export function keepOnTop(block: HTMLElement): { recheck(): void; stop(): void } {
  /** Another popover has opened over the block since it was last raised. */
  let covered = false

  function raise(): void {
    if (!covered || block.contains(document.activeElement) || document.querySelector('dialog:modal')) return
    covered = false
    block.hidePopover()
    block.showPopover()
  }

  function onToggle(e: Event): void {
    const el = e.target
    if ((e as ToggleEvent).newState !== 'open' || el === block || !(el instanceof Element) || !el.matches('[popover]')) return
    covered = true
    raise()
  }

  /** During a `focusout` nothing has focus yet, unless it is the window that lost it. */
  function onFocusOut(e: FocusEvent): void {
    if (!(e.relatedTarget instanceof Node && block.contains(e.relatedTarget))) raise()
  }

  block.showPopover()
  // Captured: neither event bubbles.
  document.addEventListener('toggle', onToggle, true)
  document.addEventListener('close', raise, true)
  block.addEventListener('focusout', onFocusOut)
  return {
    recheck: raise,
    stop() {
      document.removeEventListener('toggle', onToggle, true)
      document.removeEventListener('close', raise, true)
      block.removeEventListener('focusout', onFocusOut)
    },
  }
}
