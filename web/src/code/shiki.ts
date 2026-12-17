/**
 * The Shiki adapter behind the highlighter seam (`highlight.ts`), and the only
 * file that imports Shiki. Shiki runs VS Code's TextMate grammars on its
 * Oniguruma engine, compiled to WebAssembly: `shiki/wasm` holds the binary as
 * gzipped base64 in a JavaScript module, so no `.wasm` file is served, and
 * compiling it needs `'wasm-unsafe-eval'` in the CSP.
 *
 * At load: the engine and both themes, no grammar. Each grammar loads the
 * first time a view prepares its language. Tokens only, never HTML.
 */
import { type HighlighterCore, type LanguageRegistration, type ThemeRegistrationRaw, createHighlighterCore } from 'shiki/core'
import { createOnigurumaEngine } from 'shiki/engine/oniguruma'
import type { Highlighter, Load, Token, TokenLine } from './highlight'

/** GitHub's light and dark themes, as one setting (design D13). */
export const THEMES = { light: 'github-light-default', dark: 'github-dark-default' } as const

type Grammar = () => Promise<{ default: LanguageRegistration[] }>

export interface Language {
  /** Shiki's name for the grammar. */
  id: string
  /** Other names a fence or block may use, lower case. */
  aliases: readonly string[]
  /** File extensions, lower case, with the dot. */
  extensions: readonly string[]
  /** Loads the grammar. */
  grammar: Grammar
}

/** The starting languages (design D10); adding one is one line here. */
export const LANGUAGES: readonly Language[] = [
  { id: 'typescript', aliases: ['ts', 'mts', 'cts'], extensions: ['.ts', '.mts', '.cts'], grammar: () => import('shiki/langs/typescript.mjs') },
  { id: 'tsx', aliases: [], extensions: ['.tsx'], grammar: () => import('shiki/langs/tsx.mjs') },
  {
    id: 'javascript',
    aliases: ['js', 'mjs', 'cjs', 'jsx'],
    extensions: ['.js', '.mjs', '.cjs', '.jsx'],
    grammar: () => import('shiki/langs/javascript.mjs'),
  },
  { id: 'rust', aliases: ['rs'], extensions: ['.rs'], grammar: () => import('shiki/langs/rust.mjs') },
  { id: 'python', aliases: ['py'], extensions: ['.py'], grammar: () => import('shiki/langs/python.mjs') },
  { id: 'go', aliases: ['golang'], extensions: ['.go'], grammar: () => import('shiki/langs/go.mjs') },
  { id: 'java', aliases: [], extensions: ['.java'], grammar: () => import('shiki/langs/java.mjs') },
  { id: 'csharp', aliases: ['cs', 'c#'], extensions: ['.cs'], grammar: () => import('shiki/langs/csharp.mjs') },
  { id: 'json', aliases: [], extensions: ['.json'], grammar: () => import('shiki/langs/json.mjs') },
  { id: 'yaml', aliases: ['yml'], extensions: ['.yaml', '.yml'], grammar: () => import('shiki/langs/yaml.mjs') },
  { id: 'toml', aliases: [], extensions: ['.toml'], grammar: () => import('shiki/langs/toml.mjs') },
  {
    id: 'shellscript',
    aliases: ['bash', 'sh', 'shell', 'zsh'],
    extensions: ['.sh', '.bash', '.zsh'],
    grammar: () => import('shiki/langs/shellscript.mjs'),
  },
  { id: 'sql', aliases: [], extensions: ['.sql'], grammar: () => import('shiki/langs/sql.mjs') },
  { id: 'css', aliases: [], extensions: ['.css'], grammar: () => import('shiki/langs/css.mjs') },
  { id: 'html', aliases: ['htm'], extensions: ['.html', '.htm'], grammar: () => import('shiki/langs/html.mjs') },
  { id: 'markdown', aliases: ['md'], extensions: ['.md'], grammar: () => import('shiki/langs/markdown.mjs') },
  { id: 'diff', aliases: ['patch'], extensions: ['.diff', '.patch'], grammar: () => import('shiki/langs/diff.mjs') },
]

