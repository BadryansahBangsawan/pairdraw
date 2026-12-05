import 'fake-indexeddb/auto'
import { expect, test } from 'bun:test'

import { saveCloudSessionToken, readCloudSessionToken } from '@/app/cloud/sessions/token'
import { saveShareSecret, readShareSecret } from '@/app/cloud/sharing/secrets'
import {
  readMCPConnectionEnv,
  writeMCPConnectionEnv
} from '@/app/integrations/mcp/stdio/credentials'
import { appCredentialStore } from '@/app/settings/credentials/app'
import { BrowserCredentialStore } from '@/app/settings/credentials/browser'
import { setAppCredentialPersistence } from '@/app/settings/credentials/persistence'
import { credentialRef } from '@/app/settings/credentials/reference'

test('turning on Remember on this device keeps the cloud sign-in, share secrets and MCP env values', async () => {
  expect(appCredentialStore.backend).toBe('memory')
  await saveCloudSessionToken('team.example.com', 'session-token')
  await saveShareSecret('team.example.com', 'abc123', 'share-secret')
  await writeMCPConnectionEnv('mcp-conn-1', { API_TOKEN: 'env-secret' })

  await setAppCredentialPersistence(true)

  expect(appCredentialStore.backend).toBe('browser')
  expect(await readCloudSessionToken('team.example.com')).toBe('session-token')
  expect(await readShareSecret('team.example.com', 'abc123')).toBe('share-secret')
  expect(await readMCPConnectionEnv('mcp-conn-1')).toEqual({ API_TOKEN: 'env-secret' })
})

test('turning off Remember on this device clears every saved credential from the browser, and keeps this session signed in', async () => {
  await setAppCredentialPersistence(true)
  await saveCloudSessionToken('other.example.com', 'session-token-2')
  await writeMCPConnectionEnv('mcp-conn-2', { API_TOKEN: 'env-secret-2' })

  await setAppCredentialPersistence(false)

  expect(appCredentialStore.backend).toBe('memory')
  expect(await readCloudSessionToken('other.example.com')).toBe('session-token-2')
  const leftBehind = await new BrowserCredentialStore().read(
    credentialRef('mcp', 'env', 'mcp-conn-2')
  )
  expect(leftBehind).toBeNull()
})
