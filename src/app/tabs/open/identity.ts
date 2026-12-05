import type { DocumentSourceIdentity } from '@/app/document/io/types'
import type { StoredSourceIdentity } from '@/app/document/recovery/types'
import { IS_TAURI } from '@/constants'

type IdentitySource = {
  getSourceIdentity: () => DocumentSourceIdentity
}

type IdentifiedTab = {
  store: IdentitySource
}

export function hasFileIdentity(identity: DocumentSourceIdentity): boolean {
  return !!(identity.handle || identity.path)
}

async function handlesMatch(
  first: FileSystemFileHandle | null,
  second: FileSystemFileHandle | null
): Promise<boolean> {
  if (!first || !second) return false
  if (first === second) return true
  try {
    return await first.isSameEntry(second)
  } catch {
    return false
  }
}

/** Where a path leads on disk: the device and inode, which every spelling of a file shares. */
type FileStat = (path: string) => Promise<{ dev: number | null; ino: number | null }>

/** Only the desktop app reaches the file system; elsewhere a path compares by its spelling. */
const desktopStat: FileStat | null = IS_TAURI
  ? async (path) => {
      const { stat } = await import('@tauri-apps/plugin-fs')
      return stat(path)
    }
  : null

/**
 * Whether two spellings of a desktop path, such as one through a symlinked folder, lead to the
 * same file, as the shell's document registry decides by the canonical path. Platforms without
 * inode numbers (Windows) compare the spelling only.
 */
async function pathsMatch(first: string, second: string, stat: FileStat | null): Promise<boolean> {
  if (first === second) return true
  if (!stat) return false
  try {
    const [a, b] = await Promise.all([stat(first), stat(second)])
    return a.ino !== null && a.dev !== null && a.ino === b.ino && a.dev === b.dev
  } catch {
    return false
  }
}

export type FileIdentityOptions = {
  /** Reads a path's device and inode; the desktop file system by default. */
  stat?: FileStat | null
}

export async function fileIdentitiesMatch(
  first: DocumentSourceIdentity,
  second: DocumentSourceIdentity,
  { stat = desktopStat }: FileIdentityOptions = {}
): Promise<boolean> {
  if (first.path && second.path && (await pathsMatch(first.path, second.path, stat))) return true
  return handlesMatch(first.handle, second.handle)
}

/**
 * Coarse match of a stored file against an opened file by path or browser file name. Callers
 * (`src/app/document/recovery/backups.ts`) narrow browser matches further by live handle
 * (`isSameEntry`) or stored file fingerprint (`size`, `lastModified`).
 */
export function storedIdentityMatchesFile(
  stored: StoredSourceIdentity,
  identity: DocumentSourceIdentity
): boolean {
  if (stored.path && identity.path) return stored.path === identity.path
  return stored.handleName !== null && identity.handle?.name === stored.handleName
}

export async function findTabByFileIdentity<T extends IdentifiedTab>(
  tabs: readonly T[],
  identity: DocumentSourceIdentity,
  options?: FileIdentityOptions
): Promise<T | null> {
  if (!hasFileIdentity(identity)) return null
  for (const tab of tabs) {
    const storedIdentity = tab.store.getSourceIdentity()
    if (
      (await fileIdentitiesMatch(storedIdentity, identity, options)) &&
      tab.store.getSourceIdentity() === storedIdentity
    ) {
      return tab
    }
  }
  return null
}
