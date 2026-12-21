import { readdirSync, readFileSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { test, selectors } from '@playwright/test'
import { flowStorageState, flowsOrigin } from './context'
import { runFlow } from './interpreter'
import { startLocalPageServer } from './page-server'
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
    const pageServer = flow.browser ? await startLocalPageServer() : null
    try {
      if (pageServer) {
        await page.exposeFunction('__pairdrawFlowBrowserFetch', async (rawUrl: string) => {
          const parsed = new URL(rawUrl)
          if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
            throw new Error('The browser opens http and https addresses only')
          }
          const res = await fetch(parsed.href)
          const html = await res.text()
          const match = /<title>([^<]*)<\/title>/i.exec(html)
          return { url: res.url || parsed.href, title: match?.[1] ?? '' }
        })
        await page.exposeFunction('__pairdrawFlowBrowserShot', async (baseUrl: string) => {
          const shotUrl = new URL('/shot.png', baseUrl).href
          const res = await fetch(shotUrl)
          const buf = Buffer.from(await res.arrayBuffer())
          return buf.toString('base64')
        })
        await page.addInitScript(() => {
          type Listener = { event: string; handler: number }
          const callbacks = new Map<number, (payload: unknown) => void>()
          const listeners = new Map<number, Listener>()
          let nextCb = 1
          let nextEv = 1
          let currentUrl = ''
          const emit = (eventName: string, payload: unknown) => {
            for (const [id, entry] of listeners.entries()) {
              if (entry.event === eventName) {
                callbacks.get(entry.handler)?.({ event: eventName, id, payload })
              }
            }
          }
          const win = window as unknown as Record<string, unknown>
          win.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
            unregisterListener: (eventName: string, eventId: number) => {
              const entry = listeners.get(eventId)
              if (entry && entry.event === eventName) listeners.delete(eventId)
            }
          }
          win.__TAURI_INTERNALS__ = {
            metadata: {
              currentWindow: { label: 'main' },
              currentWebview: { label: 'main', windowLabel: 'main' }
            },
            transformCallback: (cb: (payload: unknown) => void, once = false) => {
              const id = nextCb++
              callbacks.set(id, (payload) => {
                if (once) callbacks.delete(id)
                cb(payload)
              })
              return id
            },
            unregisterCallback: (id: number) => {
              callbacks.delete(id)
            },
            invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
              if (cmd === 'plugin:event|listen') {
                const id = nextEv++
                listeners.set(id, { event: String(args.event), handler: Number(args.handler) })
                return id
              }
              if (cmd === 'plugin:event|unlisten') {
                listeners.delete(Number(args.eventId))
                return null
              }
              if (cmd === 'browser_open' || cmd === 'browser_navigate') {
                const fetcher = win.__pairdrawFlowBrowserFetch as (
                  url: string
                ) => Promise<{ url: string; title: string }>
                const report = await fetcher(String(args.url ?? ''))
                currentUrl = report.url
                emit('browser:page', report)
                return null
              }
              if (cmd === 'browser_close') {
                currentUrl = ''
                emit('browser:closed', null)
                return null
              }
              if (cmd === 'browser_screenshot') {
                const shotFn = win.__pairdrawFlowBrowserShot as (url: string) => Promise<string>
                return shotFn(currentUrl)
              }
              if (
                cmd === 'browser_back' ||
                cmd === 'browser_forward' ||
                cmd === 'browser_reload' ||
                cmd === 'browser_set_zoom' ||
                cmd === 'browser_set_device'
              ) {
                return null
              }
              if (
                cmd === 'list_recovery_snapshots' ||
                cmd === 'list_recent_files' ||
                cmd.startsWith('take_pending_')
              ) {
                return []
              }
              if (cmd === 'get_media_credentials_status' || cmd === 'read_credentials_status') {
                return {}
              }
              return null
            }
          }
        })
      }
      await runFlow(page, flow, join(outRoot, flow.id), pageServer?.url)
    } finally {
      if (pageServer) await pageServer.close()
      await context.close()
    }
  })
}
