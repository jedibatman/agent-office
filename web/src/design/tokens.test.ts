// @vitest-environment node
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { parse } from 'yaml'
import { THEMES, codeThemes } from '../code/shiki'
import { TILE_MOVE_MS } from '../list/motion'

const DESIGN_MD = fileURLToPath(new URL('../../../DESIGN.md', import.meta.url))
const THEME_CSS = fileURLToPath(new URL('../theme.css', import.meta.url))
const SRC = fileURLToPath(new URL('..', import.meta.url))
/** Custom properties set at run time, not tokens: a comment's bottom sheet (add-comment-popover D19) and the pinned top bar (reload-after-update D2) publish their heights. */
const RUNTIME_PROPERTIES = new Set(['sheet-inset', 'top-inset'])
const REPORT_CSS = join(SRC, 'report/report.css')
const HIGHLIGHT_CSS = join(SRC, 'comment/highlight.css')

/** The CSS colour names (CSS Color 4), which no stylesheet but theme.css may use. */
const NAMED_COLOURS = `aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet
brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan darkblue darkcyan
darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta darkolivegreen darkorange darkorchid darkred
darksalmon darkseagreen darkslateblue darkslategray darkslategrey darkturquoise darkviolet deeppink deepskyblue
dimgray dimgrey dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro ghostwhite gold goldenrod gray
green greenyellow grey honeydew hotpink indianred indigo ivory khaki lavender lavenderblush lawngreen
lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow lightgray lightgreen lightgrey lightpink
lightsalmon lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue lightyellow lime limegreen
linen magenta maroon mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen mediumslateblue
mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin navajowhite navy
oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen paleturquoise palevioletred papayawhip
peachpuff peru pink plum powderblue purple rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown
seagreen seashell sienna silver skyblue slateblue slategray slategrey snow springgreen steelblue tan teal
thistle tomato turquoise violet wheat white whitesmoke yellow yellowgreen`.split(/\s+/)

/** Every `.vue` file under `dir`. */
function vueFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? vueFiles(join(dir, e.name)) : e.name.endsWith('.vue') ? [join(dir, e.name)] : [],
  )
}

/** The stylesheets the UI draws with, other than theme.css: [name, css]. */
function stylesheets(): [string, string][] {
  const sheets: [string, string][] = [
    ['app.css', readFileSync(join(SRC, 'app.css'), 'utf8')],
    ['report/report.css', readFileSync(REPORT_CSS, 'utf8')],
    ['comment/highlight.css', readFileSync(HIGHLIGHT_CSS, 'utf8')],
    ['code/code.css', readFileSync(join(SRC, 'code/code.css'), 'utf8')],
    ['mockups/mockups.css', readFileSync(join(SRC, 'mockups/mockups.css'), 'utf8')],
  ]
  for (const file of vueFiles(SRC)) {
    const text = readFileSync(file, 'utf8')
    for (const [, style = ''] of text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)) sheets.push([file.slice(SRC.length), style])
  }
  return sheets
}

