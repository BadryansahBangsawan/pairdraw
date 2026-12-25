import { defineConfig } from '@playwright/test'

/** `bunx playwright test -c packages/docs/.vitepress/viewer/tests`, after `page` is built. */
export default defineConfig({
  testMatch: '*.spec.ts',
  workers: 1,
  outputDir: process.env.PAIRDRAW_VIEWER_RESULTS ?? 'test-results',
  use: { baseURL: 'http://localhost:5298', viewport: { width: 1440, height: 900 } },
  webServer: {
    command: `bunx vite preview --port 5298 --strictPort --config page/vite.config.ts`,
    url: 'http://localhost:5298',
    cwd: import.meta.dirname
  }
})
