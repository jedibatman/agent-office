// Spawns `agent-office service run` on a temporary home with port 0 and
// talks to it like an agent: over the owner-only socket with the token file
// (pairing codes) and through the CLI (publishing). Builds nothing: run
// `pnpm --dir web build` and `cargo build` first. `AO_BIN` picks another
// binary, such as `target/release/agent-office`.

import { type ChildProcess, spawn } from 'node:child_process'
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { request } from 'node:http'
import { basename, dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { crc32, deflateSync } from 'node:zlib'
import type { BrowserContext, Page, Route } from '@playwright/test'

const REPO = fileURLToPath(new URL('../..', import.meta.url))
const BIN = process.env.AO_BIN ? resolve(REPO, process.env.AO_BIN) : join(REPO, 'target/debug/agent-office')
const READY_MS = 20_000
/** The session the harness publishes as. */
export const SESSION = 'e2e-session'

export interface Service {
  /** The temporary folder: holds the home, the log and scratch files. */
  tmp: string
  home: string
  /** The TCP port the service first bound; restarts reuse it. */
  port: number
  origin: string
  proc: ChildProcess
  /** Whether the debug build's test hooks (`/test-hooks/...`) are on. */
  hooks: boolean
  /** More environment for the service, kept across restarts. */
  extra: Record<string, string>
}

/** The stand-ins for `claude` and `/usr/bin/osascript` (groups 5 and 6); the real ones never run in tests. */
export const FAKE_CLAUDE = join(REPO, 'crates/agent-office/tests/fixtures/fake-claude.sh')
export const FAKE_OSASCRIPT = join(REPO, 'crates/agent-office/tests/fixtures/fake-osascript.sh')

/**
 * The environment for the service and the CLI: nothing from the owner's own setup, then `extra`. `HOME` is a
 * folder in `tmp`, so the owner's installed app, LaunchAgents and `~/.local/bin` are never seen or touched.
 * Every one gets the stand-in opener, with test hooks on or off, so no test opens a real app.
 */
function env(tmp: string, home: string, extra: Record<string, string> = {}): NodeJS.ProcessEnv {
  const out: NodeJS.ProcessEnv = {
    ...process.env,
    HOME: join(tmp, 'user'),
    AGENT_OFFICE_HOME: home,
    CLAUDE_CONFIG_DIR: join(tmp, 'config'),
  }
  delete out.AGENT_OFFICE_TEST_HOOKS
  delete out.CLAUDE_CODE_SESSION_ID
  delete out.CLAUDE_CODE_HOST_SESSION_ID
  delete out.CODEX_SESSION_ID
  delete out.CODEX_THREAD_ID
  delete out.CODEX_HOME
  return { ...out, ...extra, AGENT_OFFICE_TEST_OPENER: join(tmp, OPENER) }
}

/** The stand-in for the launcher, in the service's temporary folder, and the files it uses there. */
const OPENER = 'opener.sh'
const OPENER_LOG = 'opener.log'
const OPENER_FAILS = 'opener-fails'

/** Writes the stand-in opener: it records its stdin, then fails while `OPENER_FAILS` exists. */
function writeOpener(tmp: string): void {
  const script = `#!/bin/sh\ncd '${tmp}' || exit 9\ncat >> ${OPENER_LOG}\n[ ! -e ${OPENER_FAILS} ]\n`
  writeFileSync(join(tmp, OPENER), script, { mode: 0o755 })
}

/** Every line the stand-in opener has been given, oldest first: one `open location "<url>"` for each open. */
export function opened(svc: Service): string[] {
  const log = join(svc.tmp, OPENER_LOG)
  return existsSync(log) ? readFileSync(log, 'utf8').split('\n').filter((line) => line !== '') : []
}

/** Makes the stand-in opener fail from now on, or work again. */
export function failOpening(svc: Service, fails: boolean): void {
  if (fails) writeFileSync(join(svc.tmp, OPENER_FAILS), '')
  else rmSync(join(svc.tmp, OPENER_FAILS), { force: true })
}

function launch(tmp: string, home: string, port: number, hooks: boolean, more: Record<string, string>): ChildProcess {
  const log = openSync(join(tmp, 'service.log'), 'a')
  const extra: Record<string, string> = { ...more, AGENT_OFFICE_PORT: String(port) }
  if (hooks) extra.AGENT_OFFICE_TEST_HOOKS = '1'
  const proc = spawn(BIN, ['service', 'run'], {
    env: env(tmp, home, extra),
    stdio: ['ignore', 'ignore', log],
  })
  closeSync(log)
  return proc
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

/** Waits until this start of the service has written `service.json` and answers on its socket. */
async function ready(tmp: string, home: string, proc: ChildProcess): Promise<number> {
  const deadline = Date.now() + READY_MS
  for (;;) {
    if (proc.exitCode !== null) {
      throw new Error(`service exited early (${proc.exitCode}): ${readFileSync(join(tmp, 'service.log'), 'utf8')}`)
    }
    try {
      const info = JSON.parse(readFileSync(join(home, 'service.json'), 'utf8')) as { port: number; pid: number }
      if (info.pid === proc.pid) {
        const ping = await socketRequest(home, 'GET', '/ping')
        if (ping.status === 200) return info.port
      }
    } catch {
      // Not written yet, or not answering yet.
    }
    if (Date.now() > deadline) throw new Error('service never became ready')
    await sleep(20)
  }
}

/**
 * Starts a service on a new temporary home with port 0. `hooks` switches on
 * the debug build's test hooks, such as `holdStore`. `env` adds to the
 * service's environment; `(tmp)` gives the temporary folder, for paths in it.
 */
export async function startService(
  opts: { hooks?: boolean; env?: (tmp: string) => Record<string, string> } = {},
): Promise<Service> {
  const hooks = opts.hooks ?? false
  // A short folder under /tmp keeps the socket path under macOS's limit.
  const tmp = mkdtempSync('/tmp/ao-e2e-')
  const home = join(tmp, 'h')
  writeOpener(tmp)
  const extra = opts.env?.(tmp) ?? {}
  const proc = launch(tmp, home, 0, hooks, extra)
  const port = await ready(tmp, home, proc)
  return { tmp, home, port, origin: `http://127.0.0.1:${port}`, proc, hooks, extra }
}

async function kill(proc: ChildProcess): Promise<void> {
  if (proc.exitCode !== null || proc.signalCode !== null) return
  const exited = new Promise((r) => proc.once('exit', r))
  proc.kill('SIGKILL')
  await exited
}

/** Stops the service and keeps its home, so `restart` can start it again. */
export async function halt(svc: Service): Promise<void> {
  await kill(svc.proc)
}

/** Stops the service (if it is running) and starts it again on the same home and the port it first bound. */
export async function restart(svc: Service): Promise<void> {
  await kill(svc.proc)
  svc.proc = launch(svc.tmp, svc.home, svc.port, svc.hooks, svc.extra)
  await ready(svc.tmp, svc.home, svc.proc)
}

/** Stops the service and removes its temporary folder. */
export async function stopService(svc: Service): Promise<void> {
  await kill(svc.proc)
  rmSync(svc.tmp, { recursive: true, force: true })
}

/** One request over the owner-only socket, with the token from the token file. */
function socketRequest(home: string, method: string, path: string, body?: unknown): Promise<{ status: number; body: unknown }> {
  const token = readFileSync(join(home, 'socket-token'), 'utf8').trim()
  const payload = body === undefined ? undefined : JSON.stringify(body)
  return new Promise((done, fail) => {
    const req = request(
      {
        socketPath: join(home, 'agent-office.sock'),
        method,
        path,
        headers: {
          Host: 'localhost',
          'X-Agent-Office-Token': token,
          ...(payload === undefined ? {} : { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(payload) }),
        },
      },
      (res) => {
        const chunks: Buffer[] = []
        res.on('data', (c: Buffer) => chunks.push(c))
        res.on('end', () => {
          const text = Buffer.concat(chunks).toString('utf8')
          let parsed: unknown = text
          try {
            parsed = JSON.parse(text)
          } catch {
            // Not JSON; keep the text.
          }
          done({ status: res.statusCode ?? 0, body: parsed })
        })
      },
    )
    req.on('error', fail)
    req.end(payload)
  })
}

/** One request over the socket as an agent: for calls the CLI has no command for, or that must not wait for a process to start. */
export function socket(svc: Service, method: string, path: string, body?: unknown): Promise<{ status: number; body: unknown }> {
  return socketRequest(svc.home, method, path, body)
}

/**
 * Connects a wait for `session` (`SESSION` unless given) over the socket, as
 * `agent-office wait` does, and returns a function that ends it. The service
 * counts a wait before it answers the request, so it is connected once this
 * resolves; its own stream never carries the event for that. The service may
 * take up to 15 s to notice that it ended.
 */
export function listen(svc: Service, session = SESSION): Promise<() => void> {
  const token = readFileSync(join(svc.home, 'socket-token'), 'utf8').trim()
  return new Promise((done, fail) => {
    const req = request(
      {
        socketPath: join(svc.home, 'agent-office.sock'),
        path: `/events?session=${encodeURIComponent(session)}`,
        headers: { Host: 'localhost', 'X-Agent-Office-Token': token },
      },
      (res) => {
        // The stream breaks off when the service stops first.
        res.on('error', () => {})
        res.resume()
        if (res.statusCode === 200) done(() => req.destroy())
        else {
          req.destroy()
          fail(new Error(`listening for ${session} failed: ${res.statusCode}`))
        }
      },
    )
    req.on('error', fail)
    req.end()
  })
}

/** Takes the lock on the file it is given, says so, and holds it until its input ends. Node has no call for this. */
const LOCK = `open(my $f, ">", $ARGV[0]) or die $!; flock($f, LOCK_EX | LOCK_NB) or die $!; $| = 1; print "held\n"; <STDIN>`

/**
 * Opens the Codex session `session`, as far as the service can tell: takes the
 * lock Codex holds on an open session's records, in the folder the harness's
 * CLI reports for Codex. Returns a function that closes it again.
 *
 * Refused unless the service has test hooks on: one without them would look for
 * the owner's `codex` and run it once an answer waits for the open session.
 * Only a debug build has test hooks.
 */
export async function openCodexSession(svc: Service, session: string): Promise<() => Promise<void>> {
  if (!svc.hooks || basename(dirname(BIN)) !== 'debug') {
    throw new Error('a Codex session can only be opened with test hooks on, in a debug build: any other service could start the real codex')
  }
  const locks = join(codexRecords(svc), 'thread-writer-locks')
  mkdirSync(locks, { recursive: true })
  const proc = spawn('perl', ['-MFcntl=:flock', '-e', LOCK, join(locks, `${session}.lock`)], { stdio: ['pipe', 'pipe', 'inherit'] })
  const exited = new Promise<void>((done) => proc.once('close', () => done()))
  await new Promise<void>((done, fail) => {
    proc.once('error', fail)
    proc.stdout.once('data', () => done())
    proc.once('exit', (code) => fail(new Error(`the lock wasn't taken: ${code}`)))
  })
  return () => {
    proc.stdin.end()
    return exited
  }
}

/** Where the harness's Codex sessions keep their records: `~/.codex`, in its own home. */
export const codexRecords = (svc: Service) => join(svc.tmp, 'user/.codex')

/**
 * Keeps the store busy for `ms` (debug build, `startService({ hooks: true })`).
 * Store calls run in order, so every call sent after this waits for it.
 */
export async function holdStore(svc: Service, ms: number): Promise<void> {
  const reply = await socketRequest(svc.home, 'POST', '/test-hooks/hold-store', { ms })
  if (reply.status !== 200) throw new Error(`hold-store failed: ${reply.status}`)
}

/**
 * Pairs `page` the way `agent-office open` does, without a launcher: asks
 * the socket for a code, opens `<path>#pair=<code>`, and waits for the
 * pairing request to succeed. The code is never in a process's arguments.
 */
export async function pair(page: Page, svc: Service, path = '/'): Promise<void> {
  const reply = await socketRequest(svc.home, 'POST', '/pair-codes', {})
  const { code } = reply.body as { code: string }
  if (reply.status !== 200 || typeof code !== 'string') throw new Error(`pair-codes failed: ${reply.status}`)
  const paired = page.waitForResponse((r) => r.url() === `${svc.origin}/api/pair` && r.request().method() === 'POST', {
    timeout: 10_000,
  })
  await page.goto(`${svc.origin}${path}#pair=${code}`)
  const res = await paired
  if (res.status() !== 204) throw new Error(`pairing failed: ${res.status()}`)
}

/** The built web app's scripts, and the name each has in the new one. */
const SCRIPTS = readdirSync(join(REPO, 'web/dist/assets')).filter((name) => name.endsWith('.js'))
const newName = (name: string) => name.replace(/\.js$/, '.new.js')
const renamed = (text: string) => SCRIPTS.reduce((t, name) => t.split(name).join(newName(name)), text)

/**
 * Puts a new web app in the place of the built one, for every load and every
 * read of the app shell from now on: the same code under other script names,
 * so a tab that has loaded it is told by its names (`runsNewApp`). `checks`
 * alone makes only what an open tab reads another app's, so that each tab is
 * out of date however often it loads. Returns a function that puts the built
 * one back. A tab reads the shell when its event stream opens: `restart` does that.
 */
export async function newWebApp(context: BrowserContext, svc: Service, only?: 'checks'): Promise<() => Promise<void>> {
  /** Passes on the service's reply to `url` with the scripts renamed; the service may be away. */
  const rename = async (route: Route, url: string) => {
    const response = await route.fetch({ url }).catch(() => undefined)
    if (response) await route.fulfill({ response, body: renamed(await response.text()) })
    else await route.abort('connectionrefused')
  }
  const scripts = (url: URL) => url.origin === svc.origin && url.pathname.endsWith('.new.js')
  const onScript = (route: Route) => rename(route, route.request().url().replace('.new.js', '.js'))
  const shells = (url: URL) => url.origin === svc.origin && !/^\/(api|assets)\//.test(url.pathname)
  const onShell = (route: Route) =>
    only === 'checks' && route.request().isNavigationRequest() ? route.fallback() : rename(route, route.request().url())
  await context.route(scripts, onScript)
  await context.route(shells, onShell)
  // The new app's scripts stay, for the tabs that have it.
  return () => context.unroute(shells, onShell)
}

/** Whether `page` runs the web app `newWebApp` serves. */
export const runsNewApp = (page: Page) => page.evaluate(() => document.querySelector('script[type="module"]')?.outerHTML.includes('.new.js') ?? false)

/** Runs the CLI against the service, as session `SESSION`'s agent would. */
export function cli(svc: Service, ...args: string[]): Promise<{ code: number; stdout: string }> {
  return new Promise((done, fail) => {
    const proc = spawn(BIN, args, { cwd: svc.tmp, env: env(svc.tmp, svc.home), stdio: ['ignore', 'pipe', 'pipe'] })
    let stdout = ''
    let stderr = ''
    proc.stdout.on('data', (c: Buffer) => (stdout += c.toString('utf8')))
    proc.stderr.on('data', (c: Buffer) => (stderr += c.toString('utf8')))
    proc.on('error', fail)
    proc.on('close', (code) => {
      if (code !== 0) process.stderr.write(`agent-office ${args[0]} exited ${code}: ${stderr}\n`)
      done({ code: code ?? -1, stdout })
    })
  })
}

let scratch = 0

/** Writes `value` as JSON to a new file in the service's temporary folder. */
function jsonFile(svc: Service, name: string, value: unknown): string {
  const file = join(svc.tmp, `${name}-${Date.now()}-${scratch++}.json`)
  writeFileSync(file, JSON.stringify(value))
  return file
}

/**
 * Publishes a page as `session` (`SESSION` unless given) and returns its
 * version; throws if the CLI fails. `state` seeds the live state, which the
 * service uses only when the page is created. `flags` are more of the CLI's own.
 */
export async function publish(
  svc: Service,
  id: string,
  type: string,
  title: string,
  data: unknown = {},
  state?: unknown,
  session = SESSION,
  flags: string[] = [],
): Promise<number> {
  const args = ['publish', '--id', id, '--type', type, '--title', title, '--data', jsonFile(svc, id, data)]
  if (state !== undefined) args.push('--state', jsonFile(svc, `${id}-state`, state))
  const out = await cli(svc, ...args, ...flags, '--session', session)
  if (out.code !== 0) throw new Error(`publish ${id} exited ${out.code}`)
  return (JSON.parse(out.stdout) as { version: number }).version
}

/** One PNG chunk: its length, type, data and checksum. */
function pngChunk(type: string, data: Buffer): Buffer {
  const body = Buffer.concat([Buffer.from(type, 'latin1'), data])
  const length = Buffer.alloc(4)
  length.writeUInt32BE(data.length)
  const check = Buffer.alloc(4)
  check.writeUInt32BE(crc32(body))
  return Buffer.concat([length, body, check])
}

/** A valid PNG of one colour, built here so no test image is checked in. */
export function pngBytes(width: number, height: number, rgba: [number, number, number, number]): Buffer {
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width, 0)
  header.writeUInt32BE(height, 4)
  // 8 bits a channel, RGBA; deflate, the standard filters, not interlaced.
  header.set([8, 6, 0, 0, 0], 8)
  // Each row starts with its filter type, 0 for none.
  const row = Buffer.concat([Buffer.from([0]), Buffer.alloc(width * 4, Buffer.from(rgba))])
  const rows = Buffer.concat(Array.from({ length: height }, () => row))
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk('IHDR', header),
    pngChunk('IDAT', deflateSync(rows)),
    pngChunk('IEND', Buffer.alloc(0)),
  ])
}

