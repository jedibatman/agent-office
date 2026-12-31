// Copying a text and saying so: Code and Diff views' Copy, and what you had typed.

export type Said = 'Copied' | 'Copy failed'

/** How long a copy says what became of it. */
export const SAID_MS = 2_000

/** Puts `text` on the clipboard, and gives the words for what became of it. */
export async function copyText(text: string): Promise<Said> {
  try {
    await navigator.clipboard.writeText(text)
    return 'Copied'
  } catch {
    return 'Copy failed'
  }
}
