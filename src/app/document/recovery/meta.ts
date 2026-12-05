import type { RecoverySnapshotInput, RecoverySnapshotMeta } from '@/app/document/recovery/types'

/**
 * The browser file each backup written in this session belongs to. A stored backup keeps only its
 * file's name, which another file can share; while the session lasts, the live handle tells the
 * two apart.
 */
const sessionHandles = new Map<string, FileSystemFileHandle>()

/** The live browser file a backup written in this session belongs to, if any. */
export function sessionBackupHandle(id: string): FileSystemFileHandle | null {
  return sessionHandles.get(id) ?? null
}

/** Drops the live browser file handle recorded for a removed backup. */
export function forgetSessionBackupHandle(id: string): void {
  sessionHandles.delete(id)
}

/** Drops all live browser file handles recorded in this session. */
export function clearSessionBackupHandles(): void {
  sessionHandles.clear()
}

/** What a recovery store keeps about a snapshot it writes now, beside its bytes. */
export function recoverySnapshotMeta(input: RecoverySnapshotInput): RecoverySnapshotMeta {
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
    // A plain copy of name and path only: a live handle cannot be stored, and a reactive source
    // would not clone.
    ...(source
      ? {
          source:
            'handleName' in source
              ? source
              : { handleName: source.handle?.name ?? null, path: source.path }
        }
      : {})
  }
}
