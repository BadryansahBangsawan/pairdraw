import 'fake-indexeddb/auto'
import { afterEach, beforeEach, expect, test, vi } from 'bun:test'

import * as v from 'valibot'

import * as layoutModule from '@pairdraw/core/layout'

import { endAgentSession } from '@/app/automation/agents'
import { makeFigmaFromStore } from '@/app/automation/bridge/figma-factory'
import { createAutomationCommandHandlers } from '@/app/automation/bridge/handlers'
import { forgetSessionDocument } from '@/app/automation/bridge/session-document'
import { MCP_AGENT_GONE_MS } from '@/app/automation/lifetime'
import { closeTab, createHomeTab, createTab, getActiveTabId, getTabsSnapshot } from '@/app/tabs'

import { settle, setupGlobals } from '#tests/helpers/automation/globals'

/**
 * Seam: the document an MCP session keeps between its calls.
 * A stdio client (Claude Code, Codex) keeps one session for as long as it runs, so a pause of ten
 * minutes is a live session thinking, not a client that is gone.
 */

const { handleRequest } = createAutomationCommandHandlers(makeFigmaFromStore)
const SESSION = 'idle-session'

const callSchema = v.object({
  ok: v.boolean(),
  result: v.optional(v.object({ id: v.string() })),
  target: v.optional(v.object({ documentId: v.string() }))
})

/** Every timer set for the quiet period, so the test can let ten minutes pass at once. */
const quietTimers: (() => void)[] = []
const realSetTimeout = globalThis.setTimeout

function letQuietPeriodPass(): void {
  for (const fire of quietTimers.splice(0)) fire()
}

async function createRectangle(name: string) {
  const store = getTabsSnapshot().find((tab) => tab.id === getActiveTabId())?.store
  if (!store) throw new Error('No active tab')
  const raw = await settle(
    handleRequest(store, 'tool', {
      name: 'create_shape',
      args: { type: 'RECTANGLE', x: 0, y: 0, width: 40, height: 40, name },
      agent: { session: SESSION, kind: 'mcp', client: 'test' }
    })
  )
  return v.parse(callSchema, raw)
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
  endAgentSession(SESSION)
  forgetSessionDocument(SESSION)
})

test('a session that pauses for ten minutes keeps editing its own document', async () => {
  const theirs = createTab()
  const first = await createRectangle('Card')
  expect(first.target?.documentId).toContain(theirs.id)

  // The person opens another document while the agent is still thinking.
  const other = createTab()
  expect(getActiveTabId()).toBe(other.id)
  letQuietPeriodPass()

  const next = await createRectangle('Card footer')

  expect(next.target?.documentId).toContain(theirs.id)
  expect(other.store.graph.getNode(next.result?.id ?? '')).toBeUndefined()
})
