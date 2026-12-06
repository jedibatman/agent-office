import { type Ref, readonly, ref } from 'vue'

/** How the held list draws its pages: the table or the card grid. */
export type Layout = 'list' | 'cards'

/** Where this browser keeps the choice (design.md Global Constraints). */
export const LAYOUT_KEY = 'ao-layout'

/**
 * The kept choice. Anything but `cards` (nothing kept, an unknown value, or
 * a storage that won't answer) reads as `list`, so a first visit gets the table.
 */
export function readLayout(): Layout {
  try {
    return localStorage.getItem(LAYOUT_KEY) === 'cards' ? 'cards' : 'list'
  } catch {
    return 'list'
  }
}

// Read once at app start and shared by both views. Another tab's change
// shows here on the next load, never live: no screen changes without its
// own input.
const current = ref<Layout>(readLayout())

/** The layout in use. Change it with `setLayout`. */
export const layout: Readonly<Ref<Layout>> = readonly(current)

/** Uses `next` and keeps it; a storage that won't take it keeps it for this tab only. */
export function setLayout(next: Layout): void {
  if (current.value === next) return
  current.value = next
  try {
    localStorage.setItem(LAYOUT_KEY, next)
  } catch {
    // Private mode or a full storage: the choice lasts until the tab closes.
  }
}