/** Adds an image with the CLI, as an agent does, and returns its id. The harness's CLI has no stdin, so it goes by file. */
export async function addAsset(svc: Service, bytes: Buffer): Promise<string> {
  const file = join(svc.tmp, `image-${Date.now()}-${scratch++}`)
  writeFileSync(file, bytes)
  const out = await cli(svc, 'asset', 'add', file)
  if (out.code !== 0) throw new Error(`asset add exited ${out.code}`)
  return (JSON.parse(out.stdout) as { asset: string }).asset
}

/** Applies a JSON merge patch to a page's live state and returns the new revision. */
export async function patchState(svc: Service, id: string, patch: unknown): Promise<number> {
  const out = await cli(svc, 'state', id, '--patch', jsonFile(svc, `${id}-patch`, patch))
  if (out.code !== 0) throw new Error(`state ${id} exited ${out.code}`)
  return (JSON.parse(out.stdout) as { revision: number }).revision
}

/** One of M1's page fixtures in `crates/ao-core/tests/fixtures/`, read in place. */
export interface Fixture {
  type: string
  title: string
  data: Record<string, unknown>
  state?: Record<string, unknown>
}

export function fixture(name: string): Fixture {
  return JSON.parse(readFileSync(join(REPO, 'crates/ao-core/tests/fixtures', `${name}.json`), 'utf8')) as Fixture
}

