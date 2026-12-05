import { watch } from 'vue'

import { forgetRecentStorageProfile } from '@/app/recent-files'
import { getLocalCanvasStore } from '@/app/storage/local-store'
import { dropCanvasJobs } from '@/app/storage/sync'

import { cloudServers } from '../servers/store'
import { CLOUD_STORAGE_PROVIDER_ID } from './token'

/**
 * Forgets what this device kept of the account signed in to a server, so the next account here
 * does not find it in Recent: the server's recent documents, and its copies already uploaded.
 * A copy with changes not yet uploaded stays, to upload once its account signs back in, unless
 * `discardUnsent` drops it too (Disconnect, whose dialog says those changes are discarded), with
 * its queued uploads and its deletions that never reached the server.
 */
export async function forgetCloudAccountCopies(
  serverId: string,
  { discardUnsent = false } = {}
): Promise<void> {
  forgetRecentStorageProfile(CLOUD_STORAGE_PROVIDER_ID, serverId)
  const store = getLocalCanvasStore()
  const copies = (await store.listMetas(true)).filter(
    (copy) =>
      copy.providerId === CLOUD_STORAGE_PROVIDER_ID &&
      (copy.profileId ?? 'default') === serverId &&
      (discardUnsent || (copy.syncStatus === 'synced' && !copy.tombstoned))
  )
  for (const copy of copies) {
    let removed = await store.remove(copy.id, { unchangedFrom: copy })
    if (!removed && discardUnsent) {
      // A tab or a sync may have written the row since the listing; take the row as it is now.
      const current = await store.getMeta(copy.id)
      removed = current ? await store.remove(copy.id, { unchangedFrom: current }) : true
    }
    if (!removed) {
      if (!discardUnsent) continue
      throw new Error(`Could not remove this device’s copy of ${copy.id}`)
    }
    // Its uploads were for a server this device is forgetting; queueing them again would fail.
    if (discardUnsent) await dropCanvasJobs(copy.id, { includeDeletes: true })
  }
}

/**
 * Forgets the last account's copies when another signs in to a server where it had expired.
 * Signing out forgets them itself (`signOutOfCloud`).
 */
export function watchCloudAccountSwitches(): () => void {
  return watch(
    () => new Map(cloudServers.value.map((server) => [server.id, server.account?.id])),
    (accounts, previous) => {
      for (const [serverId, accountId] of accounts) {
        const before = previous.get(serverId)
        if (before && accountId && before !== accountId) {
          forgetCloudAccountCopies(serverId).catch((error: unknown) => {
            console.warn('[Cloud] Could not forget the account on this device', error)
          })
        }
      }
    }
  )
}
