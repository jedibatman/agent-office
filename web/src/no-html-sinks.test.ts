// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const SRC = fileURLToPath(new URL('.', import.meta.url))

/** Every way agent text could become markup or code. */
const SINKS: [string, RegExp][] = [
  ['v-html', /\bv-html\b/],
  ['innerHTML', /\binnerHTML\b/],
  ['outerHTML', /\bouterHTML\b/],
  ['insertAdjacentHTML', /\binsertAdjacentHTML\b/],
  ['document.write', /\bdocument\s*\.\s*write(ln)?\b/],
  ['eval(', /\beval\s*\(/],
  ['new Function', /\bnew\s+Function\b/],
  ['template: option', /\btemplate\s*:/],
  ['vue.esm-bundler', /vue\.esm-bundler/],
  ['srcdoc', /\bsrcdoc\b/i],
  ['setHTMLUnsafe', /\bsetHTMLUnsafe\b/],
  ['parseHTMLUnsafe', /\bparseHTMLUnsafe\b/],
  ['createContextualFragment', /\bcreateContextualFragment\b/],
  ['parseFromString', /\bparseFromString\b/],
  ['codeToHtml', /\bcodeToHtml\b/],
  ['codeToHast', /\bcodeToHast\b/],
  ['createObjectURL', /\bcreateObjectURL\b/],
]

/** The only files that may set a link or source attribute, by path under `web/src`. */
const LINK_DRAWERS = [join('text', 'SafeLink.ts'), join('text', 'tokens.ts')]

/**
 * The report sanitiser names the link attribute in DOMPurify's allow-list,
 * and reads and removes it on an element DOMPurify has kept (dropping links
 * that aren't external, and the attribute on anything but a link). Those
 * three uses, each exactly once, and no other, are allowed there.
 */
const SANITISER = join('report', 'sanitize.ts')
const SANITISER_LINK_USES = ["'href', 'title'", "a.getAttribute('href')", "a.removeAttribute('href')"]

/**
 * `href` or `src` anywhere else: an attribute, a binding, a render-function
 * prop or `setAttribute`. In a component, `<SafeLink :href="…">` passes the
 * URL to SafeLink and is allowed.
 */
function linkAttributes(path: string, text: string): string[] {
  if (LINK_DRAWERS.includes(path)) return []
  let rest = path.endsWith('.vue') ? text.replace(/(<SafeLink\b[^>]*?)\s:href="[^"]*"/g, '$1') : text
  if (path === SANITISER) {
    if (SANITISER_LINK_USES.some((use) => rest.split(use).length !== 2)) return ['href use in sanitize.ts not exactly once']
    rest = SANITISER_LINK_USES.reduce((t, use) => t.split(use).join(''), rest)
  }
  return /\b(?:href|src)\b/i.test(rest) ? ['href or src outside SafeLink.ts and tokens.ts'] : []
}

/** `web/src/**\/*.{ts,vue}`, without tests (which name the sinks). */
function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return sources(path)
    if (!/\.(ts|vue)$/.test(entry.name) || /\.test\./.test(entry.name)) return []
    return [path]
  })
}

function scan(text: string): string[] {
  return SINKS.filter(([, re]) => re.test(text)).map(([name]) => name)
}

describe('HTML sinks', () => {
  it('web_src_has_no_html_sinks', () => {
    const files = sources(SRC)
    const names = files.map((f) => relative(SRC, f))
    // The scan reaches the code that draws agent data.
    expect(names).toEqual(expect.arrayContaining(['main.ts', 'App.vue', join('text', 'tokens.ts'), join('pages', 'Options.vue')]))
    expect(names.some((n) => n.includes('.test.'))).toBe(false)
    const found = files.flatMap((f) => {
      const text = readFileSync(f, 'utf8')
      return [...scan(text), ...linkAttributes(relative(SRC, f), text)].map((sink) => `${relative(SRC, f)}: ${sink}`)
    })
    expect(found).toEqual([])
    // The patterns do catch each sink.
    const samples = [
      '<div v-html="x">',
      'el.innerHTML = x',
      'el.outerHTML',
      'el.insertAdjacentHTML("beforeend", x)',
      'document.write(x)',
      'eval (x)',
      'new Function("x")',
      'defineComponent({ template: "<p/>" })',
      "import 'vue/dist/vue.esm-bundler.js'",
      '<iframe srcdoc="x">',
      'el.setHTMLUnsafe(x)',
      'Document.parseHTMLUnsafe(x)',
      'range.createContextualFragment(x)',
      'new DOMParser().parseFromString(x, "text/html")',
      'highlighter.codeToHtml(code, options)',
      'codeToHast(code, options)',
      'URL.createObjectURL(blob)',
    ]
    expect(samples.map((s) => scan(s).length)).toEqual(samples.map(() => 1))
    // The link rule: only SafeLink's own prop is allowed outside the two drawers.
    expect(linkAttributes('X.vue', '<SafeLink class="a" :href="row.url">x</SafeLink>')).toEqual([])
    for (const bad of ['<a :href="x">', '<a href="x">', '<img :src="x">', '<a v-bind:href="x">', "<SafeLink :href=\"a\" /><a :href='b'>"]) {
      expect(linkAttributes('X.vue', bad)).toHaveLength(1)
    }
    for (const bad of ["h('a', { href: x })", "el.setAttribute('src', x)", 'el.href = x']) {
      expect(linkAttributes('x.ts', bad)).toHaveLength(1)
    }
    expect(linkAttributes(join('text', 'tokens.ts'), "h('a', { href })")).toEqual([])
    // Only those two files are exempt: a file of the same name elsewhere is not.
    for (const stray of ['tokens.ts', join('pages', 'tokens.ts'), join('text', 'Markdown.ts'), join('report', 'SafeLink.ts')]) {
      expect(linkAttributes(stray, "h('a', { href })")).toHaveLength(1)
    }
    // The sanitiser's three uses pass there, and nothing else does.
    expect(linkAttributes(SANITISER, SANITISER_LINK_USES.join('\n'))).toEqual([])
    expect(linkAttributes('sanitize.ts', SANITISER_LINK_USES.join('\n'))).toHaveLength(1)
    for (const bad of ["a.setAttribute('href', x)", "img.getAttribute('src')", 'const href = 1']) {
      expect(linkAttributes(SANITISER, [...SANITISER_LINK_USES, bad].join('\n'))).toHaveLength(1)
    }
    // Each of the three appears exactly once: a second copy, or a missing one, fails.
    for (const use of SANITISER_LINK_USES) {
      expect(linkAttributes(SANITISER, [...SANITISER_LINK_USES, use].join('\n'))).toHaveLength(1)
      expect(linkAttributes(SANITISER, SANITISER_LINK_USES.filter((u) => u !== use).join('\n'))).toHaveLength(1)
    }
  })
})
