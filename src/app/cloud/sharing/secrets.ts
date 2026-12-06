import { appCredentialServices } from '@/app/settings/credentials/app'
import { credentialRef } from '@/app/settings/credentials/reference'

import {
  findCloudServer,
  forgetCloudShareSecret,
  isCloudServerDisconnecting,
  rememberCloudShareSecret
} from '../servers/store'
import { CLOUD_STORAGE_PROVIDER_ID } from '../sessions/token'

/**
 * A share link's secret, kept only on the device that made it: the server stores a hash, so
 * another device has to reset the link before it can copy one.
 */
export const shareSecretRef = (serverId: string, shareId: string) =>
  credentialRef(CLOUD_STORAGE_PROVIDER_ID, `share.${shareId}`, serverId)

export function readShareSecret(serverId: string, shareId: string): Promise<string | null> {
  return appCredentialServices.resolver.resolve(shareSecretRef(serverId, shareId))
}

export async function saveShareSecret(
  serverId: string,
  shareId: string,
  secret: string
): Promise<void> {
  // Indexed first: a secret in the keychain with no index id is one Disconnect cannot find.
  rememberCloudShareSecret(serverId, shareId)
  try {
    await appCredentialServices.manager.set(shareSecretRef(serverId, shareId), secret)
  } catch (error) {
    forgetCloudShareSecret(serverId, shareId)
    throw error
  }
  // Disconnect ran while the write was in flight, or the server is gone: keep neither.
  if (isCloudServerDisconnecting(serverId) || !findCloudServer(serverId)) {
    // Re-recorded first: Disconnect may have removed the id while this write was in flight, and a
    // failed clear keeps the id, so the next Disconnect of this server finds the secret again.
    rememberCloudShareSecret(serverId, shareId)
    await appCredentialServices.manager.clear(shareSecretRef(serverId, shareId))
    forgetCloudShareSecret(serverId, shareId)
  }
}

export async function clearShareSecret(serverId: string, shareId: string): Promise<void> {
  await appCredentialServices.manager.clear(shareSecretRef(serverId, shareId))
  forgetCloudShareSecret(serverId, shareId)
}
