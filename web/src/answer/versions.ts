// Earlier versions' data, each with the type its page had then
// (change-page-type D10): read once, for a pre-fill, a restore, or the names
// of what you had typed or answered.

import { ApiError, fetchVersion } from '../api'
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
  /** Keeps `version`, which is in hand. */
  keep(page: PageKey, version: number, type: PageType, data: PageData | undefined): void
  /**
   * `version` as kept, else read from the service, asked once at a time.
   * Undefined for one the service no longer keeps, which isn't asked for
   * again, and for a read that fails, which the next one tries again.
   */
  read(page: PageKey, version: number): Promise<VersionData | undefined>
}

export function createVersionReads(): VersionReads {
  const kept = new Map<string, VersionData>()
  /** The versions the service said it no longer keeps. */
  const gone = new Set<string>()
  const reading = new Map<string, Promise<VersionData | undefined>>()
  const keyOf = (page: PageKey, version: number) => `${page.id}:${page.created_ms}:${version}`

  function keep(page: PageKey, version: number, type: PageType, data: PageData | undefined): VersionData {
    const got = { type, data }
    kept.set(keyOf(page, version), got)
    return got
  }

  async function ask(page: PageKey, version: number): Promise<VersionData | undefined> {
    try {
      const got = await fetchVersion(page.id, version)
      return keep(page, version, got.page_type, answerData(got.page_type, got.data))
    } catch (e) {
      if (e instanceof ApiError && e.code === 'version_gone') gone.add(keyOf(page, version))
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
      if (known || gone.has(key)) return Promise.resolve(known)
      const running = reading.get(key) ?? ask(page, version)
      reading.set(key, running)
      return running
    },
  }
}