/** The raw colours in one stylesheet's declaration values. Custom property names are not values. */
function rawColours(css: string): string[] {
  const found: string[] = []
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, '')
  for (const [, prop = '', value = ''] of plain.matchAll(/([a-z-]+)\s*:\s*([^;{}]+)(?=[;}])/gi)) {
    const v = value.replace(/var\(\s*--[a-z0-9-]+/gi, 'var(')
    for (const m of v.matchAll(/#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/gi)) found.push(`${prop}: ${m[0]}`)
    for (const word of v.toLowerCase().match(/[a-z]+(?:-[a-z]+)*/g) ?? []) {
      if (NAMED_COLOURS.includes(word)) found.push(`${prop}: ${word}`)
    }
  }
  return found
}

/** The declarations of the first rule whose selector is `selector`. */
function rule(css: string, selector: string): string {
  const at = css.replace(/\/\*[\s\S]*?\*\//g, '').split('}').find((r) => r.split('{')[0]?.trim() === selector)
  return at?.split('{')[1] ?? ''
}

/** Every Blueprint colour token (add-visual-identity D3). */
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
  'caution',
  'diff-added',
  'diff-removed',
  'change-added',
  'change-removed',
  'alert',
  'on-alert',
] as const

/** The eight categorical series colours (add-report-charts D8), in their fixed order. */
const SERIES = Array.from({ length: 8 }, (_, i) => `series-${i + 1}`)

const MODES = ['light', 'dark'] as const
type Mode = (typeof MODES)[number]
type Palette = Record<string, string>

/** The pairs add-visual-identity D3 lists, as [foreground, background, minimum ratio]. */
const BACKGROUNDS = ['bg', 'surface', 'stripe', 'stripe-hover']
const PAIRS: [string, string, number][] = [
  ...['ink', 'muted', 'primary', 'danger', 'caution'].flatMap((fg) => BACKGROUNDS.map((bg): [string, string, number] => [fg, bg, 4.5])),
  ['on-primary', 'primary', 4.5],
  ['on-waiting', 'waiting', 4.5],
  ['on-danger', 'danger', 4.5],
  ['on-working', 'working', 4.5],
  ['on-alert', 'alert', 4.5],
  ...['ink', 'muted', 'primary', 'danger', 'caution'].map((fg): [string, string, number] => [fg, 'highlight', 4.5]),
  ['on-bar', 'bar', 4.5],
  ['bar-waiting', 'bar', 4.5],
  ...['control', 'working', 'waiting'].flatMap((fg) => BACKGROUNDS.map((bg): [string, string, number] => [fg, bg, 3])),
  ['mark', 'bar', 3],
  ...SERIES.map((fg): [string, string, number] => [fg, 'surface', 3]),
  // Diff rows (add-code-blocks D12).
  ...['ink', 'muted'].flatMap((fg) => ['diff-added', 'diff-removed'].map((bg): [string, string, number] => [fg, bg, 4.5])),
  // Rendered diffs (add-rendered-diff D13).
  ...['ink', 'muted', 'primary'].flatMap((fg) => ['change-added', 'change-removed'].map((bg): [string, string, number] => [fg, bg, 4.5])),
]

/**
 * What sets the not-delivered warning off from its ground in each mode, at 3:1: its dark
 * outline in light, its yellow in dark (add-listening-display D9).
 */
const ALERT_EDGE: Record<Mode, string> = { light: 'on-alert', dark: 'alert' }

function frontMatter(): { version?: unknown; colors?: Record<string, unknown>; components?: Record<string, unknown> } {
  const text = readFileSync(DESIGN_MD, 'utf8')
  const match = /^---\n([\s\S]*?)\n---\n/.exec(text)
  if (!match) throw new Error('DESIGN.md has no front matter')
  return parse(match[1] ?? '') as { version?: unknown; colors?: Record<string, unknown>; components?: Record<string, unknown> }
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
    // Every pair in add-visual-identity D3. A new colour adds its pairs here and raises this count.
    expect(PAIRS).toHaveLength(63)
    const failures: string[] = []
    for (const mode of MODES) {
      const palette = designPalette(mode)
      const edges = BACKGROUNDS.map((bg): [string, string, number] => [ALERT_EDGE[mode], bg, 3])
      for (const [fg, bg, minimum] of [...PAIRS, ...edges]) {
        const ratio = contrast(palette[fg], palette[bg])
        if (ratio < minimum) failures.push(`${mode}: ${fg} on ${bg} is ${ratio.toFixed(2)}:1, needs ${minimum}:1`)
      }
    }
    expect(failures).toEqual([])
  })

  it('css_uses_only_theme_properties', () => {
    // The check can fail.
    expect(rawColours('a { color: #fff; background: rgb(0 0 0); border-color: white }')).toHaveLength(3)
    expect(rawColours('a { color: var(--ao-ink); outline-color: transparent; fill: currentColor }')).toEqual([])

    const sheets = stylesheets()
    expect(sheets.map(([name]) => name)).toEqual(expect.arrayContaining(['app.css', 'report/report.css', 'comment/highlight.css', 'code/code.css', 'mockups/mockups.css', 'icons/Tip.vue']))
    const failures = sheets.flatMap(([name, css]) => rawColours(css).map((c) => `${name}: ${c}`))
    expect(failures).toEqual([])

    // Report highlights are the solid `highlight` token.
    const report = readFileSync(REPORT_CSS, 'utf8')
    expect(rule(report, 'mark')).toMatch(/background(?:-color)?\s*:\s*var\(--ao-highlight\)/)
    expect(rule(readFileSync(HIGHLIGHT_CSS, 'utf8'), '::highlight(ao-comment)')).toMatch(/background-color\s*:\s*var\(--ao-highlight\)/)
  })

  it('theme_css_has_move_motion', () => {
    // The card grid's slide (add-card-layout D5): fast start, soft landing.
    expect(normal(themePalette('light')['motion-move'])).toBe('200ms cubic-bezier(0.2, 0, 0, 1)')
  })

  it('tile_move_constant_matches_motion_move', () => {
    // The click guard counts the slide's length by hand (HeldList.vue); it must follow the token.
    const duration = /^(\d+)ms\b/.exec(normal(themePalette('light')['motion-move']))?.[1]
    expect(Number(duration)).toBe(TILE_MOVE_MS)
  })

  it('design_md_has_page_tile_tokens', () => {
    // A card grid tile (add-card-layout D3, D8), in both modes.
    const components = frontMatter().components ?? {}
    for (const mode of ['light', 'dark'] as const) {
      const name = mode === 'light' ? 'page-tile' : 'page-tile-dark'
      expect(components[name], name).toEqual({
        backgroundColor: `{colors.${mode}.surface}`,
        textColor: `{colors.${mode}.ink}`,
        typography: '{typography.body-sm}',
        rounded: '{rounded.lg}',
        padding: '12px',
        width: '19rem',
      })
    }
  })

  it('design_md_has_series_colours', () => {
    const hex = /^#[0-9a-f]{6}$/i
    // The validated palette (add-report-charts D8), in its fixed order.
    const expected: Record<string, string[]> = {
      light: ['#257de0', '#d9581a', '#00967a', '#b98200', '#d6508c', '#008a17', '#6a4ce2', '#e03a3b'],
      dark: ['#338ced', '#e76624', '#00a888', '#d28e05', '#e24d8b', '#0aac23', '#9887ef', '#eb6263'],
    }
    for (const mode of MODES) {
      const design = designPalette(mode)
      const theme = themePalette(mode)
      expect(SERIES.map((t) => normal(design[t]))).toEqual(expected[mode])
      for (const token of SERIES) {
        expect(design[token], `colors.${mode}.${token}`).toMatch(hex)
        expect(normal(theme[token]), `--ao-${token} (${mode})`).toBe(normal(design[token]))
      }
      // Fixed order, never cycled: all eight differ.
      expect(new Set(SERIES.map((t) => normal(design[t]))).size).toBe(8)
    }
  })

  it('design_md_covers_block_controls', () => {
    // add-block-pages D6, D10: the Components section names every block control and callout tone.
    const text = readFileSync(DESIGN_MD, 'utf8')
    const section = /\n## Components\n([\s\S]*?)\n## /.exec(text)?.[1] ?? ''
    const names = ['`choice`', '`multi`', '`field`', '`number`', 'slider', '`date`', '`toggle`', '`rows`', 'folded `group`']
    for (const name of [...names, '`info`', '`warning`', '`risk`']) expect(section, name).toContain(name)
    for (const state of ['invalid', 'required']) expect(section.toLowerCase(), state).toContain(state)

    // Each tone has its component in both modes; `warning` never takes the waiting amber.
    const components = frontMatter().components ?? {}
    for (const mode of MODES) {
      const suffix = mode === 'light' ? '' : '-dark'
      for (const tone of ['info', 'warning', 'risk']) expect(components[`callout-${tone}${suffix}`], `callout-${tone}${suffix}`).toBeDefined()
      const ref = (components[`callout-warning${suffix}`] as { textColor?: string } | undefined)?.textColor ?? ''
      const token = new RegExp(`^\\{colors\\.${mode}\\.([a-z0-9-]+)\\}$`).exec(ref)?.[1]
      expect(token, `callout-warning${suffix} colour`).toBeDefined()
      expect(token).not.toBe('waiting')
      const palette = designPalette(mode)
      expect(normal(palette[token ?? '']), `${mode} warning colour`).not.toBe(normal(palette.waiting))
    }
  })

  it('design_md_covers_threads', () => {
    // add-message-replies D11, D12: threads, the agent's mark, the chip and the pill, apart from toasts.
    const text = readFileSync(DESIGN_MD, 'utf8')
    const section = /\n## Components\n([\s\S]*?)\n## /.exec(text)?.[1] ?? ''
    const threads = /\n### Threads\n([\s\S]*?)(?=\n### |$)/.exec(section)?.[1] ?? ''
    expect(threads, 'a Threads heading under Components').not.toBe('')
    for (const words of ['Agent', 'Replying To']) expect(threads, words).toContain(words)
    for (const words of ['reply pill', 'bottom edge', 'toast']) expect(threads.toLowerCase(), words).toContain(words)

    // The threads' styles draw from theme properties only, each defined in both modes when a colour.
    const css = readFileSync(join(SRC, 'app.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
    const rules = css
      .split('}')
      .map((r) => r.split('{'))
      .filter(([selector = '']) => /\.(thread|reply-)/.test(selector))
    expect(rules.length, 'thread, chip and pill rules in app.css').toBeGreaterThan(0)
    const used = new Set(rules.flatMap(([, body = '']) => [...body.matchAll(/var\(--ao-([a-z0-9-]+)/g)].map((m) => m[1] ?? '')))
    const light = themePalette('light')
    const dark = themePalette('dark')
    for (const name of used) {
      if (RUNTIME_PROPERTIES.has(name)) continue
      expect(light[name], `--ao-${name} (light)`).toBeDefined()
      if ((TOKENS as readonly string[]).includes(name)) expect(dark[name], `--ao-${name} (dark)`).toBeDefined()
    }
  })

  it('design_md_has_layout_tokens', () => {
    // The page column's steps and the text measure (widen-page-column D1, D2, D3), the same in theme.css.
    const spacing = (frontMatter() as { spacing?: Record<string, unknown> }).spacing ?? {}
    const theme = themePalette('light')
    const expected = { 'content-max': '64rem', 'content-max-wide': '80rem', 'content-max-wider': '100rem', 'text-max': '64rem' }
    for (const [name, value] of Object.entries(expected)) {
      expect(spacing[name], `spacing.${name}`).toBe(value)
      expect(normal(theme[name]), `--ao-${name}`).toBe(value)
    }
  })

  it('code_theme_meets_contrast', async () => {
    // Every foreground the code views draw from GitHub's themes (design D13), after the
    // background-only rules are drawn plain; a theme's plain text draws in `ink`.
    const themes = await codeThemes()
    expect(themes.map((t) => t.name)).toEqual([THEMES.light, THEMES.dark])
    const failures: string[] = []
    const checked: Record<Mode, Set<string>> = { light: new Set(), dark: new Set() }
    for (const [i, mode] of MODES.entries()) {
      const theme = themes[i]!
      const plain = theme.colors?.['editor.foreground']?.toLowerCase()
      const palette = designPalette(mode)
      // Code draws on surface, and in diffs on the two tints too (D12).
      const grounds = ['surface', 'diff-added', 'diff-removed']
      for (const rule of theme.tokenColors ?? []) {
        const fg = rule.settings.foreground?.toLowerCase()
        // Only `#rrggbb` is drawn; anything else draws plain.
        if (!fg || fg === plain || !/^#[0-9a-f]{6}$/.test(fg)) continue
        checked[mode].add(fg)
        for (const ground of grounds) {
          const ratio = contrast(fg, palette[ground])
          if (ratio < 4.5) failures.push(`${mode}: ${fg} (${String(rule.scope)}) on ${ground} is ${ratio.toFixed(2)}:1`)
        }
      }
    }
    expect(failures).toEqual([])
    // The diff colours of rules with a background of their own are among them.
    for (const fg of ['#82071e', '#116329', '#953800']) expect(checked.light.has(fg), fg).toBe(true)
    for (const fg of ['#ffa198', '#7ee787', '#ffa657']) expect(checked.dark.has(fg), fg).toBe(true)
    expect(checked.light.size).toBeGreaterThanOrEqual(8)
    expect(checked.dark.size).toBeGreaterThanOrEqual(8)
  })

  it('design_md_covers_code_view', () => {
    // add-code-blocks D13, D15, D17, D8: the code view, and the code colours' exception.
    const text = readFileSync(DESIGN_MD, 'utf8')
    const components = /\n## Components\n([\s\S]*?)\n## /.exec(text)?.[1] ?? ''
    const code = /\n### Code\n([\s\S]*?)(?=\n### |$)/.exec(components)?.[1] ?? ''
    expect(code, 'a Code heading under Components').not.toBe('')
    for (const words of ['line numbers', 'copy', 'show all']) expect(code.toLowerCase(), words).toContain(words)
    const colors = /\n## Colors\n([\s\S]*?)\n## /.exec(text)?.[1] ?? ''
    for (const id of ['`github-light-default`', '`github-dark-default`']) expect(colors, id).toContain(id)
    expect(colors.toLowerCase()).toContain('exception')
    // Layout: code and diff views are not text for `text-max`.
    const layout = /\n## Layout\n([\s\S]*?)\n## /.exec(text)?.[1] ?? ''
    expect(layout).toMatch(/code and diff views/i)
  })

  it('design_md_has_diff_tints', () => {
    // add-code-blocks D12: both tints in both modes, mirrored in theme.css.
    for (const mode of MODES) {
      const design = designPalette(mode)
      const theme = themePalette(mode)
      for (const token of ['diff-added', 'diff-removed']) {
        expect(design[token], `colors.${mode}.${token}`).toMatch(/^#[0-9A-F]{6}$/)
        expect(normal(theme[token]), `--ao-${token} (${mode})`).toBe(normal(design[token]))
      }
      expect(design['diff-added']).not.toBe(design['diff-removed'])
    }
  })

  it('design_md_covers_diff_view', () => {
    // add-code-blocks D6 to D8, D12: the diff view under Components.
    const text = readFileSync(DESIGN_MD, 'utf8')
    const components = /\n## Components\n([\s\S]*?)\n## /.exec(text)?.[1] ?? ''
    const diffs = /\n### Diffs\n([\s\S]*?)(?=\n### |$)/.exec(components)?.[1] ?? ''
    expect(diffs, 'a Diffs heading under Components').not.toBe('')
    for (const words of ['file header', 'unchanged lines', 'split', '`diff-added`', '`diff-removed`']) {
      expect(diffs.toLowerCase(), words).toContain(words)
    }
  })

  it('change_tints_meet_contrast', () => {
    // add-rendered-diff D13: both tints in both modes, mirrored in theme.css, readable under text and links.
    for (const mode of MODES) {
      const design = designPalette(mode)
      const theme = themePalette(mode)
      for (const token of ['change-added', 'change-removed']) {
        expect(design[token], `colors.${mode}.${token}`).toMatch(/^#[0-9A-F]{6}$/)
        expect(normal(theme[token]), `--ao-${token} (${mode})`).toBe(normal(design[token]))
        for (const fg of ['ink', 'muted', 'primary']) {
          expect(contrast(design[fg], design[token]), `${mode}: ${fg} on ${token}`).toBeGreaterThanOrEqual(4.5)
        }
      }
    }
  })

  it('design_md_covers_rendered_diffs', () => {
    const text = readFileSync(DESIGN_MD, 'utf8')
    const diffs = /\n### Diffs\n([\s\S]*?)(?=\n### |$)/.exec(text)?.[1] ?? ''
    for (const words of ['**Rendered:**', '`change-added`', '`change-removed`', 'underlined', 'struck through', '`+` or `−` in the margin', 'dotted line', 'No visible changes when rendered', 'Only list numbers or table alignment changed', 'This file can’t be shown rendered']) {
      expect(diffs, words).toContain(words)
    }
  })

  it('design_md_covers_mockups', () => {
    // add-option-mockups D18 to D20: the thumbnail, the full-size view, its states and the preview icon.
    const text = readFileSync(DESIGN_MD, 'utf8')
    const components = /\n## Components\n([\s\S]*?)\n## /.exec(text)?.[1] ?? ''
    const mockups = /\n### Mock-Ups\n([\s\S]*?)(?=\n### |$)/.exec(components)?.[1] ?? ''
    expect(mockups, 'a Mock-Ups heading under Components').not.toBe('')
    for (const words of ['thumbnail', 'full-size view', 'frames', 'frame count', 'enlarge', 'pick this', 'pressed', 'previous', 'close', 'preview', 'image block', 'caption', 'ask']) {
      expect(mockups.toLowerCase(), words).toContain(words)
    }
    for (const words of ['Mock-up no longer kept', "Mock-up didn't load", 'Try Again', '`Image`']) expect(mockups, words).toContain(words)
    const icons = /\n### Icons\n([\s\S]*?)(?=\n### |$)/.exec(components)?.[1] ?? ''
    for (const name of ['`Image`', '`mockup`']) expect(icons, name).toContain(name)

    // Every property its styles draw from is one theme.css defines, in both modes when a colour.
    const css = readFileSync(join(SRC, 'mockups/mockups.css'), 'utf8')
    const used = new Set([...css.matchAll(/var\(--ao-([a-z0-9-]+)/g)].map((m) => m[1] ?? ''))
    expect(used.size).toBeGreaterThan(0)
    const light = themePalette('light')
    const dark = themePalette('dark')
    for (const name of used) {
      expect(light[name], `--ao-${name} (light)`).toBeDefined()
      if ((TOKENS as readonly string[]).includes(name)) expect(dark[name], `--ao-${name} (dark)`).toBeDefined()
    }
  })

  it('comment_highlight_draws_code_in_ink', () => {
    // Theme colours aren't checked on `highlight`, so highlighted code draws in ink (add-code-blocks D13).
    const highlight = rule(readFileSync(HIGHLIGHT_CSS, 'utf8'), '::highlight(ao-comment)')
    expect(highlight).toMatch(/background-color\s*:\s*var\(--ao-highlight\)/)
    expect(highlight).toMatch(/(?:^|[;\s])color\s*:\s*var\(--ao-ink\)/)
  })

  it('comment_highlight_skips_code_view_parts', () => {
    // What a code or diff view adds is not report text: highlights don't paint it (add-code-blocks D15).
    const css = readFileSync(HIGHLIGHT_CSS, 'utf8')
    const parts = rule(css, '[data-ao-ui]::highlight(ao-comment),\n[data-ao-ui] *::highlight(ao-comment)')
    expect(parts).toMatch(/background-color\s*:\s*transparent/)
    // Copy and Show All keep their own colour under a comment, not the comment's ink.
    expect(parts).toMatch(/(^|;|\s)color\s*:\s*currentcolor/)
    // Nor does the pinned comment's underline (add-comment-popover D20).
    const pinned = rule(css, '[data-ao-ui]::highlight(ao-comment-pinned),\n[data-ao-ui] *::highlight(ao-comment-pinned)')
    expect(pinned).toMatch(/background-color\s*:\s*transparent/)
    expect(pinned).toMatch(/text-decoration\s*:\s*none/)
  })

  it('comment_ring_meets_contrast', () => {
    // The hover ring and the awaiting clock are `waiting` marks on a comment's `highlight` (add-comment-popover D7).
    for (const mode of MODES) {
      const palette = designPalette(mode)
      expect(contrast(palette.waiting, palette.highlight), mode).toBeGreaterThanOrEqual(3)
    }
  })

  it('design_md_covers_rewriting', () => {
    // rewriting-state-and-sent-threads D3, D4: the tag, and the banner over the greyed page.
    const text = readFileSync(DESIGN_MD, 'utf8')
    expect(text).toContain('- Pills: Waiting, Closed, Rewriting.')
    expect(text).toContain('- **Rewriting:** outlined in `primary` with `primary` text and no fill')
    const section = /\n### Page Being Rewritten\n([\s\S]*?)(?=\n### |$)/.exec(text)?.[1] ?? ''
    expect(section, 'a Page Being Rewritten heading').not.toBe('')
    for (const w of [
      'The agent is rewriting this page.',
      "You can't submit this version. The new one shows here when it's ready, and you can still comment or send a message.",
      "the agent's reason under it",
      'polite status',
      '60% opacity',
      'Not available while the agent rewrites this page',
      "Your answer wasn't saved, because the agent was rewriting this page. Your choices are kept.",
    ])
      expect(section, w).toContain(w)
  })

  it('design_md_covers_comments', () => {
    // add-comment-popover D26: report comments, from the control to the bottom sheet, and their icons.
    const text = readFileSync(DESIGN_MD, 'utf8')
    const components = /\n## Components\n([\s\S]*?)\n## /.exec(text)?.[1] ?? ''
    const comments = /\n### Comments\n([\s\S]*?)(?=\n### |$)/.exec(components)?.[1] ?? ''
    expect(comments, 'a Comments heading under Components').not.toBe('')
    const words = [
      'item icon', 'Comment control', 'Click outside', 'Top line', 'compose box', 'hover ring', 'pinned underline', 'thread card', 'Comments index', 'bottom sheet',
      // add-comments-everywhere: what each of these looks like, and how it says what it knows.
      'Ask tag', 'Ask pill', 'item marker', 'Outdated', 'Made on version N', 'Not shown now', 'Reply Not Sent (code), waiting for the agent',
    ]
    for (const w of words) expect(comments.toLowerCase(), w).toContain(w.toLowerCase())
    for (const w of ['Elevation 3', '400 ms', '300 ms', '250 ms', '56 rem', '40 rem', '70%']) expect(comments, w).toContain(w)
    const icons = /\n### Icons\n([\s\S]*?)(?=\n### |$)/.exec(components)?.[1] ?? ''
    const names = ['`MessageSquarePlus`', '`comment`', '`Clock3`', '`awaiting-reply`']
    for (const name of names) expect(icons, name).toContain(name)

    // Their styles draw from theme properties only, each defined in both modes when a colour.
    const css = readFileSync(join(SRC, 'app.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
    const rules = css
      .split('}')
      .map((r) => r.split('{'))
      .filter(([selector = '']) => /\.comment-|\.thread-card|\.item-marker|\.reply-pill/.test(selector))
    expect(rules.length, 'comment rules in app.css').toBeGreaterThan(0)
    expect(
      rules.some(([selector = '']) => selector.includes('.comment-sheet')),
      'the bottom sheet styled in app.css',
    ).toBe(true)
    for (const name of ['.comment-tools', '.item-marker', '.reply-pill'])
      expect(rules.some(([selector = '']) => selector.includes(name)), `${name} styled in app.css`).toBe(true)
    const light = themePalette('light')
    const dark = themePalette('dark')
    for (const [selector = '', body = ''] of rules) {
      expect(body, `${selector.trim()}: a raw colour`).not.toMatch(/#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?)\(/i)
      for (const m of body.matchAll(/var\(--ao-([a-z0-9-]+)/g)) {
        const name = m[1] ?? ''
        if (RUNTIME_PROPERTIES.has(name)) continue
        expect(light[name], `--ao-${name} (light)`).toBeDefined()
        if ((TOKENS as readonly string[]).includes(name)) expect(dark[name], `--ao-${name} (dark)`).toBeDefined()
      }
    }
  })

  it('design_md_has_chart_tokens', () => {
    const components = frontMatter().components ?? {}
    for (const mode of MODES) {
      const name = mode === 'light' ? 'chart' : 'chart-dark'
      expect(components[name], name).toEqual({
        backgroundColor: `{colors.${mode}.surface}`,
        textColor: `{colors.${mode}.muted}`,
        typography: '{typography.label-sm}',
      })
    }
  })
})
