// The one way the UI calls the service's `/api`.

import { ref } from 'vue'
import type { PageData } from './answer/types'
import type { ErrorBody, PreviewsReply, Settings, StopReply, UnattendedReply } from './types'

/** A refusal or failure: the HTTP status (0 for a network error) and the service's code. */
export class ApiError extends Error {
  readonly status: number
  readonly code: string

  constructor(status: number, code: string, detail: string) {
    super(detail)
    this.name = 'ApiError'
    this.status = status
    this.code = code
  }
}

/** Set by any 401 from the API, cleared by any success: the browser needs pairing. */
export const unpaired = ref(false)

/** The methods the UI calls the API with. */
export type Method = 'GET' | 'POST' | 'PUT' | 'DELETE'

/** The header every `/api` request carries. */
export const HEADERS = { 'X-Agent-Office': '1' } as const

function isErrorBody(value: unknown): value is ErrorBody {
  const v = value as Partial<ErrorBody> | null
  return typeof v === 'object' && v !== null && typeof v.code === 'string' && typeof v.detail === 'string'
}

/**
 * Calls the API with the custom header and same-origin cookies. Resolves to
 * the JSON reply (undefined for 204); rejects with an `ApiError`.
 */
export async function api<T>(method: Method, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = { ...HEADERS }
  const init: RequestInit = { method, headers, credentials: 'same-origin' }
  if (body !== undefined) {
    headers['Content-Type'] = 'application/json'
    init.body = JSON.stringify(body)
  }
  let res: Response
  try {
    res = await fetch(path, init)
  } catch (e) {
    throw new ApiError(0, 'network', e instanceof Error ? e.message : 'network error')
  }
  if (res.status === 401) unpaired.value = true
  if (!res.ok) {
    const parsed: unknown = await res.json().catch(() => undefined)
    if (isErrorBody(parsed)) throw new ApiError(res.status, parsed.code, parsed.detail)
    throw new ApiError(res.status, `http_${res.status}`, res.statusText || `HTTP ${res.status}`)
  }
  unpaired.value = false
  if (res.status === 204) return undefined as T
  return (await res.json()) as T
}

/** `GET /api/settings`. */
export function readSettings(): Promise<Settings> {
  return api<Settings>('GET', '/api/settings')
}

/** `POST /api/page-previews`: up to 50 pages without their answers, in one read. */
export function readPreviews(ids: string[]): Promise<PreviewsReply> {
  return api<PreviewsReply>('POST', '/api/page-previews', { ids })
}

/**
 * Turns the unattended setting on or off. On waits for the dialog on the
 * Mac (up to a minute) and is carried out only for its Turn On.
 */
export function setUnattended(on: boolean): Promise<UnattendedReply> {
  return api<UnattendedReply>('POST', '/api/settings/unattended', { on })
}

/**
 * `GET /api/pages/{id}/versions/{v}`: a version of the page the store still
 * keeps. A pruned or never-published version rejects with `version_gone`.
 */
export function fetchVersion(pageId: string, version: number): Promise<{ version: number; data: PageData }> {
  return api<{ version: number; data: PageData }>(
    'GET',
    `/api/pages/${encodeURIComponent(pageId)}/versions/${version}`,
  )
}

/** Stops the open unattended run of the page's owner session, if there is one. */
export function stopRun(pageId: string): Promise<StopReply> {
  return api<StopReply>('POST', `/api/pages/${encodeURIComponent(pageId)}/stop`, {})
}
