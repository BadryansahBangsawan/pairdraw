import 'fake-indexeddb/auto'
import { afterEach, beforeEach, expect, spyOn, test } from 'bun:test'

import { IDBFactory } from 'fake-indexeddb'

import {
  addCloudServer,
  cloudServers,
  cloudShareSecretIds,
  forgetCloudShareSecret,
  removeCloudServer
} from '@/app/cloud/servers/store'
import {
  CLOUD_STORAGE_PROVIDER_ID,
  saveCloudSessionToken,
  readCloudSessionToken
} from '@/app/cloud/sessions/token'
import { saveShareSecret, readShareSecret } from '@/app/cloud/sharing/secrets'
import { credentialMCPOAuthStore } from '@/app/integrations/mcp/oauth/state'
import {
  readMCPConnectionEnv,
  writeMCPConnectionEnv
} from '@/app/integrations/mcp/stdio/credentials'
import { mcpConnectionOAuthCredentialRef } from '@/app/integrations/mcp/store'
import {
  appCredentialStore,
  browserCredentialsRemembered,
  setBrowserCredentialPersistence
} from '@/app/settings/credentials/app'
import { BrowserCredentialStore } from '@/app/settings/credentials/browser'
import { setRememberCredentials } from '@/app/settings/credentials/media'
import { MemoryCredentialStore } from '@/app/settings/credentials/memory'
import { setAppCredentialPersistence } from '@/app/settings/credentials/persistence'
import { credentialKey, credentialRef } from '@/app/settings/credentials/reference'
import { browserRemembersCredentials } from '@/app/settings/credentials/storage'

import { asDouble } from '#tests/helpers/doubles'

class MemoryStorage implements Storage {
  readonly #values = new Map<string, string>()

  get length(): number {
    return this.#values.size
  }

  clear(): void {
    this.#values.clear()
  }

  getItem(key: string): string | null {
    return this.#values.get(key) ?? null
  }

