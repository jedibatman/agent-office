// Code as rows (design D9, D16): one row per line, each keeping its own line
// break, so the rows joined are exactly the code. Text that ends in a line
// break has no empty last row.

/** Code views of more lines show this many, then Show All (design D8). */
export const FOLD_AT = 20

export interface SourceLine {
  /** The line, without its line break. */
  readonly text: string
  /** Whether the line ends in "\n". */
  readonly brk: boolean
}

/** `code` as rows: joined, `text + (brk ? '\n' : '')` is exactly `code`. Empty code is one empty row. */
export function splitLines(code: string): SourceLine[] {
  const lines: SourceLine[] = []
  let start = 0
  for (let at = code.indexOf('\n'); at !== -1; at = code.indexOf('\n', start)) {
    lines.push({ text: code.slice(start, at), brk: true })
    start = at + 1
  }
  if (start < code.length || lines.length === 0) lines.push({ text: code.slice(start), brk: false })
  return lines
}

/** Where a view of `count` lines folds: after line 20 when it has more, else nowhere. */
export function foldAt(count: number): number | undefined {
  return count > FOLD_AT ? FOLD_AT : undefined
}
