import { afterEach, beforeEach, describe, expect, spyOn, test } from 'bun:test'

import type { CloudDiscovery } from '@pairdraw/cloud/contract'

import {
  addCloudServer,
  cloudServers,
  cloudShareSecretIds,
  removeCloudServer,
  type CloudServer
} from '@/app/cloud/servers/store'
import { cloudConnection, refreshCloudConnection } from '@/app/cloud/sessions/connection'
import { disconnectCloudServer } from '@/app/cloud/sessions/disconnect'
import { CLOUD_STORAGE_PROVIDER_ID, saveCloudSessionToken } from '@/app/cloud/sessions/token'
import { clearShareSecret, readShareSecret, saveShareSecret } from '@/app/cloud/sharing/secrets'
import { clearRecentFiles, recentFiles, rememberRecentStorageDocument } from '@/app/recent-files'
import { createDeferred } from '@/app/runtime/deferred'
import { appCredentialStore } from '@/app/settings/credentials/app'
import { MemoryCredentialStore } from '@/app/settings/credentials/memory'
import { credentialKey, credentialRef } from '@/app/settings/credentials/reference'
import type { CredentialRef, CredentialStore } from '@/app/settings/credentials/types'
import {
  createMemoryLocalCanvasStore,
  getLocalCanvasStore,
  resetLocalCanvasStoreForTests
} from '@/app/storage/local-store'
import { createMemoryOutbox, getOutbox, resetOutboxForTests } from '@/app/storage/sync'
import { closeTab, createTab, getTabsSnapshot } from '@/app/tabs'

import { cloudDiscoveryFixture } from '#tests/helpers/cloud/discovery'
import { fetchStub } from '#tests/helpers/fetch'

const SERVER_URL = 'https://cloud.example.com'
const OTHER_SERVER_URL = 'https://design.example.org'

type Dependencies = {
  revoke?: (discovery: CloudDiscovery) => Promise<void>
  clear?: (serverId: string) => Promise<void>
  discover?: (url: string) => Promise<CloudDiscovery>
  leave?: (serverId: string, discovery: CloudDiscovery) => void
}

class NativeStyleCredentialStore implements CredentialStore {
  readonly backend = 'native' as const
  readonly #values = new Map<string, string>()

  async availability() {
    return 'available' as const
  }

  async status(reference: CredentialRef) {
    return this.#values.has(credentialKey(reference))
      ? ('configured' as const)
      : ('missing' as const)
  }

  async read(reference: CredentialRef) {
    return this.#values.get(credentialKey(reference)) ?? null
  }

  async write(reference: CredentialRef, value: string) {
    this.#values.set(credentialKey(reference), value)
  }

  async remove(reference: CredentialRef) {
    this.#values.delete(credentialKey(reference))
  }

  clear() {
    this.#values.clear()
  }
}

/** Removals wait for the test, so a save can land while Disconnect is still removing secrets. */
class SlowRemoveCredentialStore extends NativeStyleCredentialStore {
  readonly removalStarted = createDeferred<undefined>()
  readonly removalsReleased = createDeferred<undefined>()
  override async remove(reference: CredentialRef) {
    this.removalStarted.resolve(undefined)
    await this.removalsReleased.promise
    return super.remove(reference)
  }
}

async function keepCopy(
  id: string,
  profileId: string,
  syncStatus: 'synced' | 'pending' | 'conflict' = 'synced'
) {
  await getLocalCanvasStore().writeCanvas({
    id,
    providerId: CLOUD_STORAGE_PROVIDER_ID,
    profileId,
    containerId: 'workspace-1',
    name: id,
    figBytes: new Uint8Array(1),
    syncStatus
  })
}

function disconnect(
  serverId: string,
  discovery: CloudDiscovery | null,
  dependencies: Dependencies = {}
) {
  return disconnectCloudServer(serverId, discovery, {
    revoke: () => Promise.resolve(),
    clear: () => Promise.resolve(),
    ...dependencies
  })
}

async function cloudServer(url = SERVER_URL): Promise<CloudServer> {
  return addCloudServer({ kind: 'self-hosted', url })
}

