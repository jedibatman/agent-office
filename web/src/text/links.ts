// The one rule for every link drawn from agent data: http, https and mailto
// only, absolute only. Vue sets `href` as given and filters nothing, so every
// `:href` and `:src` binding goes through `safeHref`.

const ALLOWED = /^(?:https?|mailto):/i

/** The URL unchanged if it starts with `http:`, `https:` or `mailto:` (any case), else null. */
export function safeHref(url: unknown): string | null {
  return typeof url === 'string' && ALLOWED.test(url) ? url : null
}
