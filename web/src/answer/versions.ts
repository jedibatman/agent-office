// Earlier versions' data, each with the type its page had then
// (change-page-type D10): read once, for a pre-fill, a restore, or the names
// of what you had typed or answered.

import { fetchVersion } from '../api'
import { answerData } from '../pages/defaults'
import type { PageType, PageWithAnswers } from '../types'
import type { PageData } from './types'

export interface VersionData {
  type: PageType
  /** Undefined for a type you don't answer. */
  data: PageData | undefined
}

/** What tells a page from another published again under its id. */
type PageKey = Pick<PageWithAnswers, 'id' | 'created_ms'>

export interface VersionReads {
  /** What is kept of `version`, if anything. */
  peek(page: PageKey, version: number): VersionData | undefined
  /** Keeps `version`, which is in hand: `data` as the service gives it. */
  keep(page: PageKey, version: number, type: PageType, data: unknown): void
  /**
   * `version` as kept, else read from the service, asked once at a time. A
   * read that fails gives undefined, and the next one tries again.
   */
  read(page: PageKey, version: number): Promise<VersionData | undefined>
}

export function createVersionReads(): VersionReads {
  const kept = new Map<string, VersionData>()
  const reading = new Map<string, Promise<VersionData | undefined>>()
  const keyOf = (page: PageKey, version: number) => `${page.id}:${page.created_ms}:${version}`

  function keep(page: PageKey, version: number, type: PageType, data: unknown): VersionData {
    const got = { type, data: answerData(type, data) }
    kept.set(keyOf(page, version), got)
    return got
  }

  async function ask(page: PageKey, version: number): Promise<VersionData | undefined> {
    try {
      const got = await fetchVersion(page.id, version)
      return keep(page, version, got.page_type, got.data)
    } catch {
      return undefined
    } finally {
      reading.delete(keyOf(page, version))
    }
  }

  return {
    peek: (page, version) => kept.get(keyOf(page, version)),
    keep: (page, version, type, data) => void keep(page, version, type, data),
    read(page, version) {
      const key = keyOf(page, version)
      const known = kept.get(key)
      if (known) return Promise.resolve(known)
      const running = reading.get(key) ?? ask(page, version)
      reading.set(key, running)
      return running
    },
  }
}
