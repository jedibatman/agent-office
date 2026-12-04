// The one search rule, shared by the page list and the finder: every word
// typed must appear somewhere in the page's title, id or owner label,
// ignoring case and accents.

/** Folds text for matching: accents removed, lower case. */
export function normalise(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
}

/**
 * Whether every word of `query` is a substring of the fields joined by
 * spaces (so no word matches across two fields). An empty query matches all.
 */
export function matches(query: string, fields: readonly string[]): boolean {
  const words = normalise(query).split(/\s+/).filter((w) => w !== '')
  if (words.length === 0) return true
  const haystack = normalise(fields.join(' '))
  return words.every((w) => haystack.includes(w))
}
