import type { DocumentSourceIdentity } from '@/app/document/io/types'
import { sessionBackupHandle } from '@/app/document/recovery/meta'
import { getRecoveryStore } from '@/app/document/recovery/store'
import type { RecoverySnapshotMeta, RecoveryStore } from '@/app/document/recovery/types'
import { fileIdentitiesMatch, storedIdentityMatchesFile } from '@/app/tabs/open/identity'

/**
 * How long a file's backup waits for that file to open again before the startup Recover dialog
 * lists it too, as a file moved, renamed or never reopened would otherwise hide it for good.
 */
export const FILE_BACKUP_UNCLAIMED_MS = 7 * 24 * 60 * 60 * 1000

type FileBackup = {
  snapshot: RecoverySnapshotMeta
  /**
   * Whether the backup is this file's for sure. A browser backup from an earlier session is known
   * by its file's name alone, which another file can share, so it is only maybe this file's.
   */
  certain: boolean
}

async function matchFileBackups(
  identity: DocumentSourceIdentity,
  store: RecoveryStore
): Promise<FileBackup[]> {
  const matches: FileBackup[] = []
  for (const snapshot of await store.list()) {
    if (!snapshot.source || !storedIdentityMatchesFile(snapshot.source, identity)) continue
    if (snapshot.source.path && identity.path) {
      matches.push({ snapshot, certain: true })
      continue
    }
    const handle = sessionBackupHandle(snapshot.id)
    if (!handle) {
      matches.push({ snapshot, certain: false })
    } else if (await fileIdentitiesMatch({ handle, path: null }, identity)) {
      matches.push({ snapshot, certain: true })
    }
  }
  return matches
}

/** The backups of unsaved changes kept for this file, newest first. */
export async function findFileBackups(
  identity: DocumentSourceIdentity,
  store: RecoveryStore = getRecoveryStore()
): Promise<RecoverySnapshotMeta[]> {
  return (await matchFileBackups(identity, store)).map((match) => match.snapshot)
}

/**
 * Deletes the file's backups once it was saved: they hold changes older than the file now does.
 * `except` is the saving document's own backup, which may already hold newer changes. A backup
 * that is only maybe this file's stays: it may hold another file's unsaved changes.
 */
export async function removeFileBackups(
  identity: DocumentSourceIdentity,
  { except, store = getRecoveryStore() }: { except?: string; store?: RecoveryStore } = {}
): Promise<void> {
  const backups = await matchFileBackups(identity, store)
  await Promise.all(
    backups
      .filter((backup) => backup.certain && backup.snapshot.id !== except)
      .map((backup) => store.remove(backup.snapshot.id))
  )
}

/**
 * The backup to offer for a file that just opened: the newest one, which holds the latest
 * changes. Older backups of the same file are stale and go, as do backups older than the file's
 * last change when `modifiedAt` gives it: the file already holds something newer. Backups that
 * are this file's for sure come first; one that is only maybe this file's is offered, so the
 * person decides, but never deleted.
 */
export async function takeFileBackup(
  identity: DocumentSourceIdentity,
  { modifiedAt, store = getRecoveryStore() }: { modifiedAt?: number; store?: RecoveryStore } = {}
): Promise<RecoverySnapshotMeta | null> {
  const matches = await matchFileBackups(identity, store)
  const certain = matches.filter((match) => match.certain)
  const backups = (certain.length > 0 ? certain : matches).map((match) => match.snapshot)
  const newest = backups.at(0)
  const current =
    newest && (modifiedAt === undefined || Date.parse(newest.updatedAt) >= modifiedAt)
      ? newest
      : null
  await Promise.all(
    certain
      .map((match) => match.snapshot)
      .filter((backup) => backup !== current)
      .map((backup) => store.remove(backup.id))
  )
  return current
}

/**
 * Whether the startup Recover dialog lists this copy: a document with no file always, a file's
 * backup once it went unclaimed for long.
 */
export function listedAtStartup(snapshot: RecoverySnapshotMeta, now = Date.now()): boolean {
  if (!snapshot.source) return true
  return now - Date.parse(snapshot.updatedAt) >= FILE_BACKUP_UNCLAIMED_MS
}
