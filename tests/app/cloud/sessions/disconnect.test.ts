import { afterEach, beforeEach, expect, test } from 'bun:test'

import { addCloudServer, cloudServers, removeCloudServer } from '@/app/cloud/servers/store'
import { signOutOfCloud } from '@/app/cloud/sessions/sign-out'
import { CLOUD_STORAGE_PROVIDER_ID } from '@/app/cloud/sessions/token'
import { clearRecentFiles, recentFiles, rememberRecentStorageDocument } from '@/app/recent-files'
import {
  createMemoryLocalCanvasStore,
  getLocalCanvasStore,
  resetLocalCanvasStoreForTests
} from '@/app/storage/local-store'

import { cloudDiscoveryFixture } from '#tests/helpers/cloud/discovery'

const URL = 'https://cloud.example.com'

async function keepCopy(id: string, profileId: string, syncStatus: 'synced' | 'pending') {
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

/** What Settings > Cloud > Disconnect runs (CloudSettingsSection.vue `remove`), minus the toast. */
async function disconnect(serverId: string, revoke: () => Promise<void>) {
  try {
    await signOutOfCloud(serverId, cloudDiscoveryFixture(URL), {
      revoke,
      clear: () => Promise.resolve()
    })
  } catch {
    // the section shows a toast and goes on
  }
  removeCloudServer(serverId)
}

beforeEach(async () => {
  resetLocalCanvasStoreForTests(createMemoryLocalCanvasStore())
  await clearRecentFiles()
})
afterEach(async () => {
  for (const server of cloudServers.value) removeCloudServer(server.id)
  await clearRecentFiles()
})

test('Disconnect and discard changes leaves no document of the server on this device', async () => {
  const server = await addCloudServer({ kind: 'self-hosted', url: URL })
  await keepCopy('unsent', server.id, 'pending')

  await disconnect(server.id, () => Promise.resolve())

  expect((await getLocalCanvasStore().listMetas(true)).map(({ id }) => id)).toEqual([])
})

test('Disconnect still forgets the server’s recent documents and copies when the server is unreachable', async () => {
  const server = await addCloudServer({ kind: 'self-hosted', url: URL })
  rememberRecentStorageDocument(
    { providerId: CLOUD_STORAGE_PROVIDER_ID, profileId: server.id, documentId: 'd1' },
    'Ada private doc'
  )
  await keepCopy('uploaded', server.id, 'synced')

  await disconnect(server.id, () => Promise.reject(new Error('offline')))

  expect(recentFiles.value).toEqual([])
  expect((await getLocalCanvasStore().listMetas(true)).map(({ id }) => id)).toEqual([])
})
