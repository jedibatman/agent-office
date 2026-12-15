// The one place agent HTML is drawn: a report body, sanitised by DOMPurify
// into an inert DOM fragment for a shadow root. DOMPurify is the only HTML
// parser in the UI. Under the CSP's Trusted Types rule it parses through its
// own `dompurify` policy, which it creates on first use; this module keeps the
// one DOMPurify instance in the app, so that policy is created once.
//
// The sink scan allows this file exactly three uses of the link attribute,
// each once: naming it in the allow-list, and reading and removing it on an
// element DOMPurify has kept. Nothing here sets a link or a source.

import DOMPurify from 'dompurify'
import { safeHref } from '../text/links'

/** The tags a report may keep (add-browser-ui D10). */
const ALLOWED_TAGS = [
  'p', 'br', 'hr', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'ul', 'ol', 'li', 'blockquote', 'pre', 'code',
  'em', 'strong', 'b', 'i', 'u', 's', 'del', 'ins', 'sub', 'sup', 'a', 'table', 'thead', 'tbody', 'tfoot',
  'tr', 'th', 'td', 'caption', 'dl', 'dt', 'dd', 'details', 'summary', 'kbd', 'mark', 'small', 'span',
  'div', 'img',
]

/** The attributes a report may keep. No source attribute: an image has nothing to load, and is replaced by its alt text. */
const ALLOWED_ATTR = ['href', 'title', 'alt', 'colspan', 'rowspan', 'start']

/**
 * A loopback host as the URL parser writes it: 127.0.0.0/8 (which also
 * covers short and numeric spellings), 0.0.0.0, `localhost` and any
 * `.localhost` name, `[::1]`, `[::]`, and the IPv4-mapped and
 * IPv4-compatible forms of 127.0.0.0/8 and 0.0.0.0.
 */
function isLoopback(hostname: string): boolean {
  const host = hostname.toLowerCase().replace(/\.$/, '')
  return (
    /^127\.\d+\.\d+\.\d+$/.test(host) ||
    host === '0.0.0.0' ||
    host === 'localhost' ||
    host.endsWith('.localhost') ||
    host === '[::1]' ||
    host === '[::]' ||
    /^\[::(?:ffff:)?(?:7f[0-9a-f]{2}:[0-9a-f]{1,4}|0:0)\]$/.test(host)
  )
}

/**
 * A report link survives only if it is absolute http, https or mailto, and
 * external: not this site and not a loopback host, so a report can't point
 * at the pairing route or the API.
 */
function externalLink(raw: string | null): string | null {
  const link = safeHref(raw)
  if (link === null) return null
  if (/^mailto:/i.test(link)) return link
  let url: URL
  try {
    url = new URL(link)
  } catch {
    return null
  }
  if (url.origin === location.origin || isLoopback(url.hostname)) return null
  return link
}

// `a` is every element DOMPurify has kept: only a link keeps a link
// attribute, and only an external one; any other element loses it.
DOMPurify.addHook('afterSanitizeAttributes', (node) => {
  const a = node as Element
  if (node.nodeName === 'A' && externalLink(a.getAttribute('href')) !== null) {
    a.setAttribute('target', '_blank')
    a.setAttribute('rel', 'noopener noreferrer')
    return
  }
  a.removeAttribute('href')
})

/** The spec text of each chart host, kept out of the DOM (add-report-charts D2). */
const chartSpecs = new WeakMap<Element, string>()

/** The chart spec text of a chart host `sanitizeReport` made; undefined for any other element. */
export function chartSpecText(host: Element): string | undefined {
  return chartSpecs.get(host)
}

export interface SanitizeOptions {
  /** Draw chart blocks: on for Markdown reports only. Off by default. */
  charts?: boolean
}

/**
 * `html` sanitised into a DOM fragment, never a string: the allow-list
 * above, no data or ARIA attributes, links kept only when external, and
 * each image replaced by its alt text.
 *
 * With `charts` on, each chart block (a `pre` whose child `code` has exactly
 * the class `language-chart`, as the service renders a Markdown block whose
 * info string's first word is `chart`) becomes an empty
 * `<div data-ao-chart>` host, made here, whose spec text `chartSpecText`
 * returns. Blocks are noted by element while DOMPurify walks the tree, not
 * by an attribute, so agent markup can't mark a host of its own.
 */
export function sanitizeReport(html: string, options: SanitizeOptions = {}): DocumentFragment {
  const marked = new Set<Element>()
  // DOMPurify visits a `pre` before its `code`, and calls this before it strips the `class`.
  const markChartBlock = (node: Element): void => {
    const pre = node.parentElement
    if (node.nodeName === 'CODE' && pre?.nodeName === 'PRE' && node.getAttribute('class') === 'language-chart') marked.add(pre)
  }
  if (options.charts) DOMPurify.addHook('beforeSanitizeAttributes', markChartBlock)
  let fragment: unknown
  try {
    fragment = DOMPurify.sanitize(html, {
      ALLOWED_TAGS,
      ALLOWED_ATTR,
      ALLOW_DATA_ATTR: false,
      ALLOW_ARIA_ATTR: false,
      RETURN_DOM_FRAGMENT: true,
    })
  } finally {
    // This call's hook only: the next report, or an HTML one, marks nothing.
    if (options.charts) DOMPurify.removeHook('beforeSanitizeAttributes', markChartBlock)
  }
  // Without a DOM DOMPurify hands back its input; never draw that.
  if (!(fragment instanceof DocumentFragment)) throw new Error('DOMPurify cannot sanitise in this browser')
  // After DOMPurify has finished walking the tree, so it changes nothing under it.
  for (const img of [...fragment.querySelectorAll('img')]) {
    img.replaceWith(img.getAttribute('alt') ?? '')
  }
  // DOMPurify moves the nodes it walked into the fragment, so a noted block is there unless it went with its parent.
  for (const pre of marked) {
    if (!fragment.contains(pre)) continue
    const host = document.createElement('div')
    host.setAttribute('data-ao-chart', '')
    chartSpecs.set(host, pre.textContent ?? '')
    pre.replaceWith(host)
  }
  return fragment
}
