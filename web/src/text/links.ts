// The one rule for every link drawn from agent data: absolute http, https
// and mailto only. Vue binds link attributes as given and filters nothing, so
// SafeLink.ts and Markdown.ts, the only places that set them, use this.

/** `http:` and `https:` need `//`: without it the browser reads the rest as a path on this site. */
const ALLOWED = /^(?:https?:\/\/|mailto:)/i

/** The URL unchanged if it starts with `http://`, `https://` or `mailto:` (any case), else null. */
export function safeHref(url: unknown): string | null {
  return typeof url === 'string' && ALLOWED.test(url) ? url : null
}
