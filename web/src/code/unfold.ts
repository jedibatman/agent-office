// Opening folded code for a comment (design D15): a comment's highlight inside
// folded lines never shows, so after painting, each fold a highlight touches
// is told to open. Opening changes no text, so the ranges stay valid.

/** The event a fold wrapper (`[data-ao-fold]`) opens on, as it does on `beforematch`. */
export const UNFOLD_EVENT = 'ao-unfold'

/**
 * Whether `range` covers any of `fold`'s text. `Range.intersectsNode` alone
 * is true for a range that only meets the fold at its edge (ending at offset 0
 * of its first text), which would open folded lines the comment doesn't reach.
 */
function coversText(range: Range, fold: Element): boolean {
  if (!range.intersectsNode(fold)) return false
  const part = fold.ownerDocument.createRange()
  part.selectNodeContents(fold)
  if (range.compareBoundaryPoints(Range.START_TO_START, part) > 0) part.setStart(range.startContainer, range.startOffset)
  if (range.compareBoundaryPoints(Range.END_TO_END, part) < 0) part.setEnd(range.endContainer, range.endOffset)
  return part.toString() !== ''
}

/**
 * Dispatches `ao-unfold` on each `[data-ao-fold]` element under `root` whose
 * text a range covers. Says whether one of them was closed, so that the page
 * is about to be drawn anew.
 */
export function unfoldTouched(root: ParentNode, ranges: readonly Range[]): boolean {
  let closed = false
  if (ranges.length === 0) return closed
  for (const fold of root.querySelectorAll('[data-ao-fold]')) {
    if (!ranges.some((range) => coversText(range, fold))) continue
    closed ||= fold.hasAttribute('hidden')
    fold.dispatchEvent(new Event(UNFOLD_EVENT))
  }
  return closed
}