/** Publishes a fixture under `id`, with its own title unless one is given. */
export function publishFixture(svc: Service, id: string, f: Fixture, title = f.title): Promise<number> {
  return publish(svc, id, f.type, title, f.data, f.state)
}

/**
 * Answers `page`'s reads of page `id` with `data`, and `answers` when given,
 * in place of the service's own: a page stored before a rule that its publish
 * would now be refused by (separate-yes-no-from-choices D8). Publish one of
 * the same type under `id` first, and serve it before the page is opened.
 */
export async function serveStored(page: Page, id: string, data: unknown, answers?: unknown[]): Promise<void> {
  await page.route(`**/api/pages/${id}`, async (route) => {
    if (route.request().method() !== 'GET') return route.continue()
    const response = await route.fetch()
    const read = (await response.json()) as Record<string, unknown>
    await route.fulfill({ response, json: { ...read, data, ...(answers ? { answers } : {}) } })
  })
}

/**
 * Posts a lifecycle signal for `session` over the socket, as the plugin's
 * hooks do. The first signal records the session's folder, which names its
 * label (`/u/repos/alpha` reads `alpha`); later publishes don't move it.
 * `hostRef` is the agent host's own reference for the session: with one in
 * the host's form its pages offer to open it. Only a debug build takes the
 * stand-in opener, so a reference is refused for any other.
 */
