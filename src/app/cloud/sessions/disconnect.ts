import { signOutFromCloud } from '@pairdraw/cloud/client'
import type { CloudDiscovery } from '@pairdraw/cloud/contract'

import { appCredentialStore } from '@/app/settings/credentials/app'
import { credentialKey } from '@/app/settings/credentials/reference'
import { getTabsSnapshot, closeTab } from '@/app/tabs'

import {
  beginCloudServerDisconnect,
  cloudShareSecretIds,
  endCloudServerDisconnect,
  findCloudServer,
  forgetCloudShareSecret,
  removeCloudServer
} from '../servers/store'
import { shareSecretRef } from '../sharing/secrets'
import { cloudConnection, discoverCloudServer, forgetCloudConnection } from './connection'
import { forgetCloudAccountCopies } from './forget'
import {
  leaveCloudSiteAfterSignOut,
  signOutOfCloud,
  type CloudSignOutDependencies
} from './sign-out'
import { CLOUD_STORAGE_PROVIDER_ID, clearCloudSessionToken, readCloudSessionToken } from './token'

export type CloudDisconnectDependencies = CloudSignOutDependencies & {
  discover?(url: string): Promise<CloudDiscovery>
  /** Where the page goes once everything here is forgotten; the site's welcome page by default. */
  leave?(serverId: string, discovery: CloudDiscovery): void
}

const defaults: CloudDisconnectDependencies = {
  revoke: signOutFromCloud,
  clear: clearCloudSessionToken,
  discover: discoverCloudServer,
  leave: leaveCloudSiteAfterSignOut
}

/**
 * Closes the tabs of this server, so nothing of them is saved again while it is being forgotten.
 * A tab that will not close stops the disconnect: keeping it open would let its next save
 * recreate a copy and an upload for a server that is no longer here.
 */
async function closeServerTabs(serverId: string): Promise<void> {
  for (const tab of getTabsSnapshot()) {
    const binding = tab.store.getStorageBinding()
    if (!binding || binding.providerId !== CLOUD_STORAGE_PROVIDER_ID) continue
    if ((binding.profileId ?? 'default') !== serverId) continue
    await closeTab(tab.id, 'discard')
  }
}

/**
 * Every credential kept under the server here. Stores without `list()`, such as the desktop
 * keychain, rely on the per-server index of share ids so share link secrets are still removed.
 */
async function forgetServerSecrets(serverId: string): Promise<void> {
  const listed = (await appCredentialStore.list()).filter(
    (reference) =>
      reference.integrationId === CLOUD_STORAGE_PROVIDER_ID && reference.profileId === serverId
  )
  const indexedIds = cloudShareSecretIds(serverId)
  const indexed = indexedIds.map((shareId) => shareSecretRef(serverId, shareId))
  // The session token and every share link's secret are kept under the server as their profile.
  const secrets = [
    ...new Map(
      [...listed, ...indexed].map((reference) => [credentialKey(reference), reference])
    ).values()
  ]
  await Promise.all(secrets.map((reference) => appCredentialStore.remove(reference)))
  // Only ids whose secret this removed leave the index: one saved while removal ran stays
  // indexed, so the next Disconnect of the server still finds its secret.
  for (const shareId of indexedIds) forgetCloudShareSecret(serverId, shareId)
}

/**
 * Settings > Cloud > Disconnect: ends the session on the server when there is one to end, then
 * forgets the server here either way, with its recent documents, its share secrets and every copy
 * of them on this device, changes not yet uploaded included. The page leaves only after all of
 * that is done. Resolves false when the server could not sign out; rejects, keeping the server,
 * when the device could not be cleared of it.
 */
export async function disconnectCloudServer(
  serverId: string,
  discovery: CloudDiscovery | null,
  dependencies: Partial<CloudDisconnectDependencies> = {}
): Promise<boolean> {
  const deps = { ...defaults, ...dependencies }
  beginCloudServerDisconnect(serverId)
  try {
    await closeServerTabs(serverId)

    // A server out of reach since startup has no live discovery; ask it once more before ending
    // its session, since the token it issued is still there to end.
    const server = findCloudServer(serverId)
    const connection = cloudConnection(serverId)
    const discover = deps.discover ?? discoverCloudServer
    const reachable =
      discovery ??
      connection.discovery ??
      (server ? await discover(server.url).catch(() => null) : null)
    const token = await readCloudSessionToken(serverId).catch(() => null)
    const hasSession = token !== null || Boolean(connection.account ?? server?.account)

    let signedOut = true
    if (reachable && (hasSession || discovery !== null)) {
      signedOut = await signOutOfCloud(serverId, reachable, {
        revoke: deps.revoke,
        clear: deps.clear,
        // The page leaves only when everything below is done, never from inside the sign-out.
        leave: () => undefined
      }).then(
        () => true,
        () => false
      )
    } else if (token !== null) {
      // A session this device holds, on a server that cannot be reached to end it.
      signedOut = false
    }
    // Signing out clears the token itself; a failed or impossible sign-out still ends it here, so a
    // removed server cannot keep a live sign-in behind.
    if (!signedOut) await deps.clear(serverId)

    await forgetServerSecrets(serverId)
    await forgetCloudAccountCopies(serverId, { discardUnsent: true })
    forgetCloudConnection(serverId)
    removeCloudServer(serverId)
    if (signedOut && reachable) (deps.leave ?? leaveCloudSiteAfterSignOut)(serverId, reachable)
    return signedOut
  } finally {
    endCloudServerDisconnect(serverId)
  }
}
