import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import CodeView from './CodeView.vue'
import { FOLD_AT, foldAt, splitLines } from './lines'

/** Code with a tab, a trailing space and a blank line, with and without a final line break. */
const CASES = [
  'fn main() {\n\tlet a = 1; \n\n\tprintln!("{a}");\n}\n',
  'fn main() {\n\tlet a = 1; \n\n\tprintln!("{a}");\n}',
  '',
  '\n',
  '\n\n',
  'one line',
  'a\r\nb\r\n',
]

describe('code lines', () => {
  it('code_rows_keep_the_source_text_exactly', () => {
    for (const code of CASES) {
      const lines = splitLines(code)
      expect(lines.map((l) => l.text + (l.brk ? '\n' : '')).join(''), JSON.stringify(code)).toBe(code)
      // One row per line: no row holds a line break of its own, and only the last may lack one.
      for (const l of lines) expect(l.text).not.toContain('\n')
      expect(lines.slice(0, -1).every((l) => l.brk)).toBe(true)
      // A final line break ends the last row; it starts no empty one (design D9).
      expect(lines.length).toBe(code === '' ? 1 : code.split('\n').length - (code.endsWith('\n') ? 1 : 0))

      // The rows a code view draws join to exactly the code.
      for (const numbers of [true, false]) {
        const w = mount(CodeView, { props: { code, language: 'rust', numbers, interactive: true } })
        const rows = w.findAll('.code-row')
        expect(rows).toHaveLength(lines.length)
        expect(rows.map((r) => r.element.textContent).join(''), JSON.stringify(code)).toBe(code)
        expect(w.find('pre code').element.textContent).toBe(code)
        w.unmount()
      }
    }
    expect(splitLines('a\n\nb')).toEqual([
      { text: 'a', brk: true },
      { text: '', brk: true },
      { text: 'b', brk: false },
    ])
  })

  it('fold_starts_after_line_20', () => {
    expect(FOLD_AT).toBe(20)
    expect(foldAt(1)).toBeUndefined()
    expect(foldAt(20)).toBeUndefined()
    expect(foldAt(21)).toBe(20)
    expect(foldAt(5_000)).toBe(20)
  })
})
