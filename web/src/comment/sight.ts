// Whether an answer in a thread card can be read where it is now
// (add-comments-everywhere D22). An open card isn't enough: it scrolls away
// with its text, scrolls inside, and can be under a dialog or another card.

import { topInset } from '../top/inset'

/** Where the row is looked for under what covers it: three points across, three down. */
const STEPS = [1 / 6, 1 / 2, 5 / 6]

/**
 * Whether at least half of `row`, or enough of it to fill half its card or
 * sheet below the thread's top line, shows inside both that and the window
 * below the pinned top bar, with nothing over most of what shows, in a tab
 * that is itself in view.
 */
export function inSight(row: Element): boolean {
  const card = row.closest('.comment-sheet') ?? row.closest('.thread-card')
  if (!card || document.visibilityState !== 'visible') return false
  const [r, c] = [row.getBoundingClientRect(), card.getBoundingClientRect()]
  // The thread's top line stays over its entries as they scroll (simplify-comment-threads D5): what counts is below it.
  const line = row.closest('.thread-card-thread')?.querySelector('.thread-card-head')?.getBoundingClientRect()
  const from = Math.max(c.top, line?.bottom ?? c.top)
  const top = Math.max(r.top, from, topInset())
  const left = Math.max(r.left, c.left, 0)
  const height = Math.min(r.bottom, c.bottom, window.innerHeight) - top
  const width = Math.min(r.right, c.right, window.innerWidth) - left
  // The room is the card's less the line, wherever the line is now: in a hover card a later thread's can start far down.
  const room = c.height - (line?.height ?? 0)
  if (height <= 0 || width <= 0 || height < Math.min(r.height, room) / 2) return false
  const points = STEPS.flatMap((x) => STEPS.map((y) => document.elementFromPoint(left + width * x, top + height * y)))
  return points.filter((el) => row.contains(el)).length > points.length / 2
}
