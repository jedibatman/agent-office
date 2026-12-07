// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs'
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

  it('no_rule_sets_both_translate_and_transform', () => {
    // The CSS minifier folds `translate` into `transform` when one rule has both,
    // which dropped the checkbox tick's centring and moved the switch knob twice.
    const css = readFileSync(new URL('./app.css', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
    const both = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
      .filter(([, , body]) => /(^|;)\s*translate\s*:/.test(body) && /(^|;)\s*transform\s*:/.test(body))
      .map(([, selector]) => selector.trim())
    expect(both).toEqual([])
  })

  it('built_css_keeps_control_marks_in_place', () => {
    // Reads the built CSS, so `pnpm build` runs first.
    const dir = new URL('../dist/assets/', import.meta.url)
    const css = readdirSync(dir)
      .filter((name) => name.endsWith('.css'))
      .map((name) => readFileSync(new URL(name, dir), 'utf8'))
      .join('\n')
    const rules = (selector: string) =>
      [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
        .filter(([, sel]) => sel.split(',').some((s) => s.trim() === selector))
        .map(([, , body]) => body)
    // The tick is moved back by half its size, so it sits in the middle of the box.
    expect(rules('input[type=checkbox]:checked:before').some((body) => /translate\(-50%/.test(body))).toBe(true)
    // The knob is moved up by half its height once, by the base rule's `translate`; the checked
    // rule only cancels the tick's turn, and adds no move of its own.
    const knob = rules('input[type=checkbox].switch:checked:before').join(';')
    expect(knob).toMatch(/transform:none/)
    expect(knob).not.toMatch(/translate/)
    expect(rules('input[type=checkbox].switch:before').join(';')).toMatch(/translate:0 -50%/)
  })
})
