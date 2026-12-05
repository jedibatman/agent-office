// @vitest-environment node
import { readFileSync } from 'node:fs'
import type { Plugin } from 'vite'
import { compileTemplate } from 'vue/compiler-sfc'
import { describe, expect, it } from 'vitest'
import config from '../vite.config'

/** Enough static elements in a row that Vue would stringify them when hoisting. */
const STATIC = `<div>${'<p class="x">static text</p>'.repeat(30)}</div>`

function compile(compilerOptions: object | undefined): string {
  return compileTemplate({ source: STATIC, filename: 'Static.vue', id: 'static', compilerOptions }).code
}

describe('build settings', () => {
  it('build_never_stringifies_static_templates', () => {
    // The options the build actually gives @vitejs/plugin-vue.
    const plugin = (config.plugins ?? []).flat().find((p): p is Plugin => !!p && (p as Plugin).name === 'vite:vue')
    const options = (plugin?.api as { options?: { template?: { compilerOptions?: object } } } | undefined)?.options
    const compilerOptions = options?.template?.compilerOptions
    expect(compilerOptions).toMatchObject({ hoistStatic: false })
    // Static content stays ordinary vnodes: no HTML strings through Vue's Trusted Types policy.
    expect(compile(compilerOptions)).not.toContain('createStaticVNode')
    // The check can fail: with hoisting on, the same template is stringified.
    expect(compile({ hoistStatic: true })).toContain('createStaticVNode')
  })

  it('build_inlines_no_assets', () => {
    // A data: URI is blocked by the CSP, so every asset stays a file.
    expect(config.build?.assetsInlineLimit).toBe(0)
  })

  it('build_links_svg_icons_from_assets', () => {
    // Reads the built shell, so `pnpm build` runs first.
    const html = readFileSync(new URL('../dist/index.html', import.meta.url), 'utf8')
    const icons = [...html.matchAll(/<link\b[^>]*\brel="icon"[^>]*>/g)].map((m) => m[0])
    const linked = (sizes: string) =>
      icons.some((tag) => tag.includes(`sizes="${sizes}"`) && /\bhref="\/assets\/[^"/]+\.svg"/.test(tag))
    // The full mark at any size, the small mark for 16 px, both files under /assets/.
    expect(linked('any')).toBe(true)
    expect(linked('16x16')).toBe(true)
  })
})
