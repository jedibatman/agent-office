// @vitest-environment node
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { parse } from 'yaml'

const DESIGN_MD = fileURLToPath(new URL('../../../DESIGN.md', import.meta.url))
const THEME_CSS = fileURLToPath(new URL('../theme.css', import.meta.url))

/** Every Blueprint colour token (design.md D3). */
const TOKENS = [
  'bg',
  'surface',
  'stripe',
  'stripe-hover',
  'line',
  'control',
  'ink',
  'muted',
  'primary',
  'on-primary',
  'waiting',
  'on-waiting',
  'working',
  'on-working',
  'danger',
  'on-danger',
  'highlight',
  'bar',
  'on-bar',
  'bar-waiting',
  'mark',
  'scrim',
] as const

const MODES = ['light', 'dark'] as const
type Mode = (typeof MODES)[number]
type Palette = Record<string, string>

/** The pairs design.md D3 lists, as [foreground, background, minimum ratio]. */
const BACKGROUNDS = ['bg', 'surface', 'stripe', 'stripe-hover']
const PAIRS: [string, string, number][] = [
  ...['ink', 'muted', 'primary', 'danger'].flatMap((fg) => BACKGROUNDS.map((bg): [string, string, number] => [fg, bg, 4.5])),
  ['on-primary', 'primary', 4.5],
  ['on-waiting', 'waiting', 4.5],
  ['on-danger', 'danger', 4.5],
  ['on-working', 'working', 4.5],
  ...['ink', 'muted', 'primary', 'danger'].map((fg): [string, string, number] => [fg, 'highlight', 4.5]),
  ['on-bar', 'bar', 4.5],
  ['bar-waiting', 'bar', 4.5],
  ...['control', 'working', 'waiting'].flatMap((fg) => BACKGROUNDS.map((bg): [string, string, number] => [fg, bg, 3])),
  ['mark', 'bar', 3],
]

function frontMatter(): { version?: unknown; colors?: Record<string, unknown> } {
  const text = readFileSync(DESIGN_MD, 'utf8')
  const match = /^---\n([\s\S]*?)\n---\n/.exec(text)
  if (!match) throw new Error('DESIGN.md has no front matter')
  return parse(match[1] ?? '') as { version?: unknown; colors?: Record<string, unknown> }
}

function designPalette(mode: Mode): Palette {
  const group = frontMatter().colors?.[mode]
  if (!group || typeof group !== 'object') throw new Error(`DESIGN.md has no colors.${mode}`)
  return group as Palette
}

/** The `--ao-*` properties of one block of declarations. */
function properties(block: string): Palette {
  const found: Palette = {}
  for (const [, name = '', value = ''] of block.matchAll(/--ao-([a-z0-9-]+)\s*:\s*([^;]+);/g)) found[name] = value
  return found
}

function themePalette(mode: Mode): Palette {
  const css = readFileSync(THEME_CSS, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
  const block =
    mode === 'light'
      ? /^:root\s*\{([^}]*)\}/m.exec(css)
      : /@media\s*\(prefers-color-scheme:\s*dark\)\s*\{\s*:root\s*\{([^}]*)\}\s*\}/.exec(css)
  if (!block) throw new Error(`theme.css has no ${mode} :root block`)
  return properties(block[1] ?? '')
}

const normal = (value: string | undefined) => (value ?? '').trim().toLowerCase().replace(/\s+/g, ' ')

/** WCAG relative luminance of a `#RRGGBB` colour. */
function luminance(hex: string | undefined): number {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex ?? '')
  if (!m) throw new Error(`not a #RRGGBB colour: ${hex}`)
  const channel = (h: string | undefined) => {
    const c = parseInt(h ?? '', 16) / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(m[1]) + 0.7152 * channel(m[2]) + 0.0722 * channel(m[3])
}

function contrast(a: string | undefined, b: string | undefined): number {
  const [la, lb] = [luminance(a), luminance(b)]
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

describe('design tokens', () => {
  it('design_md_front_matter_parses_with_both_modes', () => {
    expect(frontMatter().version).toBe('alpha')
    const light = designPalette('light')
    const dark = designPalette('dark')
    expect(Object.keys(dark).sort()).toEqual(Object.keys(light).sort())
    for (const token of TOKENS) {
      expect(typeof light[token], `colors.light.${token}`).toBe('string')
      expect(typeof dark[token], `colors.dark.${token}`).toBe('string')
    }
  })

  it('theme_css_matches_design_md', () => {
    for (const mode of MODES) {
      const design = designPalette(mode)
      const theme = themePalette(mode)
      for (const token of TOKENS) {
        expect(theme[token], `--ao-${token} (${mode})`).toBeDefined()
        expect(normal(theme[token]), `--ao-${token} (${mode})`).toBe(normal(design[token]))
      }
    }
  })

  it('design_tokens_meet_contrast', () => {
    // Every pair in design.md D3. A new colour adds its pairs here and raises this count.
    expect(PAIRS).toHaveLength(39)
    const failures: string[] = []
    for (const mode of MODES) {
      const palette = designPalette(mode)
      for (const [fg, bg, minimum] of PAIRS) {
        const ratio = contrast(palette[fg], palette[bg])
        if (ratio < minimum) failures.push(`${mode}: ${fg} on ${bg} is ${ratio.toFixed(2)}:1, needs ${minimum}:1`)
      }
    }
    expect(failures).toEqual([])
  })
})
