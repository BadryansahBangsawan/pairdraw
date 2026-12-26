import { resolve } from 'node:path'
import { defineConfig } from '@playwright/test'
import { flowStorageState, flowsOrigin, flowsPort } from './context'

const root = resolve(import.meta.dirname, '../../../..')
const origin = flowsOrigin()
const port = flowsPort()
const mcpPort = process.env.PAIRDRAW_FLOWS_MCP_PORT ?? '7611'

export default defineConfig({
  testDir: import.meta.dirname,
  testMatch: '**/*.spec.ts',
  timeout: 180_000,
  workers: 1,
  fullyParallel: false,
  reporter: [['list']],
  projects: [
    { name: 'chromium', use: { browserName: 'chromium' } },
    { name: 'webkit', use: { browserName: 'webkit' } }
  ],
  use: {
    baseURL: origin,
    viewport: { width: 1280, height: 800 },
    deviceScaleFactor: 2,
    colorScheme: 'dark',
    timezoneId: 'Asia/Jayapura',
    testIdAttribute: 'data-test-id',
    actionTimeout: 10_000,
    storageState: flowStorageState(origin)
  },
  webServer: [
    {
      command: `bun run dev --config rust/parity/flows/ts/vite.config.ts --port ${port} --strictPort`,
      cwd: root,
      url: origin,
      env: {
        PAIRDRAW_DEV_ORIGIN: origin,
        PAIRDRAW_DEV_MCP_PORT: mcpPort,
        PORTLESS_URL: '',
        PAIRDRAW_DEV_AGENTS: '0'
      },
      reuseExistingServer: process.env.PAIRDRAW_FLOWS_REUSE_SERVER === '1',
      timeout: 180_000
    }
  ]
})
