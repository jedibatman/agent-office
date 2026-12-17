import { beforeEach, describe, expect, it, vi } from 'vitest'

type Colours = typeof import('./colours')

describe('token colours', () => {
  let colours: Colours

  beforeEach(async () => {
    vi.resetModules()
    colours = await import('./colours')
  })

  /** The selectors of the sheet's rules. */
  const selectors = () => [...colours.colourSheet().cssRules].map((r) => (r as CSSStyleRule).selectorText)

  it('colour_classes_are_shared_through_one_sheet', () => {
    const { colourSheet, tokenClass } = colours
    expect(colourSheet()).toBe(colourSheet())
    // Plain text takes no class.
    expect(tokenClass({ text: 'x' })).toBeUndefined()
    expect(colourSheet().cssRules).toHaveLength(0)

    // Two views' tokens with the same colours share a class.
    const keyword = tokenClass({ text: 'const', light: '#cf222e', dark: '#ff7b72' })
    const again = tokenClass({ text: 'let', light: '#cf222e', dark: '#ff7b72' })
    expect(keyword).toMatch(/^ao-tk-\d+$/)
    expect(again).toBe(keyword)
    // A different pair, or the same pair in italics, is a class of its own.
    const other = tokenClass({ text: '"s"', light: '#0a3069', dark: '#a5d6ff' })
    const italic = tokenClass({ text: '// c', light: '#cf222e', dark: '#ff7b72', style: 1 })
    const darkOnly = tokenClass({ text: 'x', dark: '#ff7b72' })
    const boldOnly = tokenClass({ text: 'x', style: 2 })
    const classes = [keyword, other, italic, darkOnly, boldOnly]
    expect(new Set(classes).size).toBe(5)

    // One rule per distinct pair and style, named by the class and holding only the variables and the style.
    expect(selectors().sort()).toEqual(classes.map((c) => `.${c}`).sort())
    const rule = (c: string | undefined) => [...colourSheet().cssRules].find((r) => (r as CSSStyleRule).selectorText === `.${c}`) as CSSStyleRule
    expect(rule(keyword).style.getPropertyValue('--code-light').trim()).toBe('#cf222e')
    expect(rule(keyword).style.getPropertyValue('--code-dark').trim()).toBe('#ff7b72')
    expect(rule(italic).style.getPropertyValue('font-style')).toBe('italic')
    expect(rule(darkOnly).style.getPropertyValue('--code-light')).toBe('')
    expect(rule(boldOnly).style.getPropertyValue('font-weight')).toBe('600')

    // Only `#rrggbb` reaches the sheet; anything else is drawn plain.
    expect(tokenClass({ text: 'x', light: 'red; background: url(x)' })).toBeUndefined()
    expect(tokenClass({ text: 'x', light: '#CF222E' })).toBeUndefined()
    expect(colourSheet().cssRules).toHaveLength(5)
  })

  it('adopt_colours_adds_the_sheet_once', () => {
    const { adoptColours, colourSheet } = colours
    const host = document.createElement('div')
    const root = host.attachShadow({ mode: 'open' })
    const other = new CSSStyleSheet()
    root.adoptedStyleSheets = [other]
    adoptColours(root)
    adoptColours(root)
    expect(root.adoptedStyleSheets).toEqual([other, colourSheet()])
    adoptColours(document)
    expect(document.adoptedStyleSheets.filter((s) => s === colourSheet())).toHaveLength(1)
  })
})
