import type {
  RecoverySnapshotInput,
  RecoverySnapshotMeta,
  StoredFileFingerprint
} from '@/app/document/recovery/types'

/**
 * The browser file each backup written or matched in this session belongs to. A stored backup
 * cannot keep a live handle (Chromium crashes reading one back from IndexedDB); while the session
 * lasts, the live handle tells same-named files apart with `isSameEntry`.
 */
const sessionHandles = new Map<string, FileSystemFileHandle>()

/** The live browser file a backup belongs to in this session, if known. */
export function sessionBackupHandle(id: string): FileSystemFileHandle | null {
  return sessionHandles.get(id) ?? null
}

/** Records the live browser file handle a backup matched in this session. */
export function rememberSessionBackupHandle(id: string, handle: FileSystemFileHandle): void {
  sessionHandles.set(id, handle)
}

/** Drops the live browser file handle recorded for a removed backup. */
export function forgetSessionBackupHandle(id: string): void {
  sessionHandles.delete(id)
}

/** Drops all live browser file handles recorded in this session. */
export function clearSessionBackupHandles(): void {
  sessionHandles.clear()
}

/** Reads a browser file's size and last-modified time, or undefined when unavailable. */
export async function readBrowserFileFingerprint(
  handle: FileSystemFileHandle | null
): Promise<StoredFileFingerprint | undefined> {
  if (!handle || typeof handle.getFile !== 'function') return undefined
  try {
    const file = await handle.getFile()
    return { size: file.size, lastModified: file.lastModified }
  } catch {
    return undefined
  }
}

/** What a recovery store keeps about a snapshot it writes now, beside its bytes. */
export function recoverySnapshotMeta(
  input: RecoverySnapshotInput,
  file?: StoredFileFingerprint
): RecoverySnapshotMeta {
  const source = input.source
  // A copy read back from a store carries no live file and leaves what this session knows.
  if (!source || !('handleName' in source)) {
    if (source?.handle) sessionHandles.set(input.id, source.handle)
    else sessionHandles.delete(input.id)
  }
  return {
    id: input.id,
    documentName: input.documentName || 'Untitled',
    updatedAt: new Date().toISOString(),
    byteLength: input.figBytes.byteLength,
    formatVersion: 1,
    // A plain copy of name, path, and file facts only: a live handle cannot be stored, and a
    // reactive source would not clone.
    ...(source
      ? {
          source:
            'handleName' in source
              ? source
              : {
                  handleName: source.handle?.name ?? null,
                  path: source.path,
                  ...(file ? { file } : {})
                }
        }
      : {})
  }
}
