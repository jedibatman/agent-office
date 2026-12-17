// A diff's colours (add-code-blocks D11): within each hunk the old side
// (context and removed lines, without their marks) and the new side (context
// and added lines) are each highlighted as one text, so a string or comment
// that spans lines colours right, and the tokens go back to their rows. A
// context row takes the new side's. Hunks are highlighted apart, since the
// lines between them are missing. Marks are never coloured.

import { type Highlighter, type TokenLine, highlightCode } from './highlight'
import { type Hunk, type PatchLine, lineCode } from './patch'

/** Each line's tokens, or undefined when either side can't be highlighted. `language` must be prepared. */
export function colourHunk(h: Highlighter, hunk: Hunk, language: string): Map<PatchLine, TokenLine> | undefined {
  const sides = [hunk.lines.filter((l) => l.kind !== 'added'), hunk.lines.filter((l) => l.kind !== 'removed')]
  const out = new Map<PatchLine, TokenLine>()
  for (const side of sides) {
    if (side.length === 0) continue
    // Each line ends in a line break, so an empty last line keeps its row (highlightCode drops only the one after it).
    const tokens = highlightCode(h, `${side.map(lineCode).join('\n')}\n`, language)
    if (!tokens || tokens.length !== side.length) return undefined
    side.forEach((line, i) => out.set(line, tokens[i]!))
  }
  return out
}
