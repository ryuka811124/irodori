import { defineConfig } from '@playwright/test'

// One server, one display and one story that builds on itself. BROWSER_CHANNEL=chrome uses the installed Chrome.
export default defineConfig({
  testDir: 'e2e',
  workers: 1,
  timeout: 45_000,
  use: { channel: process.env.BROWSER_CHANNEL || undefined, viewport: { width: 1600, height: 900 }, locale: 'ja-JP', timezoneId: 'Asia/Tokyo' },
})
