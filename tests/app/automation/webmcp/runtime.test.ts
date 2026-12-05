import 'fake-indexeddb/auto'
import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as v from 'valibot'
import type { WebMCP } from 'webmcp-types'

import * as layoutModule from '@pairdraw/core/layout'
import { allowDesignValue, createDesignMemory } from '@pairdraw/scene-graph/design-memory'

import { webmcpMode } from '@/app/automation/webmcp/preferences'
import { startWebMCP, webmcpRuntime } from '@/app/automation/webmcp/runtime'
import { closeTab, createTab, getTabsSnapshot } from '@/app/tabs'

import { setupGlobals } from '#tests/helpers/automation/globals'
import { asDouble } from '#tests/helpers/doubles'

const webmcpReplySchema = v.union([
  v.object({
    ok: v.literal(true),
    result: v.unknown()
  }),
  v.object({
    ok: v.literal(false),
    error: v.string()
  })
])

type WebMCPReply = v.InferOutput<typeof webmcpReplySchema>

function createModelContext() {
  const tools = new Map<string, WebMCP.ModelContextTool>()
  const context = asDouble<WebMCP.ModelContext>({
    async registerTool(
      tool: WebMCP.ModelContextTool,
      options?: WebMCP.ModelContextRegisterToolOptions
    ) {
      tools.set(tool.name, tool)
      options?.signal?.addEventListener('abort', () => tools.delete(tool.name), { once: true })
    }
  })
  return { context, tools }
}

async function waitForReady(): Promise<void> {
  for (let i = 0; i < 50; i++) {
    if (webmcpRuntime.status === 'ready') return
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 0)
    })
  }
  throw new Error(`WebMCP runtime did not become ready (status: ${webmcpRuntime.status})`)
}

function parseReply(raw: unknown): WebMCPReply {
  const parsed = v.safeParse(v.pipe(v.string(), v.parseJson(), webmcpReplySchema), raw)
  if (!parsed.success) {
    throw new Error(`Unexpected WebMCP reply: ${String(raw)}`)
  }
  return parsed.output
}

let stopWebMCP: (() => void) | undefined

beforeEach(async () => {
  setupGlobals()
  vi.spyOn(layoutModule, 'computeAllLayouts').mockReturnValue(undefined)
  for (const tab of getTabsSnapshot()) {
    await closeTab(tab.id, 'discard')
  }
})

afterEach(async () => {
  stopWebMCP?.()
  stopWebMCP = undefined
  webmcpMode.value = 'off'
  vi.restoreAllMocks()
  for (const tab of getTabsSnapshot()) {
    await closeTab(tab.id, 'discard')
  }
  Reflect.deleteProperty(globalThis, 'window')
  Reflect.deleteProperty(globalThis, 'document')
  Reflect.deleteProperty(globalThis, 'requestAnimationFrame')
  Reflect.deleteProperty(globalThis, 'cancelAnimationFrame')
})

describe('WebMCP runtime mutating tool replies', () => {
  test('returns a failed reply when design memory refuses and rolls back a mutation', async () => {
    const { context, tools } = createModelContext()
    Object.assign(document, { modelContext: context })

    const tab = createTab()
    const rect = tab.store.graph.createNode('RECTANGLE', tab.store.state.currentPageId, {
      name: 'Card',
      width: 100,
      height: 100
    })
    tab.store.setDesignMemory(allowDesignValue(createDesignMemory(), 'colors', '#1A73E8'))

    webmcpMode.value = 'edit'
    stopWebMCP = startWebMCP(() => tab.store)
    await waitForReady()

    const setFill = tools.get('set_fill')
    if (!setFill) throw new Error('Missing WebMCP set_fill tool')

    const rawRefused = await setFill.execute(
      { id: rect.id, color: '#00FF80' },
      { signal: new AbortController().signal }
    )
    const refused = parseReply(rawRefused)

    expect(refused.ok).toBe(false)
    if (refused.ok) throw new Error('Expected refused WebMCP reply to have ok: false')
    expect(refused.error).toContain('#00FF80')
    expect(tab.store.graph.getNode(rect.id)?.fills).toEqual([])
  })

  test('returns a successful reply when a mutating tool succeeds under design memory', async () => {
    const { context, tools } = createModelContext()
    Object.assign(document, { modelContext: context })

    const tab = createTab()
    const rect = tab.store.graph.createNode('RECTANGLE', tab.store.state.currentPageId, {
      name: 'Card',
      width: 100,
      height: 100
    })
    tab.store.setDesignMemory(allowDesignValue(createDesignMemory(), 'colors', '#1A73E8'))

    webmcpMode.value = 'edit'
    stopWebMCP = startWebMCP(() => tab.store)
    await waitForReady()

    const setFill = tools.get('set_fill')
    if (!setFill) throw new Error('Missing WebMCP set_fill tool')

    const rawAllowed = await setFill.execute(
      { id: rect.id, color: '#1A73E8' },
      { signal: new AbortController().signal }
    )
    const allowed = parseReply(rawAllowed)

    expect(allowed.ok).toBe(true)
    expect(tab.store.graph.getNode(rect.id)?.fills).toHaveLength(1)
  })
})
