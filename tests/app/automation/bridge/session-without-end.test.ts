import 'fake-indexeddb/auto'
import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import { endAgentSession } from '@/app/automation/agents'
import { makeFigmaFromStore } from '@/app/automation/bridge/figma-factory'
import { createAutomationCommandHandlers } from '@/app/automation/bridge/handlers'
import { forgetSessionDocument } from '@/app/automation/bridge/session-document'
import { MCP_AGENT_GONE_MS } from '@/app/automation/lifetime'
import { closeTab, createHomeTab, createTab, getActiveTabId, getTabsSnapshot } from '@/app/tabs'

import { settle, setupGlobals } from '#tests/helpers/automation/globals'

/**
 * Seam: the document a caller with no end signal keeps between its calls.
 * The CLI's shared session and callers that never introduce themselves have no MCP session the
 * server could report closed, so a quiet period is the only way their memory ends. Catches a
 * closed document that refuses every later untargeted command. Misses MCP sessions, which
 * idle-session-document.test.ts covers.
 */

const { handleRequest } = createAutomationCommandHandlers(makeFigmaFromStore)

/** Every timer set for the quiet period, so the test can let ten minutes pass at once. */
const quietTimers: (() => void)[] = []
const realSetTimeout = globalThis.setTimeout

function letQuietPeriodPass(): void {
  for (const fire of quietTimers.splice(0)) fire()
}

async function createRectangle(agent: Record<string, unknown> | undefined) {
  const store = getTabsSnapshot().find((tab) => tab.id === getActiveTabId())?.store
  if (!store) throw new Error('No active tab')
  const call = handleRequest(store, 'tool', {
    name: 'create_shape',
    args: { type: 'RECTANGLE', x: 0, y: 0, width: 40, height: 40, name: 'Card' },
    ...(agent ? { agent } : {})
  })
  return settle(call).then(
    () => null,
    (error: unknown) => (error instanceof Error ? error.message : String(error))
  )
}

beforeEach(async () => {
  setupGlobals()
  vi.spyOn(layoutModule, 'computeAllLayouts').mockReturnValue(undefined)
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((
    handler: () => void,
    delay?: number,
    ...rest: unknown[]
  ) => {
    if (delay === MCP_AGENT_GONE_MS) quietTimers.push(handler)
    return realSetTimeout(handler, delay === MCP_AGENT_GONE_MS ? 2 ** 31 - 1 : delay, ...rest)
  }) as typeof setTimeout)
  createHomeTab()
  for (const tab of getTabsSnapshot()) {
    if (tab.kind !== 'home') await closeTab(tab.id, 'discard')
  }
})

afterEach(async () => {
  quietTimers.length = 0
  vi.restoreAllMocks()
  for (const tab of getTabsSnapshot()) {
    if (tab.kind !== 'home') await closeTab(tab.id, 'discard')
  }
  Reflect.deleteProperty(globalThis, 'window')
  Reflect.deleteProperty(globalThis, 'document')
  Reflect.deleteProperty(globalThis, 'requestAnimationFrame')
  Reflect.deleteProperty(globalThis, 'cancelAnimationFrame')
  for (const session of ['cli', 'anonymous']) {
    endAgentSession(session)
    forgetSessionDocument(session)
  }
})

describe.each([
  ['the shared CLI session', { session: 'cli', kind: 'mcp', client: 'CLI' }],
  ['a caller that never introduces itself', undefined]
])('%s', (_name, agent) => {
  test('edits again once the document it edited was closed and a quiet period passed', async () => {
    const edited = createTab()
    expect(await createRectangle(agent)).toBeNull()
    await closeTab(edited.id, 'discard')
    createTab()

    // Right after the close, the session is told its document is gone.
    expect(await createRectangle(agent)).toContain('was closed')
    letQuietPeriodPass()

    expect(await createRectangle(agent)).toBeNull()
  })
})
