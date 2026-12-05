import { describe, expect, test } from 'bun:test'

import type { DocumentSourceIdentity } from '@/app/document/io/types'
import { removeFileBackups, takeFileBackup } from '@/app/document/recovery/backups'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'

import { asDouble } from '#tests/helpers/doubles'

/** A browser file: the File System Access API gives a handle, never a path. */
function browserFile(name: string): DocumentSourceIdentity {
  return { handle: asDouble<FileSystemFileHandle>({ kind: 'file', name }), path: null }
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
})