const BY_NAME = new Map<string, Language>()
const BY_EXTENSION = new Map<string, Language>()
for (const lang of LANGUAGES) {
  for (const name of [lang.id, ...lang.aliases]) BY_NAME.set(name, lang)
  for (const ext of lang.extensions) BY_EXTENSION.set(ext, lang)
}

const HEX = /^#[0-9a-f]{6}$/

/** WCAG relative luminance of `#rrggbb`. */
function luminance(hex: string): number {
  const channel = (at: number) => {
    const c = Number.parseInt(hex.slice(at, at + 2), 16) / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

function contrast(a: string, b: string): number {
  const [la, lb] = [luminance(a), luminance(b)]
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

/** The scope names a theme rule applies to. */
function scopes(rule: { scope?: string | string[] }): string[] {
  const scope = rule.scope ?? []
  return (typeof scope === 'string' ? scope.split(',') : scope).map((s) => s.trim()).filter(Boolean)
}

/**
 * The scopes of rules that set a background of their own and whose
 * foreground is unreadable without it (under 4.5:1 on the theme's own
 * ground) in either theme, such as `carriage-return` and `markup.ignored`.
 * The code views drop every theme background, so these draw plain in both
 * themes. Rules whose foreground reads on its own, such as a diff's
 * `markup.inserted` and `markup.deleted`, keep it (design D13).
 */
function backgroundOnly(themes: readonly ThemeRegistrationRaw[]): Set<string> {
  const dropped = new Set<string>()
  for (const theme of themes) {
    const ground = theme.colors?.['editor.background']?.toLowerCase()
    for (const rule of theme.tokenColors ?? []) {
      const fg = rule.settings.foreground?.toLowerCase()
      if (!rule.settings.background) continue
      if (!ground || !fg || !HEX.test(ground) || !HEX.test(fg) || contrast(fg, ground) < 4.5) {
        for (const scope of scopes(rule)) dropped.add(scope)
      }
    }
  }
  return dropped
}

/** A theme without backgrounds, whose `dropped` rules draw in its plain foreground. */
function withoutBackgrounds(theme: ThemeRegistrationRaw, dropped: ReadonlySet<string>): ThemeRegistrationRaw {
  const plain = theme.colors?.['editor.foreground']
  return {
    ...theme,
    tokenColors: theme.tokenColors?.map((rule) => {
      if (!rule.settings.background) return rule
      const { background: _ground, ...settings } = rule.settings
      return scopes(rule).some((scope) => dropped.has(scope)) ? { ...rule, settings: { ...settings, foreground: plain } } : { ...rule, settings }
    }),
  }
}

let droppedScopes: readonly string[] = []
let processedThemes: readonly ThemeRegistrationRaw[] = []

/** The scopes whose rules draw plain, once `loadShiki` has run; sorted. */
export function droppedRules(): readonly string[] {
  return droppedScopes
}

/** The themes as Shiki was given them (before it adds its default rule), without backgrounds, once `loadShiki` has run. */
export function loadedThemes(): readonly ThemeRegistrationRaw[] {
  return processedThemes
}

/** `#rrggbb` in lower case, or undefined for the theme's plain text or a colour in another form. */
function colour(value: string | undefined, plain: string): string | undefined {
  if (!value) return undefined
  const hex = value.toLowerCase()
  return HEX.test(hex) && hex !== plain ? hex : undefined
}

/** One line's tokens, mended so they join to exactly `line` (Shiki drops a "\r" before "\n"). */
function mend(tokens: Token[], line: string): Token[] | undefined {
  const text = tokens.map((t) => t.text).join('')
  if (text === line) return tokens
  if (!line.startsWith(text)) return undefined
  return [...tokens, { text: line.slice(text.length) }]
}

class ShikiHighlighter implements Highlighter {
  private readonly loads = new Map<string, Promise<boolean>>()
  private readonly ready = new Set<string>()
  private readonly plain: { light: string; dark: string }

  constructor(
    private readonly core: HighlighterCore,
    private readonly maxLineChars: number,
  ) {
    this.plain = {
      light: core.getTheme(THEMES.light).fg.toLowerCase(),
      dark: core.getTheme(THEMES.dark).fg.toLowerCase(),
    }
  }

  language(name: string | undefined): string | undefined {
    return name ? BY_NAME.get(name.trim().toLowerCase())?.id : undefined
  }

  languageForPath(path: string): string | undefined {
    const file = path.slice(path.lastIndexOf('/') + 1)
    const dot = file.lastIndexOf('.')
    return dot > 0 ? BY_EXTENSION.get(file.slice(dot).toLowerCase())?.id : undefined
  }

  prepare(language: string): Promise<boolean> {
    const lang = BY_NAME.get(language.trim().toLowerCase())
    if (!lang) return Promise.resolve(false)
    let load = this.loads.get(lang.id)
    if (!load) {
      load = (async () => {
        try {
          await this.core.loadLanguage((await lang.grammar()).default)
          this.ready.add(lang.id)
          return true
        } catch (error) {
          console.error(`Code highlighting for ${lang.id} is off: its grammar failed to load.`, error)
          return false
        }
      })()
      this.loads.set(lang.id, load)
    }
    return load
  }

  highlight(code: string, language: string): TokenLine[] | undefined {
    const id = this.language(language)
    if (!id || !this.ready.has(id)) return undefined
    try {
      const lines = this.core.codeToTokensWithThemes(code, {
        lang: id,
        themes: { light: THEMES.light, dark: THEMES.dark },
        // Shiki skips lines of this length or more.
        tokenizeMaxLineLength: this.maxLineChars + 1,
      })
      const source = code.split('\n')
      if (lines.length !== source.length) return undefined
      const out: TokenLine[] = []
      for (let i = 0; i < lines.length; i++) {
        const tokens = lines[i]!.map((t): Token => {
          const light = colour(t.variants.light?.color, this.plain.light)
          const dark = colour(t.variants.dark?.color, this.plain.dark)
          const style = (t.variants.light?.fontStyle ?? 0) > 0 ? t.variants.light!.fontStyle! & 7 : 0
          return {
            text: t.content,
            ...(light ? { light } : {}),
            ...(dark ? { dark } : {}),
            ...(style ? { style } : {}),
          }
        })
        const mended = mend(tokens, source[i]!)
        if (!mended) return undefined
        out.push(mended)
      }
      return out
    } catch {
      return undefined
    }
  }
}

/**
 * Both themes, light then dark, as the views draw them: without backgrounds,
 * the background-only rules plain. Also what `code_theme_meets_contrast` checks.
 */
export async function codeThemes(): Promise<ThemeRegistrationRaw[]> {
  const raw = await Promise.all([import('shiki/themes/github-light-default.mjs'), import('shiki/themes/github-dark-default.mjs')])
  const themes = raw.map((m) => m.default)
  const dropped = backgroundOnly(themes)
  droppedScopes = [...dropped].sort()
  processedThemes = themes.map((t) => withoutBackgrounds(t, dropped))
  return [...processedThemes]
}

/** Loads the engine and both themes, with no grammar. */
export const loadShiki: Load = async (options) => {
  await codeThemes()
  const core = await createHighlighterCore({
    // Shiki adds its own default rule to the objects it is given, so it gets copies.
    themes: processedThemes.map((t) => structuredClone(t)),
    langs: [],
    engine: createOnigurumaEngine(import('shiki/wasm')),
  })
  return new ShikiHighlighter(core, options.maxLineChars)
}
