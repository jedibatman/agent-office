// Renders an SVG to square PNGs with the Playwright Chromium the web tests use.
//
//   node web/scripts/render-icon.mjs <icon.svg> <size>:<out.png> [<size>:<out.png> ...]
//
// The SVG fills the whole canvas; anything it leaves unpainted stays transparent.
import { readFileSync } from 'node:fs'
import { chromium } from '@playwright/test'

const [svgPath, ...jobs] = process.argv.slice(2)
if (!svgPath || jobs.length === 0) {
  console.error('usage: render-icon.mjs <icon.svg> <size>:<out.png> [<size>:<out.png> ...]')
  process.exit(2)
}

const targets = jobs.map((job) => {
  const at = job.indexOf(':')
  const size = Number(job.slice(0, at))
  const out = job.slice(at + 1)
  if (at < 1 || !Number.isInteger(size) || size < 1 || !out) {
    console.error(`bad job "${job}": expected <size>:<out.png>`)
    process.exit(2)
  }
  return { size, out }
})

const svg = readFileSync(svgPath, 'utf8')
const html = `<!doctype html><html><head><style>
html, body { margin: 0; background: transparent; }
svg { display: block; width: 100vw; height: 100vh; }
</style></head><body>${svg}</body></html>`

const browser = await chromium.launch()
try {
  for (const { size, out } of targets) {
    const page = await browser.newPage({ viewport: { width: size, height: size }, deviceScaleFactor: 1 })
    await page.setContent(html)
    await page.screenshot({ path: out, omitBackground: true })
    await page.close()
    console.log(`${out} (${size} px)`)
  }
} finally {
  await browser.close()
}