  key(index: number): string | null {
    return [...this.#values.keys()][index] ?? null
  }

  removeItem(key: string): void {
    this.#values.delete(key)
  }

  setItem(key: string, value: string): void {
    this.#values.set(key, value)
  }
}

const sharedIndexedDB = indexedDB
const hadWindow = 'window' in globalThis
const previousWindowDescriptor = Object.getOwnPropertyDescriptor(globalThis, 'window')

function installWindowStorage(): MemoryStorage {
  const storage = new MemoryStorage()
  Object.defineProperty(globalThis, 'window', {
    configurable: true,
    writable: true,
    value: asDouble<Window & typeof globalThis>({ localStorage: storage })
  })
  return storage
}

function restoreWindowStorage(): void {
  if (hadWindow && previousWindowDescriptor) {
    Object.defineProperty(globalThis, 'window', previousWindowDescriptor)
  } else {
    Reflect.deleteProperty(globalThis, 'window')
  }
}

async function resetAppCredentialsState(): Promise<void> {
  const existing = (await appCredentialStore.list()) ?? []
  for (const reference of existing) {
    if (
      reference.integrationId === CLOUD_STORAGE_PROVIDER_ID &&
      reference.field.startsWith('share.')
    ) {
      for (const shareId of cloudShareSecretIds(reference.profileId))
        forgetCloudShareSecret(reference.profileId, shareId)
    }
    await appCredentialStore.remove(reference)
  }
  await appCredentialStore.switchTo(new MemoryCredentialStore(), existing, {
    clearPrevious: true
  })
  browserCredentialsRemembered.value = false
}

beforeEach(async () => {
  globalThis.indexedDB = new IDBFactory()
  await resetAppCredentialsState()
})

afterEach(async () => {
  try {
    await resetAppCredentialsState()
  } finally {
    for (const server of cloudServers.value) {
      for (const shareId of cloudShareSecretIds(server.id))
        forgetCloudShareSecret(server.id, shareId)
      removeCloudServer(server.id)
    }
    restoreWindowStorage()
    globalThis.indexedDB = sharedIndexedDB
  }
})

test('turning on Remember on this device keeps the cloud sign-in, share secrets and MCP env values', async () => {
  const storage = installWindowStorage()
  expect(appCredentialStore.backend).toBe('memory')
  expect(browserCredentialsRemembered.value).toBe(false)
  const server = await addCloudServer({ kind: 'self-hosted', url: 'https://team.example.com' })
  await saveCloudSessionToken(server.id, 'session-token')
  await saveShareSecret(server.id, 'abc123', 'share-secret')
  await writeMCPConnectionEnv('mcp-conn-1', { API_TOKEN: 'env-secret' })
  await credentialMCPOAuthStore.write('mcp-conn-1', {
    tokens: { access_token: 'oauth-token', token_type: 'Bearer' }
  })

  await setAppCredentialPersistence(true)

  expect(appCredentialStore.backend).toBe('browser')
  expect(browserCredentialsRemembered.value).toBe(true)
  expect(browserRemembersCredentials()).toBe(true)
  expect(storage.getItem('pairdraw:credential-persistence')).toBe('remembered')
  expect(await readCloudSessionToken(server.id)).toBe('session-token')
  expect(await readShareSecret(server.id, 'abc123')).toBe('share-secret')
  expect(await readMCPConnectionEnv('mcp-conn-1')).toEqual({ API_TOKEN: 'env-secret' })
  expect(await credentialMCPOAuthStore.read('mcp-conn-1')).toEqual({
    tokens: { access_token: 'oauth-token', token_type: 'Bearer' }
  })
})

test('turning off Remember on this device clears every saved credential from the browser, and keeps this session signed in', async () => {
  const storage = installWindowStorage()
  await setAppCredentialPersistence(true)
  const server = await addCloudServer({ kind: 'self-hosted', url: 'https://other.example.com' })
  await saveCloudSessionToken(server.id, 'session-token-2')
  await saveShareSecret(server.id, 'share-2', 'share-secret-2')
  await writeMCPConnectionEnv('mcp-conn-2', { API_TOKEN: 'env-secret-2' })
  await credentialMCPOAuthStore.write('mcp-conn-2', {
    tokens: { access_token: 'oauth-token-2', token_type: 'Bearer' }
  })

  await setAppCredentialPersistence(false)

  expect(appCredentialStore.backend).toBe('memory')
  expect(browserCredentialsRemembered.value).toBe(false)
  expect(browserRemembersCredentials()).toBe(false)
  expect(storage.getItem('pairdraw:credential-persistence')).toBe('session')
  expect(await readCloudSessionToken(server.id)).toBe('session-token-2')
  expect(await readShareSecret(server.id, 'share-2')).toBe('share-secret-2')
  expect(await readMCPConnectionEnv('mcp-conn-2')).toEqual({ API_TOKEN: 'env-secret-2' })
  expect(await credentialMCPOAuthStore.read('mcp-conn-2')).toEqual({
    tokens: { access_token: 'oauth-token-2', token_type: 'Bearer' }
  })

  const browser = new BrowserCredentialStore()
  expect(await browser.read(credentialRef('pairdraw-cloud', 'session', server.id))).toBeNull()
  expect(await browser.read(credentialRef('pairdraw-cloud', 'share.share-2', server.id))).toBeNull()
  expect(await browser.read(credentialRef('mcp', 'env', 'mcp-conn-2'))).toBeNull()
  expect(await browser.read(mcpConnectionOAuthCredentialRef('mcp-conn-2'))).toBeNull()
  expect(await browser.list()).toEqual([])
})

test('overlapping Remember ON then OFF transitions settle in memory without leaking credentials into IndexedDB', async () => {
  const storage = installWindowStorage()
  await saveCloudSessionToken('race.example.com', 'race-token')

  const turnOn = setRememberCredentials(true)
  const turnOff = setRememberCredentials(false)
  await Promise.all([turnOn, turnOff])

  expect(appCredentialStore.backend).toBe('memory')
  expect(browserCredentialsRemembered.value).toBe(false)
  expect(storage.getItem('pairdraw:credential-persistence')).toBe('session')
  expect(await readCloudSessionToken('race.example.com')).toBe('race-token')
  const browser = new BrowserCredentialStore()
  expect(
    await browser.read(credentialRef('pairdraw-cloud', 'session', 'race.example.com'))
  ).toBeNull()
  expect(await browser.list()).toEqual([])
})

test('syncs browserCredentialsRemembered and storage when persistent cleanup and restoration fail, and clears leftover credentials on retry', async () => {
  const storage = installWindowStorage()
  const firstRef = credentialRef('openai-compatible', 'api-key')
  const secondRef = credentialRef('pexels', 'api-key')
  await setBrowserCredentialPersistence(true, [firstRef, secondRef])
  await appCredentialStore.write(firstRef, 'secret-1')
  await appCredentialStore.write(secondRef, 'secret-2')

  const originalRemove = BrowserCredentialStore.prototype.remove
  const originalWrite = BrowserCredentialStore.prototype.write
  const removeSpy = spyOn(BrowserCredentialStore.prototype, 'remove').mockImplementation(function (
    this: BrowserCredentialStore,
    reference
  ) {
    if (credentialKey(reference) === credentialKey(secondRef)) {
      return Promise.reject(new Error('idb delete failed'))
    }
    return originalRemove.call(this, reference)
  })
  const writeSpy = spyOn(BrowserCredentialStore.prototype, 'write').mockImplementation(function (
    this: BrowserCredentialStore,
    reference,
    value
  ) {
    if (credentialKey(reference) === credentialKey(firstRef)) {
      return Promise.reject(new Error('idb restore failed'))
    }
    return originalWrite.call(this, reference, value)
  })

  try {
    await expect(setBrowserCredentialPersistence(false, [firstRef, secondRef])).rejects.toThrow(
      'idb delete failed'
    )
    expect(appCredentialStore.backend).toBe('memory')
    expect(browserCredentialsRemembered.value).toBe(false)
    expect(storage.getItem('pairdraw:credential-persistence')).toBe('session')
    expect(await appCredentialStore.read(firstRef)).toBe('secret-1')
    expect(await appCredentialStore.read(secondRef)).toBe('secret-2')
  } finally {
    removeSpy.mockRestore()
    writeSpy.mockRestore()
  }

  await setBrowserCredentialPersistence(false, [firstRef, secondRef])
  const browser = new BrowserCredentialStore()
  expect(await browser.read(firstRef)).toBeNull()
  expect(await browser.read(secondRef)).toBeNull()
  expect(await browser.list()).toEqual([])
})
