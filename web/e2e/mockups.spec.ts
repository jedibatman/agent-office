import { type Page, expect, test } from '@playwright/test'
import { type Service, pair, pngBytes, publish, startService, stopService } from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

/** browser-access Strict CSP's string, copied so a change to the service's fails here. */
const CSP =
  "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue"

/** The spike's image: 4 by 4, one colour, fully opaque. */
const COLOUR: [number, number, number, number] = [200, 40, 90, 255]
const PNG = pngBytes(4, 4, COLOUR)

/** Opens a paired checks page and returns the CSP its document came with. */
async function openPage(page: Page, id: string): Promise<string | undefined> {
  await publish(svc, id, 'checks', 'A Page For Images')
  const shell = page.waitForResponse((r) => r.request().isNavigationRequest())
  await pair(page, svc, `/pages/${id}`)
  await expect(page.getByRole('heading', { name: 'A Page For Images' })).toBeVisible()
  return (await shell).headers()['content-security-policy']
}

test('bitmap_from_fetched_bytes_draws_under_the_csp', async ({ page }) => {
  expect(await openPage(page, 'canvas-1')).toBe(CSP)
  // In a task of the page's own, since DevTools may bend the rules for code it evaluates.
  const result = await page.evaluate((bytes) => {
    const violations: string[] = []
    document.addEventListener('securitypolicyviolation', (e) => violations.push(e.effectiveDirective))
    return new Promise<{ pixel: number[]; sides: number[]; violations: string[] }>((resolve, reject) =>
      setTimeout(() => {
        void (async () => {
          const bitmap = await createImageBitmap(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
          const canvas = document.createElement('canvas')
          canvas.width = bitmap.width
          canvas.height = bitmap.height
          document.body.append(canvas)
          const context = canvas.getContext('2d')
          if (!context) throw new Error('no 2d context')
          context.drawImage(bitmap, 0, 0)
          const pixel = [...context.getImageData(1, 1, 1, 1).data]
          // A violation is reported in a later task; give it time to arrive.
          await new Promise((r) => setTimeout(r, 250))
          resolve({ pixel, sides: [bitmap.width, bitmap.height], violations })
        })().catch(reject)
      }),
    )
  }, [...PNG])
  expect(result).toEqual({ pixel: COLOUR, sides: [4, 4], violations: [] })
})

test('blob_image_url_is_refused_under_the_csp', async ({ page }) => {
  expect(await openPage(page, 'blob-1')).toBe(CSP)
  const result = await page.evaluate((bytes) => {
    const violations: string[] = []
    document.addEventListener('securitypolicyviolation', (e) => violations.push(e.effectiveDirective))
    return new Promise<{ outcome: string; violations: string[] }>((resolve) =>
      setTimeout(() => {
        const image = new Image()
        const settle = (outcome: string) => setTimeout(() => resolve({ outcome, violations }), 250)
        image.addEventListener('load', () => settle('loaded'))
        image.addEventListener('error', () => settle('refused'))
        image.src = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
      }),
    )
  }, [...PNG])
  expect(result).toEqual({ outcome: 'refused', violations: ['img-src'] })
})
