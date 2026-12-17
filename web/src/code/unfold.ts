// Opening folded code for a comment (design D15): a comment's highlight inside
// folded lines never shows, so after painting, each fold a highlight touches
// is told to open. Opening changes no text, so the ranges stay valid.

/** The event a fold wrapper (`[data-ao-fold]`) opens on, as it does on `beforematch`. */
export const UNFOLD_EVENT = 'ao-unfold'

/** Dispatches `ao-unfold` on each `[data-ao-fold]` element under `root` that a range touches. */
export function unfoldTouched(root: ParentNode, ranges: readonly Range[]): void {
  if (ranges.length === 0) return
  for (const fold of root.querySelectorAll('[data-ao-fold]')) {
    if (ranges.some((range) => range.intersectsNode(fold))) fold.dispatchEvent(new Event(UNFOLD_EVENT))
  }
}
