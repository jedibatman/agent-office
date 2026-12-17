// Token colours (design D4): one constructed stylesheet for the app, with one
// class per distinct light colour, dark colour and font style. A rule sets
// only `--code-light`, `--code-dark` and the font style; `code.css` picks the
// mode's variable. Class names come from a counter here, never from code or
// theme data, and only `#rrggbb` values reach a rule, so nothing is ever
// written as markup or a `style` attribute.
import type { Token } from './highlight'

const HEX = /^#[0-9a-f]{6}$/

let sheet: CSSStyleSheet | undefined
const classes = new Map<string, string>()

/** The app's one sheet of token classes. */
export function colourSheet(): CSSStyleSheet {
  sheet ??= new CSSStyleSheet()
  return sheet
}

/** The token's class, `ao-tk-<n>`, added to the sheet on first use; undefined for plain text. */
export function tokenClass(token: Token): string | undefined {
  const light = token.light !== undefined && HEX.test(token.light) ? token.light : undefined
  const dark = token.dark !== undefined && HEX.test(token.dark) ? token.dark : undefined
  const style = (token.style ?? 0) & 7
  if (light === undefined && dark === undefined && style === 0) return undefined
  const key = `${light ?? ''}|${dark ?? ''}|${style}`
  const known = classes.get(key)
  if (known) return known
  const name = `ao-tk-${classes.size}`
  const rules = [
    light ? `--code-light: ${light}` : '',
    dark ? `--code-dark: ${dark}` : '',
    style & 1 ? 'font-style: italic' : '',
    style & 2 ? 'font-weight: 600' : '',
    style & 4 ? 'text-decoration: underline' : '',
  ].filter(Boolean)
  const target = colourSheet()
  target.insertRule(`.${name} { ${rules.join('; ')} }`, target.cssRules.length)
  classes.set(key, name)
  return name
}

/** Adds the sheet to `target`'s adopted sheets, once. */
export function adoptColours(target: Document | ShadowRoot): void {
  const s = colourSheet()
  const adopted = target.adoptedStyleSheets ?? []
  if (!adopted.includes(s)) target.adoptedStyleSheets = [...adopted, s]
}
