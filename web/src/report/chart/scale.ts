// Scales and ticks for chart axes. Pure numbers: no DOM, no measuring.

export interface Ticks {
  /** Tick values, ascending; the first is at or below the low end, the last at or above the high end. */
  ticks: number[]
  /** The distance between ticks: 1, 2 or 5 × 10ⁿ. */
  step: number
}

/** Maps `d0..d1` onto `r0..r1` in a straight line. A flat domain maps to the middle of the range. */
export function linearScale(d0: number, d1: number, r0: number, r1: number): (v: number) => number {
  const span = d1 - d0
  if (span === 0 || !Number.isFinite(span)) return () => (r0 + r1) / 2
  return (v) => r0 + ((v - d0) / span) * (r1 - r0)
}

/** Maps `d0..d1` (both above zero) onto `r0..r1` by powers of ten. Values at or below zero map to `NaN`. */
export function logScale(d0: number, d1: number, r0: number, r1: number): (v: number) => number {
  const inner = linearScale(Math.log10(d0), Math.log10(d1), r0, r1)
  return (v) => (v > 0 ? inner(Math.log10(v)) : Number.NaN)
}

/** Decimal digits a step needs: 0.25 → 2, 0.5 → 1, 1000 → 0. */
function decimalsOf(step: number, unitPower = 0): number {
  if (!Number.isFinite(step) || step === 0) return 0
  const [mantissa = '', exponent = '0'] = Math.abs(step).toExponential().split('e')
  const fraction = mantissa.split('.')[1]?.length ?? 0
  // Counted from the digits, not by dividing, so a step in thousands or
  // millions carries no floating-point dust.
  return Math.min(100, Math.max(0, fraction - Number(exponent) + unitPower))
}

/** `n` rounded to `decimals` places, without floating-point dust or -0. */
function tidy(n: number, decimals: number): number {
  return Number(n.toFixed(decimals)) + 0
}

/**
 * "Nice" ticks covering `lo..hi`: the step is 1, 2 or 5 × 10ⁿ, picked so the
 * tick count is nearest `count`. Reversed, flat or unusable ranges still give
 * at least two ticks.
 */
export function niceTicks(lo: number, hi: number, count: number): Ticks {
  if (!Number.isFinite(lo) || !Number.isFinite(hi)) [lo, hi] = [0, 1]
  if (lo > hi) [lo, hi] = [hi, lo]
  if (lo === hi) {
    const pad = lo === 0 ? 1 : Math.abs(lo) / 2
    ;[lo, hi] = [lo - pad, hi + pad]
  }
  const target = Math.max(2, Math.round(Number.isFinite(count) ? count : 2))
  const power = 10 ** Math.floor(Math.log10((hi - lo) / (target - 1)))
  let best: { step: number; first: number; last: number } | undefined
  let bestMiss = Infinity
  for (const lead of [1, 2, 5, 10]) {
    const step = tidy(lead * power, decimalsOf(power))
    // Past what a double or `toFixed` can step through: fall back below.
    if (!(step > 0) || !Number.isFinite(step)) continue
    const first = Math.floor(lo / step)
    const last = Math.ceil(hi / step)
    const miss = Math.abs(last - first + 1 - target)
    // On a tie the smaller step (more ticks) wins: it was tried first.
    if (miss < bestMiss) [best, bestMiss] = [{ step, first, last }, miss]
  }
  if (!best) return { ticks: [lo, hi], step: hi - lo }
  const { step, first, last } = best
  const decimals = decimalsOf(step)
  const ticks: number[] = []
  for (let i = first; i <= last; i++) ticks.push(tidy(i * step, decimals))
  return { ticks, step }
}

/**
 * Log ticks covering `lo..hi`: each power of ten from the one at or below
 * `lo` to the one at or above `hi`, with 2 and 5 between them when that spans
 * fewer than 3 decades, and skipping decades past 10 so there are at most
 * about 11. Values at or below zero, or a single power, give one decade.
 */
export function logTicks(lo: number, hi: number): number[] {
  if (!(lo > 0) || !Number.isFinite(lo)) lo = hi > 0 && Number.isFinite(hi) ? hi : 1
  if (!(hi > 0) || !Number.isFinite(hi)) hi = lo
  if (lo > hi) [lo, hi] = [hi, lo]
  const from = Math.floor(Math.log10(lo))
  let to = Math.ceil(Math.log10(hi))
  if (to === from) to = from + 1
  const decades = to - from
  const leads = decades < 3 ? [1, 2, 5] : [1]
  const every = Math.ceil(decades / 10)
  const ticks: number[] = []
  let e = from
  for (; e < to; e += every) for (const lead of leads) ticks.push(Number(`${lead}e${e}`))
  // The last decade may overshoot `hi` when decades are skipped; never past
  // the largest finite power.
  ticks.push(Number(`1e${Math.min(e, 308)}`))
  return ticks
}

/**
 * A tick label: as many decimals as the step needs, and compact (12K) from
 * 10,000. Log ticks pass their own value as the step. `locale` defaults to
 * the browser's.
 */
export function formatTick(value: number, step: number, locale?: string): string {
  const decimals = decimalsOf(step)
  const v = tidy(value, decimals)
  if (Math.abs(v) >= 10_000) {
    // Compact units are thousands; the decimals are what the step needs in those units.
    // Trillions are the largest compact unit.
    const unitPower = Math.min(12, 3 * Math.floor(Math.log10(Math.abs(v)) / 3))
    const digits = decimalsOf(step, unitPower)
    const compact = new Intl.NumberFormat(locale, {
      notation: 'compact',
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    })
    return compact.format(v)
  }
  return new Intl.NumberFormat(locale, {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(v)
}
