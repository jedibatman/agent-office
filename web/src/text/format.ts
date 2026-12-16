// Dates and times as the UI shows them, as the it-pages kit does: m/d/yyyy,
// and m/d/yyyy h:mm am/pm.

/** `YYYY-MM-DD` as `m/d/yyyy`, read as written (no time zone); anything else as given. */
export function shortDate(ymd: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(ymd)
  return m ? `${Number(m[2])}/${Number(m[3])}/${m[1]}` : ymd
}

/** Epoch ms as the local date, `m/d/yyyy`. */
export function localDate(ms: number): string {
  const d = new Date(ms)
  return `${d.getMonth() + 1}/${d.getDate()}/${d.getFullYear()}`
}

/** A timestamp (ISO text or epoch ms) as local `m/d/yyyy h:mm am`; text that isn't a time as given. */
export function shortTime(when: string | number): string {
  const d = new Date(when)
  if (Number.isNaN(d.getTime())) return String(when)
  return `${d.getMonth() + 1}/${d.getDate()}/${d.getFullYear()} ${clock(d)}`
}

/** Epoch ms as the local time of day, `h:mm am`. */
export function clockTime(ms: number): string {
  return clock(new Date(ms))
}

function clock(d: Date): string {
  const hours = d.getHours()
  const minutes = String(d.getMinutes()).padStart(2, '0')
  return `${hours % 12 || 12}:${minutes} ${hours < 12 ? 'am' : 'pm'}`
}
