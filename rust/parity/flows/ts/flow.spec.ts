import { readdirSync, readFileSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { test, selectors } from '@playwright/test'
import { flowStorageState, flowsOrigin } from './context'
import { runFlow } from './interpreter'
import { parseFlow, type Flow } from './schema'

selectors.setTestIdAttribute('data-test-id')

const flowsRoot = resolve(import.meta.dirname, '..')
const outRoot = process.env.PAIRDRAW_FLOWS_OUT ?? join(flowsRoot, 'recordings')
const only = (process.env.PAIRDRAW_FLOWS ?? '')
  .split(',')
  .map((entry) => entry.trim())
  .filter((entry) => entry.length > 0)

function discoverFlows(): Array<{ file: string; flow: Flow }> {
  const flows: Array<{ file: string; flow: Flow }> = []
  for (const dir of readdirSync(flowsRoot, { withFileTypes: true })) {
    if (!dir.isDirectory() || dir.name === 'ts' || dir.name === 'recordings') continue
    const areaDir = join(flowsRoot, dir.name)
    const files = readdirSync(areaDir)
      .filter((name) => name.endsWith('.yaml'))
      .sort()
    for (const file of files) {
      const path = join(areaDir, file)
      flows.push({ file: path, flow: parseFlow(readFileSync(path, 'utf8'), path) })
    }
  }
  return flows
}

const selected = discoverFlows().filter(({ file, flow }) => {
  if (only.length === 0) return true
  const name = basename(file, '.yaml')
  return only.some((wanted) => wanted === flow.id || wanted === name || wanted === `${flow.id.split('/')[1]}`)
})

if (selected.length === 0) {
  throw new Error(`No flow files match ${JSON.stringify(only)}`)
}

for (const { flow } of selected) {
  test(flow.id, async ({ browser, browserName }, testInfo) => {
    test.skip(testInfo.project.name !== flow.engine, `runs on ${flow.engine}`)
    const origin = flowsOrigin()
    const context = await browser.newContext({
      baseURL: origin,
      viewport: { width: flow.viewport.width, height: flow.viewport.height },
      deviceScaleFactor: flow.viewport.scale,
      colorScheme: 'dark',
      storageState: flowStorageState(origin),
      ...(browserName === 'chromium' ? { permissions: ['clipboard-read', 'clipboard-write'] } : {}),
      acceptDownloads: true
    })
    const page = await context.newPage()
    try {
      await runFlow(page, flow, join(outRoot, flow.id))
    } finally {
      await context.close()
    }
  })
}
