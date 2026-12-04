import { type Page, expect, test } from '@playwright/test'
import { type Service, fixture, pair, patchState, publish, publishFixture, startService, stopService } from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

/** Records dialogs, console errors, page errors and CSP violations from now on. */
async function watchForScript(page: Page): Promise<() => Promise<string[]>> {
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

const main = (page: Page) => page.locator('main')

/** How many times `text` appears in the main area's text. */
async function occurrences(page: Page, text: string): Promise<number> {
  return ((await main(page).textContent()) ?? '').split(text).length - 1
}
const named = (page: Page, name: string) => page.getByRole('heading', { name, exact: true })
const heading = (page: Page, name: string) => main(page).getByRole('heading', { name, exact: true })

test('each_page_type_renders_from_fixture', async ({ page }) => {
  // The work fixture's rows are dated 11/29–12/2/2026; fix the clock so Stale and Done hold.
  await page.clock.setFixedTime(new Date('2026-12-03T12:00:00Z'))
  for (const name of ['options', 'decisions', 'plan', 'draft', 'checks', 'work']) {
    await publishFixture(svc, `fx-${name}`, fixture(name))
  }
  await pair(page, svc, '/pages/fx-options')

  // Options: questions, option cards, Recommended, pros and cons, the Other
  // option and the note box (both defaults), Answer by, the item link.
  await expect(page.getByRole('heading', { level: 1, name: 'How Should Lab-03 Get Its Secrets?' })).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Lab-03 bring-up' })).toHaveAttribute('href', 'https://example.com/')
  await expect(main(page).locator('.item')).toHaveText('For Lab-03 bring-up')
  await expect(main(page).getByText('Answer by 12/9/2026')).toBeVisible()
  await expect(main(page).getByText('Two choices block the plan.')).toBeVisible()
  await expect(heading(page, 'Secret Source')).toBeVisible()
  await expect(heading(page, 'Rollout Order')).toBeVisible()
  await expect(main(page).locator('code', { hasText: 'hydrate.py' })).toBeVisible()
  for (const option of ['Secrets Library + Hydrate Job', 'Direct AWS Read', 'After Lab-02', 'Together']) {
    await expect(page.getByRole('radio', { name: option })).toBeEnabled()
  }
  await expect(page.getByRole('radio', { name: 'Other' })).toHaveCount(2)
  await expect(main(page).getByText('Recommended', { exact: true })).toHaveCount(2)
  await expect(main(page).getByText('No new IAM')).toBeVisible()
  await expect(main(page).getByText('Diverges from lab-01/lab-02')).toBeVisible()
  await expect(main(page).getByText('About 1 day')).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Note' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeVisible()
  // Picking Other opens its text box.
  await page.getByRole('radio', { name: 'Other' }).first().check()
  await expect(page.getByRole('textbox', { name: 'Other answer for Secret Source' })).toBeVisible()

  // Decisions: each ask with its kind, change, reason and risk, and the default choices.
  await page.goto(`${svc.origin}/pages/fx-decisions`)
  await expect(page.getByRole('heading', { level: 1, name: 'Live Steps After Merge' })).toBeVisible()
  await expect(heading(page, 'Delete CloudConsole Volume on Lab-01')).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Post the Evidence Comment' })).toHaveAttribute('href', 'https://example.com/')
  await expect(heading(page, 'Split Metrics Clean-up Into Its Own Item')).toBeVisible()
  await expect(main(page).getByText('Live Write', { exact: true })).toBeVisible()
  await expect(main(page).getByText('Tracker Write', { exact: true })).toHaveCount(2)
  await expect(main(page).getByText('Saved connections are lost; none are in use.')).toBeVisible()
  for (const choice of ['Approve', 'Reject', 'Defer']) {
    await expect(page.getByRole('radio', { name: choice, exact: true })).toHaveCount(3)
  }
  await expect(page.getByRole('textbox', { name: 'Note on Delete CloudConsole Volume on Lab-01' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeVisible()

  // Plan: sections with their questions inline, and the verdict.
  await page.goto(`${svc.origin}/pages/fx-plan`)
  await expect(page.getByRole('heading', { level: 1, name: 'Plan: Visitor Sign-In for Lab-01' })).toBeVisible()
  for (const h of ['1. Gate the Ingress', '2. Read Back', '3. Lab-02', 'Gate Placement', 'Soak Before Lab-02']) {
    await expect(heading(page, h)).toBeVisible()
  }
  await expect(main(page).locator('strong', { hasText: '302' })).toBeVisible()
  await expect(main(page).getByText('Staging stays on the private network')).toBeVisible()
  await expect(heading(page, 'Other Decisions')).toHaveCount(0)
  const gate = main(page).locator('section', { has: named(page, '1. Gate the Ingress') })
  await expect(gate.getByRole('radio', { name: 'Ingress Annotation' })).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Approve Plan' })).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Request Changes' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Submit Review' })).toBeVisible()

  // Draft: cards with target, counter, Edit Text and Reset, verdicts, and the questions.
  await page.goto(`${svc.origin}/pages/fx-draft`)
  await expect(page.getByRole('heading', { level: 1, name: 'Push and Open the PR' })).toBeVisible()
  await expect(heading(page, 'Lower Trace Sampling on Lab-02')).toBeVisible()
  await expect(heading(page, 'Heads-Up to Systematic')).toBeVisible()
  await expect(main(page).getByText('PR Description', { exact: true })).toBeVisible()
  await expect(main(page).getByText('Slack Draft · #platform', { exact: true })).toBeVisible()
  // An editable draft without `markdown` shows its text as typed.
  await expect(main(page).getByText('## Summary', { exact: false })).toBeVisible()
  await expect(main(page).getByText('141 / 4000')).toBeVisible()
  await expect(main(page).getByText('Created as a draft only; you send it.')).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Approve', exact: true })).toHaveCount(2)
  await expect(page.getByRole('radio', { name: 'Change', exact: true })).toHaveCount(2)
  await expect(page.getByRole('radio', { name: 'Skip', exact: true })).toHaveCount(2)
  await expect(heading(page, 'Open the PR As')).toBeVisible()
  await expect(page.getByRole('radio', { name: 'I\'ll Send It Myself' })).toBeVisible()
  const pr = main(page).locator('section', { has: named(page, 'Lower Trace Sampling on Lab-02') })
  await pr.getByRole('button', { name: 'Edit Text' }).click()
  const editor = pr.getByRole('textbox', { name: 'Text of Lower Trace Sampling on Lab-02' })
  await editor.fill('Shorter.')
  await expect(pr.getByText('8 / 4000')).toBeVisible()
  await pr.getByRole('button', { name: 'Reset to Agent Text' }).click()
  await expect(editor).toHaveCount(0)
  await expect(pr.getByText('141 / 4000')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Submit Review' })).toBeVisible()

  // Checks: the pass count, steps in order with their states, and the status.
  await page.goto(`${svc.origin}/pages/fx-checks`)
  await expect(page.getByRole('heading', { level: 1, name: 'Readback: Clock Plain HTTP on Lab-02' })).toBeVisible()
  await expect(main(page).getByText('2 of 4 passed')).toBeVisible()
  await expect(main(page).getByText('Running the live checks against trunk at `aad2b654`.')).toBeVisible()
  const steps = main(page).locator('.step-name')
  await expect(steps).toHaveText(['Flux Reconciled', 'Listener Present', 'Plain HTTP Returns 200', 'TV Display Check'])
  await expect(main(page).locator('.step-state')).toHaveText(['Pass', 'Pass', 'Running', 'Skipped'])
  await expect(main(page).getByText('Waived by the owner.')).toBeVisible()
  await expect(page.getByRole('button', { name: /^Submit/ })).toHaveCount(0)

  // Work: Waiting on You, In Progress and Done, with the Stale tag (staleHours 48).
  await page.goto(`${svc.origin}/pages/fx-work`)
  await expect(page.getByRole('heading', { level: 1, name: 'Work Status' })).toBeVisible()
  const section = (name: string) => main(page).locator('section', { has: named(page, name) })
  await expect(section('Waiting on You').locator('.work-name')).toHaveText(['Visitor sign-in rollout'])
  await expect(section('In Progress').locator('.work-name')).toHaveText(['Lab-02 trace sampling', 'Retire CloudConsole'])
  await expect(section('Done').locator('.work-name')).toHaveText(['PTP grandmaster start gate'])
  const row = (name: string) => main(page).locator('li', { has: page.locator('.work-name', { hasText: name }) })
  await expect(row('Retire CloudConsole').getByText('Stale', { exact: true })).toBeVisible()
  await expect(row('Lab-02 trace sampling').getByText('Stale', { exact: true })).toHaveCount(0)
  await expect(row('Lab-02 trace sampling').getByRole('link', { name: 'Lower Trace Sampling on Lab-02' })).toBeVisible()
  await expect(row('Visitor sign-in rollout').getByText('Review the plan and its two decisions.')).toBeVisible()
  await expect(row('Visitor sign-in rollout').getByRole('link', { name: 'Open Page' })).toHaveAttribute(
    'href',
    'http://127.0.0.1:4790/p/11791-plan',
  )
})

test('agent_html_in_fields_renders_as_text', async ({ page }) => {
  const problems = await watchForScript(page)
  const img = '<img src=x onerror=alert(1)>'
  const script = '<script>alert(1)</script>'
  const hostile = `${img} ${script}`
  await publish(svc, 'hostile', 'options', hostile, {
    summary: hostile,
    item: { name: hostile, url: 'https://example.com/' },
    questions: [
      {
        id: 'q',
        title: hostile,
        why: hostile,
        options: [{ id: 'a', name: hostile, summary: hostile, pros: [hostile], cons: [hostile], cost: hostile }],
      },
    ],
  })
  await publish(svc, 'hostile-checks', 'checks', 'Hostile Checks', { summary: hostile }, {
    status: hostile,
    order: ['s'],
    steps: { s: { name: hostile, state: 'fail', detail: hostile } },
  })
  await pair(page, svc, '/pages/hostile')

  await expect(page.getByRole('heading', { level: 1 })).toHaveText(hostile)
  await expect(page.getByRole('radio', { name: hostile })).toBeVisible()
  // Title, item, summary, question (and its fieldset legend), why, option
  // name, its summary, pro, con and cost all show the text as typed.
  expect(await occurrences(page, hostile)).toBe(11)
  await expect(main(page).locator('img, script, iframe, object, embed, svg')).toHaveCount(0)

  await page.goto(`${svc.origin}/pages/hostile-checks`)
  await expect(page.getByRole('heading', { level: 1, name: 'Hostile Checks' })).toBeVisible()
  // Summary, status, step name and detail.
  expect(await occurrences(page, hostile)).toBe(4)
  await expect(main(page).locator('img, script, iframe, object, embed, svg')).toHaveCount(0)

  expect(await problems()).toEqual([])
})

test('markdown_javascript_link_is_plain_text', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'js-link', 'options', 'A Page With a Bad Link', {
    summary: 'Do not [click](javascript:alert(1)) but [read](https://example.com/read).',
    questions: [],
  })
  await pair(page, svc, '/pages/js-link')
  await expect(page.getByRole('heading', { level: 1, name: 'A Page With a Bad Link' })).toBeVisible()
  await expect(main(page).getByText('click')).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'click' })).toHaveCount(0)
  await expect(main(page).getByRole('link', { name: 'read' })).toHaveAttribute('href', 'https://example.com/read')
  await expect(main(page).locator('[href^="javascript" i]')).toHaveCount(0)
  await main(page).getByText('click').click()
  expect(await problems()).toEqual([])
})