export async function hook(
  svc: Service,
  session: string,
  signal: string,
  folder = '/u/repos/alpha',
  recordsDir = '/u/.claude',
  hostRef?: string,
): Promise<void> {
  if (hostRef !== undefined && basename(dirname(BIN)) !== 'debug') {
    throw new Error('a session can only be opened in tests of a debug build: any other would open the real app')
  }
  const reply = await socketRequest(svc.home, 'POST', '/signals', {
    session,
    folder,
    records_dir: recordsDir,
    signal,
    ...(hostRef === undefined ? {} : { host_ref: hostRef }),
  })
  if (reply.status !== 204) throw new Error(`signal ${signal} failed: ${reply.status}`)
}

/**
 * Replies to answer `to` on `page` as `SESSION`'s agent, over the socket's
 * reply route, with a new client id; returns the reply's id and its thread.
 */
export async function reply(svc: Service, page: string, to: string, text: string): Promise<{ id: string; thread: string }> {
  const out = await socketRequest(svc.home, 'POST', `/pages/${encodeURIComponent(page)}/replies`, {
    session: SESSION,
    to,
    client_id: `e2e-reply-${Date.now()}-${scratch++}`,
    text,
  })
  if (out.status !== 200) throw new Error(`reply to ${to} failed: ${out.status} ${JSON.stringify(out.body)}`)
  return out.body as { id: string; thread: string }
}

