import { afterEach, beforeEach, expect, test } from 'bun:test'

import * as v from 'valibot'
import { nextTick } from 'vue'

import {
  addCloudServer,
  cloudServers,
  cloudShareSecretIds,
  forgetCloudShareSecret,
  removeCloudServer
} from '@/app/cloud/servers/store'
import { disconnectCloudServer } from '@/app/cloud/sessions/disconnect'
import { readShareSecret, saveShareSecret } from '@/app/cloud/sharing/secrets'
import { clearRecentFiles } from '@/app/recent-files'
import { createDeferred } from '@/app/runtime/deferred'
import { appCredentialStore } from '@/app/settings/credentials/app'
import { MemoryCredentialStore } from '@/app/settings/credentials/memory'
import { credentialKey } from '@/app/settings/credentials/reference'
import type {
  CredentialRef,
  CredentialStatus,
  CredentialStore
} from '@/app/settings/credentials/types'
import {
  createMemoryLocalCanvasStore,
  resetLocalCanvasStoreForTests
} from '@/app/storage/local-store'
import { createMemoryOutbox, resetOutboxForTests } from '@/app/storage/sync'

const CLOUD_SERVERS_KEY = 'pairdraw:cloud-servers'
const SERVER_URL = 'https://cloud.example.com'

/** The entries a browser would read back after a restart; empty while nothing is saved. */
const persistedServersSchema = v.object({
  shareSecretIds: v.optional(v.record(v.string(), v.array(v.string())))
})

function persistedIds(storage: Storage, serverId: string): string[] {
  const text = storage.getItem(CLOUD_SERVERS_KEY)
  if (text === null) return []
  const parsed = v.safeParse(v.pipe(v.string(), v.parseJson(), persistedServersSchema), text)
  return parsed.success ? (parsed.output.shareSecretIds?.[serverId] ?? []) : []
}

/** A browser's storage, with a switch to make writes fail as a full disk does. */
class MemoryStorage implements Storage {
  failWrites = false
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
    if (this.failWrites) throw new Error('quota exceeded')
    this.#values.set(key, value)
  }
}

/**
 * The store picks the browser storage when it uses it, so a window can be installed for one test
 * after the module was imported for the whole run.
 */
function installBrowserStorage(storage: Storage): void {
  Object.defineProperty(globalThis, 'window', {
    configurable: true,
    writable: true,
    value: { localStorage: storage }
  })
}

function restoreBrowserStorage(): void {
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'window')
  if (descriptor) Object.defineProperty(globalThis, 'window', descriptor)
  else Reflect.deleteProperty(globalThis, 'window')
}

beforeEach(async () => {
  resetLocalCanvasStoreForTests(createMemoryLocalCanvasStore())
  resetOutboxForTests(createMemoryOutbox())
  await clearRecentFiles()
  await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
  for (const reference of await appCredentialStore.list())
    await appCredentialStore.remove(reference)
})

afterEach(async () => {
  for (const server of cloudServers.value) {
    for (const shareId of cloudShareSecretIds(server.id)) forgetCloudShareSecret(server.id, shareId)
    removeCloudServer(server.id)
  }
  restoreBrowserStorage()
  await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
})

test('saves two share ids to storage when both are saved in the same tick', async () => {
  const storage = new MemoryStorage()
  installBrowserStorage(storage)
  try {
    const server = await addCloudServer({ kind: 'self-hosted', url: SERVER_URL })
    await Promise.all([
      saveShareSecret(server.id, 'share-1', 'secret-1'),
      saveShareSecret(server.id, 'share-2', 'secret-2')
    ])
    await nextTick()
    expect(persistedIds(storage, server.id)).toEqual(['share-1', 'share-2'])
    expect(cloudShareSecretIds(server.id)).toEqual(['share-1', 'share-2'])
  } finally {
    restoreBrowserStorage()
  }
})

test('persists each removal when two share ids are forgotten in a loop', async () => {
  const storage = new MemoryStorage()
  installBrowserStorage(storage)
  try {
    const server = await addCloudServer({ kind: 'self-hosted', url: SERVER_URL })
    await saveShareSecret(server.id, 'share-1', 'secret-1')
    await saveShareSecret(server.id, 'share-2', 'secret-2')
    forgetCloudShareSecret(server.id, 'share-1')
    expect(persistedIds(storage, server.id)).toEqual(['share-2'])
    forgetCloudShareSecret(server.id, 'share-2')
    expect(persistedIds(storage, server.id)).toEqual([])
  } finally {
    restoreBrowserStorage()
  }
})

test('refuses the secret when the index cannot be saved, leaving neither behind', async () => {
  const storage = new MemoryStorage()
  installBrowserStorage(storage)
  try {
    const server = await addCloudServer({ kind: 'self-hosted', url: SERVER_URL })
    storage.failWrites = true
    await expect(saveShareSecret(server.id, 'share-1', 'secret-1')).rejects.toThrow(
      'quota exceeded'
    )
    storage.failWrites = false
    expect(persistedIds(storage, server.id)).toEqual([])
    expect(cloudShareSecretIds(server.id)).toEqual([])
    expect(await readShareSecret(server.id, 'share-1')).toBeNull()
  } finally {
    restoreBrowserStorage()
  }
})

/**
 * Native-style credentials: Disconnect's removal waits for the test, so a rotation can be saved
 * while it runs, and the second removal, the rotation's cleanup, fails as a locked keychain does.
 */
class UnreliableCleanupCredentialStore implements CredentialStore {
  readonly backend = 'native' as const
  readonly removalStarted = createDeferred<undefined>()
  readonly removalReleased = createDeferred<undefined>()
  readonly #values = new Map<string, string>()
  #removals = 0
  async availability() {
    return 'available' as const
  }
  async status(reference: CredentialRef): Promise<CredentialStatus> {
    return this.#values.has(credentialKey(reference)) ? 'configured' : 'missing'
  }
  async read(reference: CredentialRef) {
    return this.#values.get(credentialKey(reference)) ?? null
  }
  async write(reference: CredentialRef, value: string): Promise<void> {
    this.#values.set(credentialKey(reference), value)
  }
  async remove(reference: CredentialRef): Promise<void> {
    this.#removals += 1
    if (this.#removals === 1) {
      this.removalStarted.resolve(undefined)
      await this.removalReleased.promise
    } else {
      throw new Error('keychain locked on cleanup')
    }
    this.#values.delete(credentialKey(reference))
  }
}

test('keeps the index id when a rotated secret cannot be cleaned up', async () => {
  const store = new UnreliableCleanupCredentialStore()
  await appCredentialStore.switchTo(store, [])
  const server = await addCloudServer({ kind: 'self-hosted', url: SERVER_URL })
  try {
    await saveShareSecret(server.id, 'share-1', 'original-secret')
    const disconnecting = disconnectCloudServer(server.id, null, {
      revoke: () => Promise.resolve(),
      clear: () => Promise.resolve(),
      discover: () => Promise.reject(new Error('offline'))
    })
    await store.removalStarted.promise
    const rotating = saveShareSecret(server.id, 'share-1', 'rotated-secret')
    store.removalReleased.resolve(undefined)
    await disconnecting
    await expect(rotating).rejects.toThrow('keychain locked on cleanup')
    expect(await readShareSecret(server.id, 'share-1')).toBe('rotated-secret')
    expect(cloudShareSecretIds(server.id)).toEqual(['share-1'])
  } finally {
    forgetCloudShareSecret(server.id, 'share-1')
    removeCloudServer(server.id)
    await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
  }
})
