import type { DocumentSourceIdentity } from '@/app/document/io/types'
import {
  readBrowserFileFingerprint,
  rememberSessionBackupHandle,
  sessionBackupHandle
} from '@/app/document/recovery/meta'
import { getRecoveryStore } from '@/app/document/recovery/store'
import type {
  RecoverySnapshotMeta,
  RecoveryStore,
  StoredFileFingerprint
} from '@/app/document/recovery/types'
import { fileIdentitiesMatch, storedIdentityMatchesFile } from '@/app/tabs/open/identity'

/**
 * How long a file's backup waits for that file to open again before the startup Recover dialog
 * lists it too, as a file moved, renamed or never reopened would otherwise hide it for good.
 */
export const FILE_BACKUP_UNCLAIMED_MS = 7 * 24 * 60 * 60 * 1000

function fingerprintsMatch(
  stored: StoredFileFingerprint | undefined,
  opened: StoredFileFingerprint | undefined
): boolean {
  return (
    stored !== undefined &&
    opened !== undefined &&
    stored.size === opened.size &&
    stored.lastModified === opened.lastModified
  )
}

/**
 * Backups known to belong to `identity`: desktop files match by path, same-session browser files
 * match by the live handle (`isSameEntry`), and earlier-session browser files match when the
 * reopened file's size and last-modified time match the fingerprint saved with the backup. A
 * name-only match with no matching fingerprint is skipped so another file with the same name is
 * never offered or able to delete it.
 */
async function matchFileBackups(
  identity: DocumentSourceIdentity,
  store: RecoveryStore
): Promise<RecoverySnapshotMeta[]> {
  const matches: RecoverySnapshotMeta[] = []
  let openedFingerprint: StoredFileFingerprint | undefined
  let readOpened = false
  for (const snapshot of await store.list()) {
    if (!snapshot.source || !storedIdentityMatchesFile(snapshot.source, identity)) continue
    if (snapshot.source.path && identity.path) {
      matches.push(snapshot)
      continue
    }
    const handle = sessionBackupHandle(snapshot.id)
    if (handle) {
      if (await fileIdentitiesMatch({ handle, path: null }, identity)) matches.push(snapshot)
      continue
    }
    if (!snapshot.source.file || !identity.handle) continue
    if (!readOpened) {
      openedFingerprint = await readBrowserFileFingerprint(identity.handle)
      readOpened = true
    }
    if (fingerprintsMatch(snapshot.source.file, openedFingerprint)) {
      rememberSessionBackupHandle(snapshot.id, identity.handle)
      matches.push(snapshot)
    }
  }
  return matches
}

/** The backups of unsaved changes kept for this file, newest first. */
export async function findFileBackups(
  identity: DocumentSourceIdentity,
  store: RecoveryStore = getRecoveryStore()
): Promise<RecoverySnapshotMeta[]> {
  return matchFileBackups(identity, store)
}

/**
 * Deletes the file's backups once it was saved: they hold changes older than the file now does.
 * `except` is the saving document's own backup, which may already hold newer changes.
 */
export async function removeFileBackups(
  identity: DocumentSourceIdentity,
  { except, store = getRecoveryStore() }: { except?: string; store?: RecoveryStore } = {}
): Promise<void> {
  const backups = await matchFileBackups(identity, store)
  await Promise.all(
    backups.filter((backup) => backup.id !== except).map((backup) => store.remove(backup.id))
  )
}

/**
 * The backup to offer for a file that just opened: the newest one, which holds the latest
 * changes. Older backups of the same file are stale and go, as do backups older than the file's
 * last change when `modifiedAt` gives it: the file already holds something newer.
 */
export async function takeFileBackup(
  identity: DocumentSourceIdentity,
  { modifiedAt, store = getRecoveryStore() }: { modifiedAt?: number; store?: RecoveryStore } = {}
): Promise<RecoverySnapshotMeta | null> {
  const backups = await matchFileBackups(identity, store)
  const newest = backups.at(0)
  const current =
    newest && (modifiedAt === undefined || Date.parse(newest.updatedAt) >= modifiedAt)
      ? newest
      : null
  await Promise.all(
    backups.filter((backup) => backup !== current).map((backup) => store.remove(backup.id))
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
