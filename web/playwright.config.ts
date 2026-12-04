import { defineConfig, devices } from '@playwright/test'

// Chromium only, one worker: each test starts its own service through
// e2e/harness.ts. Build the UI and the binary first (pnpm build, cargo build).
export default defineConfig({
  testDir: 'e2e',
  workers: 1,
  fullyParallel: false,
  retries: 0,
  timeout: 30_000,
  reporter: 'list',
  use: { trace: 'off' },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
})
