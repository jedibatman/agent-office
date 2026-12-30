import { defineConfig, devices } from '@playwright/test'

// Chromium only, one worker: each test starts its own service through
// e2e/harness.ts. Build the UI and the binary first (pnpm build, cargo build).
export default defineConfig({
  testDir: 'e2e',
  workers: 1,
  fullyParallel: false,
  // A `test.only` left behind would run alone and pass; GitHub sets CI.
  forbidOnly: !!process.env.CI,
  // GitHub's machines are shared and slow enough to upset a test's timing now and then. A test that
  // passes when tried again is reported as flaky, and is worth fixing: a fault that happens only now
  // and then could pass this way.
  retries: process.env.CI ? 2 : 0,
  timeout: 30_000,
  reporter: 'list',
  use: { trace: 'off' },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
})
