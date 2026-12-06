import { isEmptyObject, omit, uniq } from 'es-toolkit'
import * as v from 'valibot'
import { computed, ref } from 'vue'

import { OFFICIAL_CLOUD_URL } from '@/constants'

import { normalizeCloudServerURL } from './address'
import { readCloudServersText, watchCloudServersStorage, writeCloudServersText } from './storage'

const cloudAccountSchema = v.object({
  id: v.string(),
  name: v.string(),
  email: v.string(),
  /** The address of the account's picture on the server; unset shows initials. */
  image: v.optional(v.nullable(v.string()))
})

const cloudServerSchema = v.object({
  /** Lowercase hex from the address, so it can name credentials and storage profiles. */
  id: v.pipe(v.string(), v.regex(/^[0-9a-f]{32}$/)),
  url: v.pipe(v.string(), v.url()),
  kind: v.picklist(['official', 'self-hosted']),
  /** The last account signed in here, kept after sign-in expires to sign back in to it. */
  account: v.nullable(cloudAccountSchema),
  addedAt: v.string()
})

const cloudServersSchema = v.object({
  servers: v.array(cloudServerSchema),
  home: v.nullable(v.string()),
  /** Share link ids with a saved secret, by server id, so stores without list() can forget them. */
  shareSecretIds: v.optional(v.record(v.string(), v.array(v.string())))
})

export type CloudAccount = v.InferOutput<typeof cloudAccountSchema>
export type CloudServer = v.InferOutput<typeof cloudServerSchema>
type CloudServers = v.InferOutput<typeof cloudServersSchema>

const EMPTY: CloudServers = { servers: [], home: null }

function parseCloudServers(text: string | null): unknown {
  if (text === null) return null
  const parsed = v.safeParse(v.pipe(v.string(), v.parseJson(), cloudServersSchema), text)
  return parsed.success ? parsed.output : null
}

const stored = ref<unknown>(parseCloudServers(readCloudServersText()))
// Another tab's write replaces what this tab shows; this tab's own writes reach storage directly.
watchCloudServersStorage(() => {
  stored.value = parseCloudServers(readCloudServersText())
})

const state = computed<CloudServers>(() => {
  const parsed = v.safeParse(cloudServersSchema, stored.value)
  return parsed.success ? parsed.output : EMPTY
})

function write(next: CloudServers): void {
  // Saved before the in-memory state, so a full disk throws here and leaves both unchanged: a share
  // secret must never reach the keychain while its index id is only in memory.
  writeCloudServersText(JSON.stringify(next))
  stored.value = next
}

/** Servers this app has connected to, in the order they were added. */
export const cloudServers = computed(() => state.value.servers)

/** The server whose workspaces Home shows, if any. */
export const homeCloudServer = computed(
  () => state.value.servers.find((server) => server.id === state.value.home) ?? null
)

export function findCloudServer(id: string): CloudServer | null {
  return state.value.servers.find((server) => server.id === id) ?? null
}

/** The same address always gets the same id, on every device. */
async function cloudServerId(url: string): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(url))
  return Array.from(new Uint8Array(digest, 0, 16), (byte) =>
    byte.toString(16).padStart(2, '0')
  ).join('')
}

/**
 * Remembers a server, or returns it when already added. The first server goes on Home. Throws
 * when the address cannot be a server's.
 */
export async function addCloudServer(input: {
  kind: CloudServer['kind']
  url?: string
}): Promise<CloudServer> {
  // A build without an official server has no address for one.
  const url = normalizeCloudServerURL(
    input.kind === 'official' ? (OFFICIAL_CLOUD_URL ?? '') : (input.url ?? '')
  )
  if (!url) throw new TypeError('Cloud server address is invalid')
  const existing = state.value.servers.find((server) => server.url === url)
  if (existing) return existing
  const id = await cloudServerId(url)
  // A second call for the same address may have added it while the id was computed.
  const added = state.value.servers.find((server) => server.url === url)
  if (added) return added
  const server: CloudServer = {
    id,
    url,
    kind: input.kind,
    account: null,
    addedAt: new Date().toISOString()
  }
  const current = state.value
  write({ ...current, servers: [...current.servers, server], home: current.home ?? server.id })
  return server
}

