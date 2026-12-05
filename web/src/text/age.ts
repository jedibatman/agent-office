// How long ago something changed, in a few words.

const MINUTE_MS = 60_000
const HOUR_MS = 60 * MINUTE_MS
const DAY_MS = 24 * HOUR_MS
/** From this age on, the date is shown instead. */
const DATE_FROM_MS = 14 * DAY_MS

/**
 * The age of `ms` at `now`: "just now" under a minute, then whole minutes,
 * hours and days ("5 min ago", "3 h ago", "2 d ago"), rounded down, and from
 * 14 days the local date as m/d/yyyy. A time ahead of `now` reads "just now".
 */
export function ageText(ms: number, now: number): string {
  const age = now - ms
  if (age < MINUTE_MS) return 'just now'
  if (age < HOUR_MS) return `${Math.floor(age / MINUTE_MS)} min ago`
  if (age < DAY_MS) return `${Math.floor(age / HOUR_MS)} h ago`
  if (age < DATE_FROM_MS) return `${Math.floor(age / DAY_MS)} d ago`
  const d = new Date(ms)
  return `${d.getMonth() + 1}/${d.getDate()}/${d.getFullYear()}`
}