function boundTab(serverId: string, documentId: string) {
  const tab = createTab()
  tab.store.setStorageDocumentSource(
    {
      providerId: CLOUD_STORAGE_PROVIDER_ID,
      profileId: serverId,
      containerId: 'workspace-1',
      documentId
    },
    documentId
  )
  return tab
}

beforeEach(async () => {
  resetLocalCanvasStoreForTests(createMemoryLocalCanvasStore())
  resetOutboxForTests(createMemoryOutbox())
  await clearRecentFiles()
})

afterEach(async () => {
  for (const tab of getTabsSnapshot()) await closeTab(tab.id, 'discard').catch(() => undefined)
  for (const server of cloudServers.value) removeCloudServer(server.id)
  for (const reference of await appCredentialStore.list()) {
    await appCredentialStore.remove(reference)
  }
  await clearRecentFiles()
  resetOutboxForTests()
})

describe('disconnecting a Cloud server', () => {
  test('leaves no document of the server on this device, unsent changes included', async () => {
    const server = await cloudServer()
    await keepCopy('unsent', server.id, 'pending')

    await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))

    expect((await getLocalCanvasStore().listMetas(true)).map(({ id }) => id)).toEqual([])
  })

  test('forgets the server and its copies when it cannot be reached', async () => {
    const server = await cloudServer()
    rememberRecentStorageDocument(
      { providerId: CLOUD_STORAGE_PROVIDER_ID, profileId: server.id, documentId: 'd1' },
      'Ada private doc'
    )
    await keepCopy('uploaded', server.id, 'synced')

    await disconnect(server.id, null, {
      revoke: () => Promise.reject(new Error('offline')),
      discover: () => Promise.reject(new Error('offline'))
    })

    expect(recentFiles.value).toEqual([])
    expect((await getLocalCanvasStore().listMetas(true)).map(({ id }) => id)).toEqual([])
  })

  test('closes the tabs of the server and leaves other servers’ tabs open', async () => {
    const server = await cloudServer()
    const other = await cloudServer(OTHER_SERVER_URL)
    const bound = boundTab(server.id, 'doc-1')
    const kept = boundTab(other.id, 'doc-2')

    await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))

    expect(getTabsSnapshot().map(({ id }) => id)).not.toContain(bound.id)
    expect(getTabsSnapshot().map(({ id }) => id)).toContain(kept.id)
  })

  test('keeps the server and its copies when one of its tabs cannot be closed', async () => {
    const server = await cloudServer()
    await keepCopy('unsent', server.id, 'pending')
    const tab = boundTab(server.id, 'doc-1')
    tab.store.hasUnsavedChanges = () => true
    tab.store.discardRecovery = () => Promise.reject(new Error('tab stuck'))
    const error = spyOn(console, 'error').mockImplementation(() => undefined)

    try {
      await expect(disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))).rejects.toThrow(
        'tab stuck'
      )
      expect(cloudServers.value.map(({ id }) => id)).toContain(server.id)
      expect((await getLocalCanvasStore().listMetas(true)).map(({ id }) => id)).toEqual(['unsent'])
      expect(getTabsSnapshot().map(({ id }) => id)).toContain(tab.id)
    } finally {
      error.mockRestore()
      // The tab of the failed server stays open by design; let the next test close it.
      tab.store.hasUnsavedChanges = () => false
      tab.store.discardRecovery = () => Promise.resolve()
      await closeTab(tab.id, 'discard').catch(() => undefined)
    }
  })

  test('drops the queued uploads and tombstoned copies of the server it discards', async () => {
    const server = await cloudServer()
    const other = await cloudServer(OTHER_SERVER_URL)
    await keepCopy('unsent', server.id, 'pending')
    await keepCopy('deleted', server.id, 'synced')
    await getLocalCanvasStore().tombstone('deleted')
    await keepCopy('elsewhere', other.id, 'pending')
    await getOutbox().enqueue({ canvasId: 'unsent', type: 'putCanvas', revision: 1 })
    await getOutbox().enqueue({ canvasId: 'deleted', type: 'deleteCanvas', revision: 1 })
    await getOutbox().enqueue({ canvasId: 'elsewhere', type: 'putCanvas', revision: 1 })

    await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))

    const metas = await getLocalCanvasStore().listMetas(true)
    expect(metas.filter((copy) => copy.profileId === server.id)).toEqual([])
    expect(metas.map(({ id }) => id)).toEqual(['elsewhere'])
    expect((await getOutbox().list()).map(({ canvasId }) => canvasId)).toEqual(['elsewhere'])
  })

  test('ends a saved session through discovery when the app has no live connection', async () => {
    const server = await cloudServer()
    await saveCloudSessionToken(server.id, 'token-1')
    const discovery = cloudDiscoveryFixture(SERVER_URL)
    const revokes: CloudDiscovery[] = []

    const signedOut = await disconnect(server.id, null, {
      discover: () => Promise.resolve(discovery),
      revoke: (asked) => {
        revokes.push(asked)
        return Promise.resolve()
      }
    })

    expect(revokes).toEqual([discovery])
    expect(signedOut).toBe(true)
  })

  test('ends a pending session the live connection found', async () => {
    const server = await cloudServer()
    spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async (input) => {
        const url = new URL(input instanceof Request ? input.url : String(input))
        if (url.pathname === '/.well-known/pairdraw')
          return Response.json(cloudDiscoveryFixture(SERVER_URL))
        if (url.pathname === '/api/account/status')
          return Response.json({
            user: { userId: 'user-1', email: 'ada@example.com', name: 'Ada' },
            state: 'pending'
          })
        return new Response(null, { status: 404 })
      })
    )
    const first = await refreshCloudConnection(server)
    expect(first.state).toBe('pending')
    let revoked = 0

    await disconnect(server.id, null, {
      discover: () => Promise.reject(new Error('discovery should come from the connection')),
      revoke: () => {
        revoked += 1
        return Promise.resolve()
      }
    })

    expect(revoked).toBe(1)
  })

  test('runs every local cleanup step before leaving the page', async () => {
    const server = await cloudServer()
    await keepCopy('unsent', server.id, 'pending')
    const order: string[] = []

    await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL), {
      revoke: () => {
        order.push('revoke')
        return Promise.resolve()
      },
      clear: () => {
        order.push('clear')
        return Promise.resolve()
      },
      leave: () => {
        order.push('leave')
        expect(cloudServers.value.map(({ id }) => id)).not.toContain(server.id)
        expect(cloudConnection(server.id).discovery).toBeNull()
        expect(recentFiles.value).toEqual([])
      }
    })

    expect(order).toEqual(['revoke', 'clear', 'leave'])
    expect((await getLocalCanvasStore().listMetas(true)).map(({ id }) => id)).toEqual([])
    expect(await getOutbox().list()).toEqual([])
  })

  test('keeps the server when the session token cannot be cleared', async () => {
    const server = await cloudServer()

    await expect(
      disconnect(server.id, cloudDiscoveryFixture(SERVER_URL), {
        clear: () => Promise.reject(new Error('keychain is locked'))
      })
    ).rejects.toThrow('keychain is locked')

    expect(cloudServers.value.map(({ id }) => id)).toContain(server.id)
  })

  test('keeps the server when a copy of the account cannot be removed', async () => {
    const server = await cloudServer()
    const store = createMemoryLocalCanvasStore()
    resetLocalCanvasStoreForTests({ ...store, remove: () => Promise.resolve(false) })
    await keepCopy('uploaded', server.id, 'synced')
    const warn = spyOn(console, 'warn').mockImplementation(() => undefined)

    try {
      await expect(disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))).rejects.toThrow(
        'Could not remove this device’s copy of uploaded'
      )
      expect(cloudServers.value.map(({ id }) => id)).toContain(server.id)
    } finally {
      warn.mockRestore()
    }
  })

  test('forgets only this server and says whether the sign-out worked', async () => {
    const server = await cloudServer()
    const other = await cloudServer(OTHER_SERVER_URL)
    rememberRecentStorageDocument(
      { providerId: CLOUD_STORAGE_PROVIDER_ID, profileId: server.id, documentId: 'd1' },
      'Ada private doc'
    )
    rememberRecentStorageDocument(
      { providerId: CLOUD_STORAGE_PROVIDER_ID, profileId: other.id, documentId: 'd2' },
      'Team doc'
    )
    rememberRecentStorageDocument({ providerId: 's3-compatible', documentId: 'd3' }, 'Bucket file')
    await keepCopy('conflict', server.id, 'conflict')
    await keepCopy('other-copy', other.id, 'synced')

    expect(await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))).toBe(true)

    expect(cloudServers.value.map(({ id }) => id)).toEqual([other.id])
    expect(recentFiles.value.map(({ name }) => name).sort()).toEqual(['Bucket file', 'Team doc'])
    expect((await getLocalCanvasStore().listMetas(true)).map(({ id }) => id)).toEqual([
      'other-copy'
    ])
    expect(
      await disconnect(other.id, cloudDiscoveryFixture(OTHER_SERVER_URL), {
        revoke: () => Promise.reject(new Error('offline'))
      })
    ).toBe(false)
    expect(cloudServers.value).toEqual([])
  })

  test('removes the share secrets kept for the server and keeps other servers’ secrets', async () => {
    const server = await cloudServer()
    const other = await cloudServer(OTHER_SERVER_URL)
    await saveShareSecret(server.id, 'share-1', 'secret-1')
    await saveShareSecret(other.id, 'share-2', 'secret-2')

    await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))

    expect(await readShareSecret(server.id, 'share-1')).toBeNull()
    const kept = await appCredentialStore.list()
    expect(kept.filter((reference) => reference.profileId === server.id)).toEqual([])
    expect(await readShareSecret(other.id, 'share-2')).toBe('secret-2')
  })

  test('removes share secrets and clears them across reconnect when the credential store has no list()', async () => {
    const store = new NativeStyleCredentialStore()
    await appCredentialStore.switchTo(store, [])
    try {
      const serverA = await cloudServer(SERVER_URL)
      const serverB = await cloudServer(OTHER_SERVER_URL)
      await saveShareSecret(serverA.id, 'share-1', 'secret-1')
      await saveShareSecret(serverA.id, 'share-2', 'secret-2')
      await saveShareSecret(serverB.id, 'share-3', 'secret-3')

      await disconnect(serverA.id, cloudDiscoveryFixture(SERVER_URL))

      expect(await readShareSecret(serverA.id, 'share-1')).toBeNull()
      expect(await readShareSecret(serverA.id, 'share-2')).toBeNull()
      expect(await readShareSecret(serverB.id, 'share-3')).toBe('secret-3')

      const reconnectedA = await cloudServer(SERVER_URL)
      expect(reconnectedA.id).toBe(serverA.id)
      expect(await readShareSecret(reconnectedA.id, 'share-1')).toBeNull()
      expect(await readShareSecret(reconnectedA.id, 'share-2')).toBeNull()
    } finally {
      store.clear()
      await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
    }
  })

  test('drops a deleted share id so disconnect only removes remaining secrets', async () => {
    const store = new NativeStyleCredentialStore()
    await appCredentialStore.switchTo(store, [])
    try {
      const server = await cloudServer(SERVER_URL)
      await saveShareSecret(server.id, 'share-1', 'secret-1')
      await saveShareSecret(server.id, 'share-2', 'secret-2')

      await clearShareSecret(server.id, 'share-1')
      expect(await readShareSecret(server.id, 'share-1')).toBeNull()

      const removeSpy = spyOn(store, 'remove')
      try {
        await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))
        expect(removeSpy.mock.calls.map(([reference]) => reference.field)).toEqual([
          'share.share-2'
        ])
      } finally {
        removeSpy.mockRestore()
      }

      expect(await readShareSecret(server.id, 'share-2')).toBeNull()
    } finally {
      store.clear()
      await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
    }
  })

  test('keeps the server and remaining secrets when removing a secret fails, then clears on retry', async () => {
    const store = new NativeStyleCredentialStore()
    await appCredentialStore.switchTo(store, [])
    try {
      const server = await cloudServer(SERVER_URL)
      await saveShareSecret(server.id, 'share-1', 'secret-1')
      await saveShareSecret(server.id, 'share-2', 'secret-2')

      const originalRemove = store.remove.bind(store)
      const removeSpy = spyOn(store, 'remove').mockImplementation((reference) => {
        if (reference.field === 'share.share-2') {
          return Promise.reject(new Error('keychain is locked'))
        }
        return originalRemove(reference)
      })
      try {
        await expect(disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))).rejects.toThrow(
          'keychain is locked'
        )
        expect(cloudServers.value.map(({ id }) => id)).toContain(server.id)
      } finally {
        removeSpy.mockRestore()
      }

      await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))
      expect(cloudServers.value).toEqual([])
      expect(await readShareSecret(server.id, 'share-1')).toBeNull()
      expect(await readShareSecret(server.id, 'share-2')).toBeNull()
    } finally {
      store.clear()
      await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
    }
  })

  test('keeps the list() cleanup path working without duplicate removals', async () => {
    const server = await cloudServer(SERVER_URL)
    await saveShareSecret(server.id, 'share-1', 'secret-1')
    await appCredentialStore.write(
      credentialRef(CLOUD_STORAGE_PROVIDER_ID, 'share.legacy-share', server.id),
      'legacy-secret'
    )
    await saveCloudSessionToken(server.id, 'token-1')

    const removeSpy = spyOn(appCredentialStore, 'remove')
    try {
      await disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))
      const removedFields = removeSpy.mock.calls.map(([reference]) => reference.field).sort()
      expect(removedFields).toEqual(['session', 'share.legacy-share', 'share.share-1'])
    } finally {
      removeSpy.mockRestore()
    }

    expect(await readShareSecret(server.id, 'share-1')).toBeNull()
    expect(await readShareSecret(server.id, 'legacy-share')).toBeNull()
    expect(await appCredentialStore.list()).toEqual([])
  })
  test('keeps no secret or index id for a save that finishes while disconnect removes secrets', async () => {
    const store = new SlowRemoveCredentialStore()
    await appCredentialStore.switchTo(store, [])
    try {
      const server = await cloudServer(SERVER_URL)
      await saveShareSecret(server.id, 'share-1', 'secret-1')
      const disconnecting = disconnect(server.id, cloudDiscoveryFixture(SERVER_URL))
      await store.removalStarted.promise
      const saving = saveShareSecret(server.id, 'share-2', 'secret-2')
      store.removalsReleased.resolve(undefined)
      await Promise.all([disconnecting, saving])
      expect(await readShareSecret(server.id, 'share-1')).toBeNull()
      expect(await readShareSecret(server.id, 'share-2')).toBeNull()
      expect(cloudShareSecretIds(server.id)).toEqual([])
      const reconnected = await cloudServer(SERVER_URL)
      expect(reconnected.id).toBe(server.id)
      expect(await readShareSecret(reconnected.id, 'share-2')).toBeNull()
    } finally {
      store.clear()
      await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
    }
  })
  test('drops the index id when saving a share secret fails', async () => {
    const store = new NativeStyleCredentialStore()
    await appCredentialStore.switchTo(store, [])
    try {
      const server = await cloudServer(SERVER_URL)
      const writeSpy = spyOn(store, 'write').mockImplementation(() =>
        Promise.reject(new Error('keychain is locked'))
      )
      try {
        await expect(saveShareSecret(server.id, 'share-1', 'secret-1')).rejects.toThrow(
          'keychain is locked'
        )
      } finally {
        writeSpy.mockRestore()
      }
      expect(cloudShareSecretIds(server.id)).toEqual([])
      expect(await readShareSecret(server.id, 'share-1')).toBeNull()
    } finally {
      store.clear()
      await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
    }
  })
  test('indexes a share id before its secret reaches the keychain', async () => {
    const store = new NativeStyleCredentialStore()
    await appCredentialStore.switchTo(store, [])
    try {
      const server = await cloudServer(SERVER_URL)
      let indexedDuringWrite: string[] = []
      const originalWrite = store.write.bind(store)
      const writeSpy = spyOn(store, 'write').mockImplementation(async (reference, value) => {
        indexedDuringWrite = cloudShareSecretIds(server.id)
        return originalWrite(reference, value)
      })
      try {
        await saveShareSecret(server.id, 'share-1', 'secret-1')
      } finally {
        writeSpy.mockRestore()
      }
      expect(indexedDuringWrite).toEqual(['share-1'])
    } finally {
      store.clear()
      await appCredentialStore.switchTo(new MemoryCredentialStore(), [])
    }
  })
})