/**
 * On the editor a Cloud server serves on its own address, that server, which the server's own
 * sign-in session reaches without a token. The first server goes on Home.
 */
export async function addCloudSiteServer(
  origin = globalThis.location.origin
): Promise<CloudServer> {
  return isOfficialCloudURL(origin)
    ? addCloudServer({ kind: 'official' })
    : addCloudServer({ kind: 'self-hosted', url: origin })
}

/** Whether a server is the one that serves this editor on its own address. */
export function isCloudSiteServer(id: string, origin = globalThis.location.origin): boolean {
  return findCloudServer(id)?.url === normalizeCloudServerURL(origin)
}

/** Whether an address is this build's official server; false in a build that names none. */
export function isOfficialCloudURL(url: string): boolean {
  const official = OFFICIAL_CLOUD_URL ? normalizeCloudServerURL(OFFICIAL_CLOUD_URL) : null
  return official !== null && normalizeCloudServerURL(url) === official
}

/**
 * The server a link names: one this app knows, or the official one, which a link may add. Null
 * for any other, so a link alone never connects the app anywhere new.
 */
export async function cloudServerForLink(url: string): Promise<CloudServer | null> {
  const known = state.value.servers.find((server) => server.url === url)
  if (known) return known
  return isOfficialCloudURL(url) ? addCloudServer({ kind: 'official' }) : null
}

/**
 * Forgets a server; Home moves to the next one. The share-id index stays: Disconnect forgets the
 * ids whose secrets it removed, and one saved while it ran is found by the next Disconnect.
 */
export function removeCloudServer(id: string): void {
  const current = state.value
  const servers = current.servers.filter((server) => server.id !== id)
  const home = current.home === id ? (servers[0]?.id ?? null) : current.home
  write({ ...current, servers, home })
}

/** Servers whose Disconnect is running, so a share secret saved meanwhile is cleaned up after it. */
const disconnecting = new Set<string>()

export function beginCloudServerDisconnect(serverId: string): void {
  disconnecting.add(serverId)
}

export function endCloudServerDisconnect(serverId: string): void {
  disconnecting.delete(serverId)
}

export function isCloudServerDisconnecting(serverId: string): boolean {
  return disconnecting.has(serverId)
}

export function showCloudServerOnHome(id: string): void {
  if (!findCloudServer(id)) return
  write({ ...state.value, home: id })
}

export function rememberCloudAccount(id: string, account: CloudAccount | null): void {
  const current = state.value
  write({
    ...current,
    servers: current.servers.map((server) => (server.id === id ? { ...server, account } : server))
  })
}

function updatedShareSecretIds(
  existing: Record<string, string[]> | undefined,
  serverId: string,
  ids: string[]
): Record<string, string[]> | undefined {
  const current = existing ?? {}
  const next = ids.length > 0 ? { ...current, [serverId]: ids } : omit(current, [serverId])
  return isEmptyObject(next) ? undefined : next
}

function withShareSecretIds(
  current: CloudServers,
  shareSecretIds: Record<string, string[]> | undefined
): CloudServers {
  return shareSecretIds ? { ...current, shareSecretIds } : omit(current, ['shareSecretIds'])
}

function setShareSecretIds(current: CloudServers, serverId: string, ids: string[]): void {
  write(withShareSecretIds(current, updatedShareSecretIds(current.shareSecretIds, serverId, ids)))
}

/** Share ids currently indexed for a server (non-secret ids only). */
export function cloudShareSecretIds(serverId: string): string[] {
  const map = state.value.shareSecretIds
  const ids = map && Object.hasOwn(map, serverId) ? map[serverId] : undefined
  return ids ? [...ids] : []
}

export function rememberCloudShareSecret(serverId: string, shareId: string): void {
  const current = state.value
  const existing = cloudShareSecretIds(serverId)
  if (existing.includes(shareId)) return
  setShareSecretIds(current, serverId, uniq([...existing, shareId]))
}

export function forgetCloudShareSecret(serverId: string, shareId: string): void {
  const current = state.value
  const existing = cloudShareSecretIds(serverId)
  if (!existing.includes(shareId)) return
  setShareSecretIds(
    current,
    serverId,
    existing.filter((id) => id !== shareId)
  )
}
