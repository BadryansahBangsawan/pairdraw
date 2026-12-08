import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import { resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import {
  clearSaveFailure,
  describeSaveFailure,
  DocumentWriteError,
  reportSaveFailure,
  type SaveFailureCode
} from '@/app/document/save-failure'
import { notificationMessages } from '@/app/i18n/notifications'
import { createHomeTab, createTab } from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

function controllableHandle(name: string, failWith: () => Error | null) {
  let attempts = 0
  const writes: Uint8Array[] = []
  const file = new File([], name, { lastModified: 1_000 })
  const handle = asDouble<FileSystemFileHandle>({
    kind: 'file',
    name,
    isSameEntry: async (other: FileSystemHandle) => other === handle,
    getFile: async () => file,
    createWritable: async () => {
      attempts++
      const error = failWith()
      if (error) throw error
      return asDouble<FileSystemWritableFileStream>({
        write: async (data: Uint8Array) => {
          writes.push(new Uint8Array(data))
        },
        close: async () => undefined
      })
    }
  })
  return {
    handle,
    writes,
    get attempts() {
      return attempts
    }
  }
}

beforeEach(() => {
  setupTabGlobals()
  resetRecoveryStoreForTests(createMemoryRecoveryStore())
  vi.spyOn(layoutModule, 'computeAllLayouts').mockReturnValue(undefined)
  createHomeTab()
})

afterEach(() => {
  vi.restoreAllMocks()
  resetRecoveryStoreForTests()
  clearTabGlobals()
})

describe('save failure messages and autosave pause (A4)', () => {
  const cases: {
    code: SaveFailureCode
    raw: string
    expectedFragment: string
  }[] = [
    {
      code: 'locked',
      raw: 'Operation not permitted (os error 1)',
      expectedFragment: 'locked'
    },
    {
      code: 'read_only',
      raw: 'The document is read-only, so it was left unchanged.',
      expectedFragment: 'read-only'
    },
    {
      code: 'disk_full',
      raw: 'No space left on device (os error 28)',
      expectedFragment: 'disk is full'
    },
    {
      code: 'volume_missing',
      raw: 'No such file or directory (os error 2)',
      expectedFragment: 'no longer available'
    },
    {
      code: 'permission_denied',
      raw: 'Permission denied (os error 13)',
      expectedFragment: 'permission'
    }
  ]

  for (const { code, raw, expectedFragment } of cases) {
    test(`describes ${code} in plain language and keeps raw OS text as detail only`, () => {
      const state: { saveFailure: ReturnType<typeof reportSaveFailure> | null } = {
        saveFailure: null
      }
      const recorded = reportSaveFailure(state, { code, message: raw })

      expect(state.saveFailure).toEqual({ code, error: raw })
      const described = describeSaveFailure(notificationMessages.get(), 'Poster', recorded)
      expect(described.heading.toLowerCase()).toContain(expectedFragment)
      expect(described.heading).toContain('Poster')
      expect(described.heading).not.toContain('os error')
      expect(described.detail).toBe(raw)
    })
  }

  test('manual save failure records structured saveFailure and keeps the document dirty', async () => {
    const target = controllableHandle(
      'locked.fig',
      () => new DocumentWriteError('locked', 'Operation not permitted (os error 1)')
    )
    const tab = createTab()
    tab.store.setDocumentSource('locked.fig', 'fig', target.handle)
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)

    await expect(tab.store.saveFigFile()).rejects.toThrow('Operation not permitted (os error 1)')

    expect(tab.store.state.saveFailure).toEqual({
      code: 'locked',
      error: 'Operation not permitted (os error 1)'
    })
    expect(tab.store.hasUnsavedChanges()).toBe(true)
  })

  test('autosave shows the error once, pauses on later edits, and resumes after a successful save', async () => {
    let failing = true
    const target = controllableHandle('locked.fig', () =>
      failing ? new DocumentWriteError('locked', 'Operation not permitted (os error 1)') : null
    )
    const tab = createTab()
    tab.store.setDocumentSource('locked.fig', 'fig', target.handle)
    tab.store.state.autosaveEnabled = true

    // First edit triggers one failed autosave.
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await tab.store.flushAutosave()
    expect(target.attempts).toBe(1)
    expect(tab.store.state.saveFailure?.code).toBe('locked')

    // Subsequent edits while saveFailure is set must not retry autosave or re-trigger writes.
    tab.store.createShape('RECTANGLE', 20, 20, 10, 10)
    await tab.store.flushAutosave()
    expect(target.attempts).toBe(1)
    expect(target.writes).toHaveLength(0)

    // Once the user saves successfully (e.g. Save As or after unlocking), autosave resumes.
    failing = false
    await tab.store.saveFigFile()
    expect(tab.store.state.saveFailure).toBeNull()
    expect(target.writes).toHaveLength(1)

    tab.store.createShape('RECTANGLE', 40, 40, 10, 10)
    await tab.store.flushAutosave()
    expect(target.writes).toHaveLength(2)
    expect(tab.store.hasUnsavedChanges()).toBe(false)
    clearSaveFailure(tab.store.state)
  })
})
