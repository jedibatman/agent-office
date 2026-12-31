import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { expect, it } from 'vitest'
import { assetsIn, differs, ownAssets } from './build'

const shell = (script: string, style: string) =>
  `<!doctype html><head><link rel="icon" href="/assets/app-icon-X6.svg"><script type="module" crossorigin src="/assets/${script}"></script>` +
  `<link rel="modulepreload" crossorigin href="/assets/helper-C_TS3VOc.js"><link rel="stylesheet" crossorigin href="/assets/${style}"></head>`

it('names_each_script_and_style_sheet_once_in_order', () => {
  expect(assetsIn(shell('index-b-1.js', 'index-a_2.css') + shell('index-b-1.js', 'index-a_2.css'))).toEqual([
    '/assets/helper-C_TS3VOc.js',
    '/assets/index-a_2.css',
    '/assets/index-b-1.js',
  ])
})

it('a_new_style_sheet_alone_counts', () => {
  const own = assetsIn(shell('index-1.js', 'index-1.css'))
  expect(differs(own, assetsIn(shell('index-1.js', 'index-2.css')))).toBe(true)
  expect(differs(own, assetsIn(shell('index-1.js', 'index-1.css')))).toBe(false)
})

it('a_shell_without_assets_is_ignored', () => {
  const own = assetsIn(shell('index-1.js', 'index-1.css'))
  expect(assetsIn('<!doctype html><p>The web app is not built.</p>')).toEqual([])
  expect(differs(own, [])).toBe(false)
  expect(differs([], own)).toBe(false)
})

it('what_an_extension_adds_is_not_ours', () => {
  const doc = document.implementation.createHTMLDocument()
  const add = (tag: string, name: string, value: string) => {
    const el = doc.createElement(tag)
    el.setAttribute(name, value)
    doc.head.append(el)
  }
  add('script', 'src', '/assets/index-1.js')
  add('link', 'href', '/assets/index-1.css')
  add('link', 'href', 'chrome-extension://abcdefgh/assets/inject-1a2b.css')
  add('script', 'src', 'moz-extension://abcdefgh/assets/inject-1a2b.js')
  expect(ownAssets(doc)).toEqual(['/assets/index-1.css', '/assets/index-1.js'])
})

it('the_built_shell_names_what_a_document_loaded_from_it_has', () => {
  // Reads the built shell, so `pnpm build` runs first.
  const html = readFileSync(join(dirname(fileURLToPath(import.meta.url)), '../../dist/index.html'), 'utf8')
  const served = assetsIn(html)
  expect(served.some((name) => /^\/assets\/index-[\w-]+\.js$/.test(name))).toBe(true)
  expect(served.some((name) => /^\/assets\/index-[\w-]+\.css$/.test(name))).toBe(true)
  const loaded = document.implementation.createHTMLDocument()
  for (const [, tag = '', attributes = ''] of html.matchAll(/<(script|link)\b([^>]*)>/g)) {
    const el = loaded.createElement(tag)
    for (const [, name = '', value = ''] of attributes.matchAll(/([\w-]+)="([^"]*)"/g)) el.setAttribute(name, value)
    loaded.head.append(el)
  }
  expect(ownAssets(loaded)).toEqual(served)
})
