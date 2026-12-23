// The two verbs a comment starts with (add-comments-everywhere D2): Comment is
// feedback the agent may act on; Ask wants an answer in the thread, and
// nothing changed because of it.

export type Verb = 'comment' | 'ask'

/** Each verb's word, how it names what it is on, the line under its box's heading, and what a send says. */
export const VERBS: Record<Verb, { word: string; on: string; note?: string; sent: string }> = {
  comment: { word: 'Comment', on: 'Comment on', sent: 'Comment sent' },
  ask: { word: 'Ask', on: 'Ask about', note: 'The agent answers here and changes nothing.', sent: 'Question sent' },
}
