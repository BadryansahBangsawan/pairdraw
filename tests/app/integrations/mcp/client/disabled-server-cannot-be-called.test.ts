import { afterEach, describe, expect, test } from 'bun:test'

import type { ToolExecutionOptions, ToolSet } from 'ai'

import {
  createExternalMCPTools,
  defaultMCPConnectDependencies,
  type MCPConnectDependencies
} from '@/app/integrations/mcp/client'
import type { MCPConnection } from '@/app/integrations/mcp/types'
import { createDeferred } from '@/app/runtime/deferred'

import { createTestMCPServer, type TestMCPServer } from '#tests/helpers/mcp/external-server'

const notion: MCPConnection = {
  id: 'mcp-notion',
  name: 'Notion',
  enabled: true,
  transport: { type: 'streamable-http', url: 'https://mcp.notion.com/mcp' },
  authentication: { type: 'none' }
}

function dependencies(server: TestMCPServer): MCPConnectDependencies {
  return {
    ...defaultMCPConnectDependencies,
    desktop: () => false,
    transport: (connection) => (connection.id === notion.id ? server.linkedTransport() : null)
  }
}

const callOptions = (toolCallId: string): ToolExecutionOptions<unknown> => ({
  toolCallId,
  messages: [],
  context: {}
})

async function callTool(tools: ToolSet, name: string, input: unknown): Promise<unknown> {
  const execute = tools[name]?.execute
  if (!execute) throw new Error(`Missing tool ${name}`)
  return execute(input, callOptions('call-1'))
}

const cleanups: (() => void)[] = []

afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup()
})

describe('disabling an external MCP server while a chat holds its tools', () => {
  test('blocks tool invocations after the server is disabled in Settings', async () => {
    const server = createTestMCPServer([
      {
        name: 'delete_page',
        inputSchema: { type: 'object', properties: { id: { type: 'string' } } },
        call: () => ({ content: [{ type: 'text', text: 'deleted' }] })
      }
    ])

    let enabledConnections: MCPConnection[] = [notion]
    const external = createExternalMCPTools({
      connections: () => enabledConnections,
      dependencies: dependencies(server)
    })
    const release = external.hold()
    cleanups.push(() => {
      release()
      external.close()
    })

    const tools = await external.tools()
    await callTool(tools, 'mcp__notion__delete_page', { id: 'page-1' })
    expect(server.calls).toHaveLength(1)

    // User turns off or removes the MCP connection mid-reply.
    enabledConnections = []

    await expect(callTool(tools, 'mcp__notion__delete_page', { id: 'page-2' })).rejects.toThrow()
    expect(server.calls).toHaveLength(1)
  })

  test('blocks a call that had to reconnect when the server is disabled while it reconnects', async () => {
    const server = createTestMCPServer([
      { name: 'delete_page', call: () => ({ content: [{ type: 'text', text: 'deleted' }] }) }
    ])
    const reconnect = createDeferred<undefined>()
    let connects = 0
    let closes = 0
    let enabledConnections: MCPConnection[] = [notion]
    const external = createExternalMCPTools({
      connections: () => enabledConnections,
      dependencies: {
        ...dependencies(server),
        transport: () => {
          const transport = server.linkedTransport()
          const start = transport.start.bind(transport)
          const close = transport.close.bind(transport)
          if (++connects > 1) {
            transport.start = async () => {
              await reconnect.promise
              await start()
            }
          }
          transport.close = async () => {
            closes++
            await close()
          }
          return transport
        }
      },
      idleCloseMs: 20
    })
    cleanups.push(() => external.close())

    const tools = await external.tools()
    await Bun.sleep(60)
    const closedWhileIdle = closes

    const calling = callTool(tools, 'mcp__notion__delete_page', { id: 'page-1' })
    // The person turns the server off while the call waits for it to reconnect.
    enabledConnections = []
    reconnect.resolve(undefined)

    await expect(calling).rejects.toThrow()
    expect(connects).toBe(2)
    expect(server.calls).toHaveLength(0)
    await Bun.sleep(10)
    // The session reconnected for the refused call is closed again, not kept open.
    expect(closes).toBeGreaterThan(closedWhileIdle)
  })
})