/** Pins or unpins `id` with a `PUT` from the paired `page`: for setting a test up only. */
export async function pin(page: Page, id: string, pinned: boolean): Promise<void> {
  const status = await page.evaluate(
    async ([pageId, on]) => {
      const res = await fetch(`/api/pages/${encodeURIComponent(pageId)}/pin`, {
        method: 'PUT',
        credentials: 'same-origin',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        body: JSON.stringify({ pinned: on }),
      })
      return res.status
    },
    [id, pinned] as const,
  )
  if (status !== 200) throw new Error(`pin ${id} failed: ${status}`)
}

/** Records dialogs, console errors, page errors and CSP violations from now on. */
export async function watchForScript(page: Page): Promise<() => Promise<string[]>> {
  await page.addInitScript(() => {
    const seen: string[] = []
    ;(window as unknown as { __aoViolations: string[] }).__aoViolations = seen
    document.addEventListener('securitypolicyviolation', (e) => seen.push(`${e.violatedDirective} ${e.blockedURI}`))
  })
  const problems: string[] = []
  page.on('dialog', (d) => {
    problems.push(`dialog: ${d.message()}`)
    void d.dismiss()
  })
  page.on('console', (m) => {
    if (m.type() === 'error') problems.push(`console: ${m.text()}`)
  })
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`))
  return async () => {
    const violations = await page.evaluate(() => (window as unknown as { __aoViolations: string[] }).__aoViolations)
    return [...problems, ...violations.map((v) => `csp: ${v}`)]
  }
}

/** Drags the mouse over `text` in the report, from its first character to its last. */
export async function selectInReport(page: Page, text: string): Promise<void> {
  const box = await page.evaluate((wanted) => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const at = (node.nodeValue ?? '').indexOf(wanted)
      if (at < 0) continue
      const range = document.createRange()
      range.setStart(node, at)
      range.setEnd(node, at + wanted.length)
      const rects = [...range.getClientRects()]
      const first = rects[0]
      const last = rects[rects.length - 1]
      if (!first || !last) break
      return { x1: first.left + 1, y1: first.top + first.height / 2, x2: last.right - 1, y2: last.top + last.height / 2 }
    }
    throw new Error(`text not found: ${wanted}`)
  }, text)
  await page.mouse.move(box.x1, box.y1)
  await page.mouse.down()
  await page.mouse.move(box.x2, box.y2, { steps: 8 })
  await page.mouse.up()
}

/** The Comment control at a finished selection's end (add-comment-popover D2, D4). */
export const commentControl = (page: Page) => page.getByRole('group', { name: 'Comment on the selection' })

/**
 * Finishes a selection made by script, as a key released with no pointer
 * down does (D2): Shift, which moves nothing.
 */
export async function finishSelection(page: Page): Promise<void> {
  await page.keyboard.press('Shift')
}
