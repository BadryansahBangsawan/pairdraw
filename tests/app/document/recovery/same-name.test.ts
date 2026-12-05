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

      // Opening or saving a different file with the same name must neither offer nor delete it,
      // whether it differs in size, lastModified, or both.
      for (const other of [
        browserFile('landing.fig', personalStats),
        browserFile('landing.fig', {
          size: workStats.size,
          lastModified: personalStats.lastModified
        }),
        browserFile('landing.fig', {
          size: personalStats.size,
          lastModified: workStats.lastModified
        })
      ]) {
        expect(
          await takeFileBackup(other, {
            modifiedAt: Date.parse(backup.updatedAt) - 1000,
            store
          })
        ).toBeNull()
        await removeFileBackups(other, { store })
      }
      expect((await store.list()).map((snapshot) => snapshot.id)).toEqual(['work-backup'])

      // Reopening the same file (fresh handle, matching size and lastModified) offers its backup.
      const workReopened = browserFile('landing.fig', workStats)
      const offered = await takeFileBackup(workReopened, {
        modifiedAt: Date.parse(backup.updatedAt) - 1000,
        store
      })
      expect(offered?.id).toBe('work-backup')

      // A fingerprint-only match is never deleted automatically on save (e.g. from a second tab).
      await removeFileBackups(workReopened, { store })
      expect((await store.list()).map((snapshot) => snapshot.id)).toEqual(['work-backup'])
    } finally {
      await store.clear()
    }
  })

  test('an identical same-named copy neither steals a backup from the real file nor deletes it on save', async () => {
    const store = createIdbRecoveryStore()
    await store.clear()
    try {
      const sharedStats = { size: 512, lastModified: 1_700_000_001_000 }
      const realFile = browserFile('landing.fig', sharedStats)
      const backup = await store.write({
        id: 'work-backup',
        documentName: 'landing',
        figBytes: new Uint8Array([1, 2, 3]),
        source: realFile
      })

      // Simulate a reload: sessionHandles is empty.
      clearSessionBackupHandles()

      // Opening an identical copy (e.g. Finder copy with same size and lastModified) offers the
      // backup, but must not bind it away from the real file or delete it on save.
      const copy = browserFile('landing.fig', sharedStats)
      expect(
        (await takeFileBackup(copy, { modifiedAt: Date.parse(backup.updatedAt) - 1000, store }))?.id
      ).toBe('work-backup')

      const realReopened = browserFile('landing.fig', sharedStats)
      expect(
        (
          await takeFileBackup(realReopened, {
            modifiedAt: Date.parse(backup.updatedAt) - 1000,
            store
          })
        )?.id
      ).toBe('work-backup')

      await removeFileBackups(copy, { store })
      expect((await store.list()).map((snapshot) => snapshot.id)).toEqual(['work-backup'])
    } finally {
      await store.clear()
    }
  })

  test('an older earlier-session backup is kept when a newer one of the same file is offered', async () => {
    const store = createIdbRecoveryStore()
    await store.clear()
    try {
      const stats = { size: 512, lastModified: 1_700_000_001_000 }
      await store.write({
        id: 'older-backup',
        documentName: 'landing',
        figBytes: new Uint8Array([1]),
        source: browserFile('landing.fig', stats)
      })
      await Bun.sleep(5)
      await store.write({
        id: 'newer-backup',
        documentName: 'landing',
        figBytes: new Uint8Array([2]),
        source: browserFile('landing.fig', stats)
      })
      clearSessionBackupHandles()

      // Both match only by fingerprint, so neither is certainly this file's: the newer one is
      // offered and the older one stays for the person to answer, never deleted as stale.
      const reopened = browserFile('landing.fig', stats)
      expect((await takeFileBackup(reopened, { store }))?.id).toBe('newer-backup')
      expect((await store.list()).map((snapshot) => snapshot.id).sort()).toEqual([
        'newer-backup',
        'older-backup'
      ])
    } finally {
      await store.clear()
    }
  })
})
