import 'fake-indexeddb/auto'
import { describe, expect, test } from 'bun:test'

import type { DocumentSourceIdentity } from '@/app/document/io/types'
import { createIdbRecoveryStore } from '@/app/document/recovery/idb'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { recoverySnapshotMeta, sessionBackupHandle } from '@/app/document/recovery/meta'
import type { StoredSourceIdentity } from '@/app/document/recovery/types'
import { storedIdentityMatchesFile } from '@/app/tabs/open/identity'

import { asDouble } from '#tests/helpers/doubles'

describe('storedIdentityMatchesFile', () => {
  const pathStored: StoredSourceIdentity = { handleName: null, path: '/designs/landing.fig' }
  const nameStored: StoredSourceIdentity = { handleName: 'landing.fig', path: null }

  test('matches the same path and rejects a different one', () => {
    const same: DocumentSourceIdentity = { handle: null, path: '/designs/landing.fig' }
    const different: DocumentSourceIdentity = { handle: null, path: '/designs/other.fig' }
    expect(storedIdentityMatchesFile(pathStored, same)).toBe(true)
    expect(storedIdentityMatchesFile(pathStored, different)).toBe(false)
  })

  test('matches the same handle name and rejects a different one', () => {
    const same = asDouble<FileSystemFileHandle>({ kind: 'file', name: 'landing.fig' })
    const different = asDouble<FileSystemFileHandle>({ kind: 'file', name: 'other.fig' })
    expect(storedIdentityMatchesFile(nameStored, { handle: same, path: null })).toBe(true)
    expect(storedIdentityMatchesFile(nameStored, { handle: different, path: null })).toBe(false)
  })

  test('matches nothing when a path and a handle are both missing', () => {
    const neither = asDouble<FileSystemHandle>({ kind: 'file', name: 'something' })
    expect(
      storedIdentityMatchesFile({ handleName: null, path: null }, { handle: null, path: null })
    ).toBe(false)
    expect(
      storedIdentityMatchesFile(nameStored, {
        handle: asDouble<FileSystemFileHandle>({ kind: 'file', name: 'x.fig' }),
        path: null
      })
    ).toBe(false)
    expect(
      storedIdentityMatchesFile(pathStored, {
        handle: asDouble<FileSystemFileHandle>({ kind: 'file', name: 'landing.fig' }),
        path: null
      })
    ).toBe(false)
    expect(neither.name).toBe('something')
  })

  test('a stored source with a path does not match a live handle with no path', () => {
    const withHandle: DocumentSourceIdentity = {
      handle: asDouble<FileSystemFileHandle>({ kind: 'file', name: '/designs/landing.fig' }),
      path: null
    }
    expect(storedIdentityMatchesFile(pathStored, withHandle)).toBe(false)
  })
})

describe('recoverySnapshotMeta', () => {
  test('a live handle stores only its name and path, never the handle', () => {
    const handle = asDouble<FileSystemFileHandle>({ kind: 'file', name: 'landing.fig' })
    const meta = recoverySnapshotMeta({
      id: 'backup-1',
      documentName: 'Landing',
      figBytes: new Uint8Array([1, 2, 3]),
      source: { handle, path: null }
    })
    expect(meta.source).toEqual({ handleName: 'landing.fig', path: null })
    expect('handle' in (meta.source ?? {})).toBe(false)
  })

  test('a stored source stays as it was', () => {
    const meta = recoverySnapshotMeta({
      id: 'backup-2',
      documentName: 'Landing',
      figBytes: new Uint8Array([1]),
      source: { handleName: 'landing.fig', path: null }
    })
    expect(meta.source).toEqual({ handleName: 'landing.fig', path: null })
  })
})

describe('sessionBackupHandle pruning', () => {
  test('memory store remove and clear prune session handles', async () => {
    const store = createMemoryRecoveryStore()
    const otherStore = createMemoryRecoveryStore()
    const first = asDouble<FileSystemFileHandle>({ kind: 'file', name: 'first.fig' })
    const second = asDouble<FileSystemFileHandle>({ kind: 'file', name: 'second.fig' })
    const other = asDouble<FileSystemFileHandle>({ kind: 'file', name: 'other.fig' })

    await store.write({
      id: 'mem-remove',
      documentName: 'First',
      figBytes: new Uint8Array([1]),
      source: { handle: first, path: null }
    })
    await store.write({
      id: 'mem-clear',
      documentName: 'Second',
      figBytes: new Uint8Array([2]),
      source: { handle: second, path: null }
    })
    await otherStore.write({
      id: 'mem-other',
      documentName: 'Other',
      figBytes: new Uint8Array([3]),
      source: { handle: other, path: null }
    })

    expect(sessionBackupHandle('mem-remove')).toBe(first)
    await store.remove('mem-remove')
    expect(sessionBackupHandle('mem-remove')).toBeNull()

    expect(sessionBackupHandle('mem-clear')).toBe(second)
    await store.clear()
    expect(sessionBackupHandle('mem-clear')).toBeNull()
    expect(sessionBackupHandle('mem-other')).toBe(other)

    await otherStore.clear()
    expect(sessionBackupHandle('mem-other')).toBeNull()
  })

  test('IndexedDB store remove and clear prune session handles', async () => {
    const store = createIdbRecoveryStore()
    const first = asDouble<FileSystemFileHandle>({ kind: 'file', name: 'first.fig' })
    const second = asDouble<FileSystemFileHandle>({ kind: 'file', name: 'second.fig' })

    await store.write({
      id: 'idb-remove',
      documentName: 'First',
      figBytes: new Uint8Array([1]),
      source: { handle: first, path: null }
    })
    await store.write({
      id: 'idb-clear',
      documentName: 'Second',
      figBytes: new Uint8Array([2]),
      source: { handle: second, path: null }
    })

    expect(sessionBackupHandle('idb-remove')).toBe(first)
    await store.remove('idb-remove')
    expect(sessionBackupHandle('idb-remove')).toBeNull()

    expect(sessionBackupHandle('idb-clear')).toBe(second)
    await store.clear()
    expect(sessionBackupHandle('idb-clear')).toBeNull()
  })
})
