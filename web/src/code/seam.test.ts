// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const SRC = fileURLToPath(new URL('..', import.meta.url))
const NOTICES = fileURLToPath(new URL('../../../THIRD-PARTY-NOTICES.md', import.meta.url))

/** `web/src/**\/*.{ts,vue}`, without tests. */
function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return sources(path)
    if (!/\.(ts|vue)$/.test(entry.name) || /\.test\./.test(entry.name)) return []
    return [path]
  })
}

/** Static imports, re-exports and dynamic imports of Shiki's packages. */
const SHIKI = /(?:\bfrom\s*|\bimport\s*\(\s*|\bimport\s+)['"](?:shiki(?:\/[^'"]*)?|@shikijs\/[^'"]*)['"]/

describe('the highlighter seam', () => {
  it('only_the_adapter_imports_shiki', () => {
    const files = sources(SRC).map((f) => relative(SRC, f))
    expect(files).toContain(join('code', 'shiki.ts'))
    expect(files).toContain(join('code', 'highlight.ts'))
    const importers = files.filter((f) => SHIKI.test(readFileSync(join(SRC, f), 'utf8')))
    expect(importers).toEqual([join('code', 'shiki.ts')])
    // The pattern catches each form.
    for (const line of [
      "import { createHighlighterCore } from 'shiki/core'",
      "export * from 'shiki'",
      "await import('shiki/wasm')",
      'import("@shikijs/langs/rust")',
      "import 'shiki/themes/x.mjs'",
    ]) {
      expect(SHIKI.test(line), line).toBe(true)
    }
    expect(SHIKI.test("import { highlightCode } from './highlight'")).toBe(false)
  })

  it('notices_name_oniguruma_and_vscode_oniguruma', () => {
    const notices = readFileSync(NOTICES, 'utf8')
    const section = notices.split('## Embedded Components')[1]?.split('\n## ')[0] ?? ''
    expect(section).toMatch(/^\| oniguruma \| [^|]+ \| BSD-2-Clause \| @shikijs\/engine-oniguruma \d+\.\d+\.\d+ \|$/m)
    expect(section).toMatch(/^\| vscode-oniguruma \| [^|]+ \| MIT \| @shikijs\/engine-oniguruma \d+\.\d+\.\d+ \|$/m)
    // Oniguruma's own notice, with BSD-2-Clause's two conditions.
    expect(notices).toContain('K.Kosako')
    expect(notices).toContain('1. Redistributions of source code must retain the above copyright')
    expect(notices).toContain('2. Redistributions in binary form must reproduce the above copyright')
    expect(notices).toContain('VS Code Oniguruma Bindings')
    expect(notices).toMatch(/^Used by [^\n]*`oniguruma` /m)
    expect(notices).toMatch(/^Used by [^\n]*`vscode-oniguruma` /m)
  })
})
