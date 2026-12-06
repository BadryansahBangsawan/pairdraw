import { afterEach, beforeEach, describe, expect, test } from 'bun:test'

import { MCP_AGENT_HEADER } from '@pairdraw/core/constants'

import {
  mcpConnectionSettingsSnapshot,
  removeMCPConnection,
  replaceMCPConnectionSettings,
  setMCPConnectionCredential,
  type MCPConnectionSettings
} from '@/app/integrations/mcp'
import { buildPiMCPServers } from '@/app/integrations/mcp/pi'

import { clearTauriMocks, installTauriMockWindow } from '#tests/helpers/tauri/mocks'

let original: MCPConnectionSettings

beforeEach(() => {
  original = mcpConnectionSettingsSnapshot()
  installTauriMockWindow()
})

// Later test files in the same process read these settings: an enabled bearer connection left
// behind makes every agent session fail to start once its token is gone.
afterEach(async () => {
  try {
    await removeMCPConnection('mcp-example')
  } finally {
    replaceMCPConnectionSettings(original)
    await clearTauriMocks()
  }
})

describe('Pi MCP configuration', () => {
  test('adapts the built-in and external MCP servers to Pi native configuration', async () => {
    replaceMCPConnectionSettings({
      version: 1,
      connections: [
        {
          id: 'mcp-example',
          name: 'example',
          enabled: true,
          transport: { type: 'streamable-http', url: 'https://example.com/mcp' },
          authentication: {
            type: 'bearer',
            credentialRef: {
              integrationId: 'mcp',
              profileId: 'mcp-example',
              field: 'bearer-token'
            }
          }
        }
      ]
    })
    await setMCPConnectionCredential('mcp-example', 'external-token')

    const servers = await buildPiMCPServers({ authorizationToken: 'built-in-token' })
    expect(servers.example).toEqual({
      url: 'https://example.com/mcp',
      headers: { Authorization: 'Bearer external-token' },
      auth: false
    })
    expect(servers['pairdraw']).toEqual({
      url: expect.stringContaining('/mcp'),
      headers: { [MCP_AGENT_HEADER]: 'harness', Authorization: 'Bearer built-in-token' },
      auth: false
    })
  })
})
