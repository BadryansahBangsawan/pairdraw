import {
  forgetSessionBackupHandle,
  readBrowserFileFingerprint,
  recoverySnapshotMeta
} from '@/app/document/recovery/meta'
import type {
  RecoverySnapshot,
  RecoverySnapshotInput,
  RecoveryStore
} from '@/app/document/recovery/types'

export function createMemoryRecoveryStore(): RecoveryStore {
  const snapshots = new Map<string, RecoverySnapshot>()

  return {
    async list() {
      return [...snapshots.values()]
        .map(({ figBytes: _figBytes, ...metadata }) => structuredClone(metadata))
        .toSorted((left, right) => right.updatedAt.localeCompare(left.updatedAt))
    },
    async read(id: string) {
      const snapshot = snapshots.get(id)
      return snapshot ? structuredClone(snapshot) : null
    },
    async write(input: RecoverySnapshotInput) {
      const file =
        input.source && !('handleName' in input.source)
          ? await readBrowserFileFingerprint(input.source.handle)
          : undefined
      const metadata = recoverySnapshotMeta(input, file)
      snapshots.set(input.id, {
        ...metadata,
        figBytes: new Uint8Array(input.figBytes)
      })
      return structuredClone(metadata)
    },
    async remove(id: string) {
      snapshots.delete(id)
      forgetSessionBackupHandle(id)
    },
    async clear() {
      for (const id of snapshots.keys()) forgetSessionBackupHandle(id)
      snapshots.clear()
    }
  }
}
