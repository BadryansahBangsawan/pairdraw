import 'fake-indexeddb/auto'
import { describe, expect, test } from 'bun:test'

import type { DocumentSourceIdentity } from '@/app/document/io/types'
import { listedAtStartup, removeFileBackups, takeFileBackup } from '@/app/document/recovery/backups'
import { createIdbRecoveryStore } from '@/app/document/recovery/idb'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { clearSessionBackupHandles } from '@/app/document/recovery/meta'

import { asDouble } from '#tests/helpers/doubles'

/** A browser file: the File System Access API gives a handle, never a path. */
function browserFile(
  name: string,
  stats: { size: number; lastModified: number } = { size: 128, lastModified: 1_700_000_000_000 }
): DocumentSourceIdentity {
  const handle = asDouble<FileSystemFileHandle>({
    kind: 'file',
    name,
    isSameEntry: async (other: FileSystemHandle) => other === handle,
    getFile: async () =>
      new File([new Uint8Array(stats.size)], name, { lastModified: stats.lastModified })
  })
  return { handle, path: null }
}

describe('backups of two browser files with the same name', () => {
  test('saving one file keeps the other file’s backup of unsaved changes', async () => {
    const store = createMemoryRecoveryStore()
    // Unsaved changes to ~/work/landing.fig, kept after the tab crashed.
    const work = browserFile('landing.fig')
    await store.write({
      id: 'work-backup',
      documentName: 'landing',
      figBytes: new Uint8Array([1]),
      source: work
    })

    // A different file that only shares the name, ~/personal/landing.fig, is saved.
    const personal = browserFile('landing.fig')
    await removeFileBackups(personal, { except: 'personal-own', store })

    expect((await store.list()).map((snapshot) => snapshot.id)).toEqual(['work-backup'])
  })

  test('opening one file does not offer or delete the other file’s backup', async () => {
    const store = createMemoryRecoveryStore()
    const work = browserFile('landing.fig')
    const backup = await store.write({
      id: 'work-backup',
      documentName: 'landing',
      figBytes: new Uint8Array([1]),
      source: work
    })

    const personal = browserFile('landing.fig')
    const offered = await takeFileBackup(personal, {
      modifiedAt: Date.parse(backup.updatedAt) + 1000,
      store
    })

    expect(offered).toBeNull()
    expect((await store.list()).map((snapshot) => snapshot.id)).toEqual(['work-backup'])
  })

  test('a backup from an earlier session survives saving a file with the same name', async () => {
    const store = createMemoryRecoveryStore()
    // After a reload the backup keeps only its file's name, so it may belong to another file.
    await store.write({
      id: 'earlier-session',
      documentName: 'landing',
      figBytes: new Uint8Array([1]),
      source: { path: null, handleName: 'landing.fig' }
    })

    await removeFileBackups(browserFile('landing.fig'), { store })

    expect((await store.list()).map((snapshot) => snapshot.id)).toEqual(['earlier-session'])
  })

  test('opening a browser file after a reload does not offer an earlier-session backup by name alone', async () => {
    const store = createMemoryRecoveryStore()
    // After a reload no live handle survives, so a same-named file may be a different file on disk.
    const backup = await store.write({
      id: 'earlier-session',
      documentName: 'landing',
      figBytes: new Uint8Array([1]),
      source: { path: null, handleName: 'landing.fig' }
    })

    const personal = browserFile('landing.fig')
    const offered = await takeFileBackup(personal, {
      modifiedAt: Date.parse(backup.updatedAt) - 1000,
      store
    })

    expect(offered).toBeNull()
    expect((await store.list()).map((snapshot) => snapshot.id)).toEqual(['earlier-session'])
    expect(listedAtStartup(backup)).toBe(false)
  })

  test('after a reload, the same browser file is offered its backup while a different same-named file is not', async () => {
    const store = createIdbRecoveryStore()
    await store.clear()
    try {
      const workStats = { size: 512, lastModified: 1_700_000_001_000 }
      const personalStats = { size: 768, lastModified: 1_700_000_002_000 }
      const work = browserFile('landing.fig', workStats)
      const backup = await store.write({
        id: 'work-backup',
        documentName: 'landing',
        figBytes: new Uint8Array([1, 2, 3]),
        source: work
      })

      // Simulate a page reload: in-memory session handles are gone.
      clearSessionBackupHandles()

      // A live file backup is offered on file reopen, not at startup (nor in another tab).
      expect(listedAtStartup(backup)).toBe(false)

      // Opening or saving a different file with the same name must neither offer nor delete it.
      const personal = browserFile('landing.fig', personalStats)
      expect(
        await takeFileBackup(personal, {
          modifiedAt: Date.parse(backup.updatedAt) - 1000,
          store
        })
      ).toBeNull()
      await removeFileBackups(personal, { store })
      expect((await store.list()).map((snapshot) => snapshot.id)).toEqual(['work-backup'])

      // Reopening the same file (fresh handle, matching size and lastModified) offers its backup.
      let workCurrentStats = workStats
      const workReopenedHandle = asDouble<FileSystemFileHandle>({
        kind: 'file',
        name: 'landing.fig',
        isSameEntry: async (other: FileSystemHandle) => other === workReopenedHandle,
        getFile: async () =>
          new File([new Uint8Array(workCurrentStats.size)], 'landing.fig', {
            lastModified: workCurrentStats.lastModified
          })
      })
      const workReopened: DocumentSourceIdentity = { handle: workReopenedHandle, path: null }
      const offered = await takeFileBackup(workReopened, {
        modifiedAt: Date.parse(backup.updatedAt) - 1000,
        store
      })
      expect(offered?.id).toBe('work-backup')

      // Saving the reopened file after postponing drops the stale backup even though disk stats changed.
      workCurrentStats = { size: 600, lastModified: 1_700_000_010_000 }
      await removeFileBackups(workReopened, { store })
      expect(await store.list()).toEqual([])
    } finally {
      await store.clear()
    }
  })
})