test('closed_page_shows_result_and_disables_choices', async ({ page }) => {
  await publishFixture(svc, 'to-close', fixture('options'))
  await pair(page, svc, '/pages/to-close')
  await expect(page.getByRole('radio', { name: 'Direct AWS Read' })).toBeEnabled()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeEnabled()
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })

  await patchState(svc, 'to-close', {
    closed: true,
    status: 'Applied.',
    result: {
      heading: 'What Happened',
      text: 'Went with **the library**.',
      rows: [{ name: 'Lab-03 secrets PR', url: 'https://example.com/pr/12', outcome: 'Merged', note: 'Squashed.' }],
    },
  })

  // Shown live, without a reload.
  await expect(heading(page, 'What Happened')).toBeVisible()
  expect(await page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark)).toBe(1)
  await expect(main(page).locator('strong', { hasText: 'the library' })).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Lab-03 secrets PR' })).toHaveAttribute('href', 'https://example.com/pr/12')
  await expect(main(page).getByText('Merged', { exact: true })).toBeVisible()
  await expect(main(page).getByText('Squashed.')).toBeVisible()
  await expect(main(page).getByText('Applied.')).toBeVisible()
  await expect(main(page).getByText('Closed', { exact: true })).toBeVisible()
  const radios = page.getByRole('radio')
  await expect(radios).toHaveCount(6)
  for (const radio of await radios.all()) await expect(radio).toBeDisabled()
  await expect(page.getByRole('textbox', { name: 'Note' })).toBeDisabled()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeDisabled()
})
