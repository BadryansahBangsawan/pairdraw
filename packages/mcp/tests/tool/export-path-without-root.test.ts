import { afterEach, expect, test } from 'bun:test'

import { createMCPSessionManager } from '#mcp/server/sessions'
import { registerTools } from '#mcp/tool/registration'

const cleanups: (() => Promise<void>)[] = []
afterEach(async () => {
  await Promise.all(cleanups.splice(0).map((cleanup) => cleanup()))
})

function request(body: unknown, sessionId?: string) {
  return new Request('http://localhost/mcp', {
    method: 'POST',
    headers: {
      accept: 'application/json, text/event-stream',
      'content-type': 'application/json',
      ...(sessionId ? { 'mcp-session-id': sessionId } : {})
    },
    body: JSON.stringify(body)
  })
}

// A server started without PAIRDRAW_MCP_ROOT still offers `path` on the export tools, whose
// description says the data is written there "instead of returning it".
test('an export path without an MCP root is refused, not silently dropped', async () => {
  const manager = createMCPSessionManager({
    serverVersion: '0.0.0',
    registerTools: (mcpServer, agentSession, onToolSettled) =>
      registerTools(mcpServer, {
        policy: { allowEval: false, disabledTools: [], scope: 'document' },
        agentSession,
        onToolSettled,
        mcpRoot: null,
        sendRPC: async () => ({ ok: true, result: { svg: '<svg/>' } })
      })
  })
  cleanups.push(() => manager.clear())
  const connection = await manager.resolveTransport(undefined)
  if ('error' in connection) throw new Error(connection.error)
  const init = await connection.handleRequest(
    request({
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: {
        protocolVersion: '2025-06-18',
        capabilities: {},
        clientInfo: { name: 'test', version: '1' }
      }
    })
  )
  const sessionId = init.headers.get('mcp-session-id') ?? undefined
  const response = await connection.handleRequest(
    request(
      {
        jsonrpc: '2.0',
        id: 2,
        method: 'tools/call',
        params: { name: 'export_svg', arguments: { path: 'out.svg' } }
      },
      sessionId
    )
  )
  const text = await response.text()
  const json = text.startsWith('{') ? text : (text.split('data: ')[1] ?? '')
  const message: unknown = JSON.parse(json)
  const result = (message as { result: { isError?: boolean; content: { text?: string }[] } }).result
  // The call must say nothing was written, not return the SVG inline as if it had been.
  expect(result.isError).toBe(true)
  expect(result.content[0]?.text).toContain('PAIRDRAW_MCP_ROOT')
})
