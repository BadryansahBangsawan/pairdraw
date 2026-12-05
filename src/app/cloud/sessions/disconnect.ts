import type { CloudDiscovery } from '@pairdraw/cloud/contract'

import { removeCloudServer } from '../servers/store'
import { forgetCloudConnection } from './connection'
import { forgetCloudAccountCopies } from './forget'
import { signOutOfCloud, type CloudSignOutDependencies } from './sign-out'
import { clearCloudSessionToken } from './token'

/**
 * Settings > Cloud > Disconnect: ends the session on the server when there is one to end, then
 * forgets the server here either way, with its recent documents and every copy of them on this
 * device, changes not yet uploaded included. Resolves false when the server could not sign out.
 */
export async function disconnectCloudServer(
  serverId: string,
  discovery: CloudDiscovery | null,
  dependencies?: CloudSignOutDependencies
): Promise<boolean> {
  let signedOut = true
  if (discovery) {
    signedOut = await signOutOfCloud(serverId, discovery, dependencies).then(
      () => true,
      () => false
    )
  }
  await clearCloudSessionToken(serverId).catch(() => undefined)
  await forgetCloudAccountCopies(serverId, { discardUnsent: true }).catch((error: unknown) => {
    console.warn('[Cloud] Could not forget the server on this device', error)
  })
  forgetCloudConnection(serverId)
  removeCloudServer(serverId)
  return signedOut
}
