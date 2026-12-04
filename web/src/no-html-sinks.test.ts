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
]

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
    expect(names).toEqual(expect.arrayContaining(['main.ts', 'App.vue', join('text', 'Markdown.ts'), join('pages', 'Options.vue')]))
    expect(names.some((n) => n.includes('.test.'))).toBe(false)
    const found = files.flatMap((f) => scan(readFileSync(f, 'utf8')).map((sink) => `${relative(SRC, f)}: ${sink}`))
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
    ]
    expect(samples.map((s) => scan(s).length)).toEqual(samples.map(() => 1))
  })
})
