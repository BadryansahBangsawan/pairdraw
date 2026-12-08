import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import { reactive } from 'vue'

import { createDefaultEditorState, createEditor } from '@pairdraw/core'

import {
  createDocumentSourceActions,
  createDocumentSourceState
} from '@/app/document/io/source/actions'
import { getRecoveryStore, resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import type { SaveFailure } from '@/app/document/save-failure'
import { recentDocuments } from '@/app/recent-files'

import { clearTauriMocks, mockTauriIPC } from '#tests/helpers/tauri/mocks'

function noSaveFailure(): SaveFailure | null {
  return null
}

function createDesktopDocument(startWatchingFile: () => Promise<void>) {
  const editor = createEditor()
  const state = reactive({
    ...createDefaultEditorState('page'),
    documentName: 'Document',
    autosaveEnabled: false,
    saveFailure: noSaveFailure()
  })
  const source = createDocumentSourceState()
  const actions = createDocumentSourceActions({
    editor,
    state,
    ...source,
    stopWatchingFile: vi.fn(),
    startWatchingFile,
    getRenderer: () => null
  })
  source.setFilePath('/tmp/document.fig')
  return { actions, state }
}

let beforeRecent: typeof recentDocuments.value

beforeEach(() => {
  // The recent list outlives a test; each one starts from none and leaves it as it found it.
  beforeRecent = recentDocuments.value
  recentDocuments.value = []
})

afterEach(async () => {
  recentDocuments.value = beforeRecent
  await clearTauriMocks()
  resetRecoveryStoreForTests()
  vi.restoreAllMocks()
})

describe('saving a desktop document', () => {
  test('starts the file watch again after the file is replaced', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    await mockTauriIPC((cmd) => {
      expect(cmd).toBe('write_document_file')
      return null
    })
    const startWatchingFile = vi.fn(async () => undefined)
    const { actions, state } = createDesktopDocument(startWatchingFile)
    state.saveFailure = { error: 'disk full' }

    actions.markDocumentChanged()
    expect(await actions.saveFigFile()).toBe(true)

    expect(state.saveFailure).toBeNull()
    expect(actions.hasUnsavedChanges()).toBe(false)
    expect(startWatchingFile).toHaveBeenCalledTimes(1)
  })

  test('lists the file it saved, so Home and Open Recent learn about it', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    await mockTauriIPC(() => null)
    const { actions } = createDesktopDocument(async () => undefined)

    actions.markDocumentChanged()
    expect(await actions.saveFigFile()).toBe(true)

    expect(recentDocuments.value.map((document) => document.name)).toEqual(['document.fig'])
  })

  test('keeps the unsaved document and its recovery copy when the write fails', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    await mockTauriIPC(() => {
      throw new Error('disk full')
    })
    const startWatchingFile = vi.fn(async () => undefined)
    const { actions, state } = createDesktopDocument(startWatchingFile)
    state.saveFailure = { error: 'disk full' }

    actions.markDocumentChanged()
    await actions.persistRecoveryNow()
    const recoveryId = actions.getRecoveryId()
    expect(await getRecoveryStore().read(recoveryId)).not.toBeNull()

    await expect(actions.saveFigFile()).rejects.toThrow('disk full')
    expect(state.saveFailure).toEqual({ error: 'disk full' })
    expect(actions.hasUnsavedChanges()).toBe(true)
    expect(await getRecoveryStore().read(recoveryId)).not.toBeNull()
    expect(startWatchingFile).not.toHaveBeenCalled()
  })
})

describe('saving a Pencil.dev document in place', () => {
  test('writes Pencil.dev bytes, not a Figma archive', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    const writes: Uint8Array[] = []
    await mockTauriIPC((cmd, args) => {
      expect(cmd).toBe('write_document_file')
      writes.push(
        args instanceof Uint8Array
          ? args
          : new Uint8Array(Array.isArray(args) ? (args as number[]) : [])
      )
      return null
    })
    const { actions } = createDesktopDocument(async () => undefined)
    actions.setDocumentSource('Notes', 'pen', undefined, '/tmp/notes.pen')
    actions.markDocumentChanged()

    expect(await actions.saveFigFile()).toBe(true)
    const text = new TextDecoder().decode(writes[0])
    expect(text.trimStart().startsWith('{')).toBe(true)
    expect(text).not.toContain('fig-kiwi')
  })
})

describe('saving a desktop document to a chosen path', () => {
  test('follows a .pen target so another tool changing it is not silent', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    await mockTauriIPC(() => null)
    const startWatchingFile = vi.fn(async () => undefined)
    const { actions } = createDesktopDocument(startWatchingFile)
    actions.markDocumentChanged()

    expect(await actions.saveFigFileToPath('/tmp/card.pen')).toBe(true)
    expect(startWatchingFile).toHaveBeenCalledTimes(1)
  })

  test('a failed save keeps following the file it had', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    await mockTauriIPC(() => {
      throw new Error('disk full')
    })
    const startWatchingFile = vi.fn(async () => undefined)
    const { actions } = createDesktopDocument(startWatchingFile)
    actions.markDocumentChanged()

    await expect(actions.saveFigFileToPath('/tmp/card.pen')).rejects.toThrow('disk full')
    expect(startWatchingFile).toHaveBeenCalledTimes(1)
  })
})

describe('saving with recovery', () => {
  test('keeps the recovery copy of the changes before it writes the file', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    const { actions } = createDesktopDocument(async () => undefined)
    const recoveryId = actions.getRecoveryId()
    let backupAtWrite: unknown = 'not written'
    await mockTauriIPC(async (cmd) => {
      if (cmd === 'write_document_file') backupAtWrite = await getRecoveryStore().read(recoveryId)
      return null
    })

    actions.markDocumentChanged()
    expect(await actions.saveFigFile()).toBe(true)

    // The page can die in the save's own export; the changes it never wrote must already be kept.
    expect(backupAtWrite).not.toBeNull()
    expect(backupAtWrite).not.toBe('not written')
  })

  test('still writes the file when keeping the recovery copy fails', async () => {
    const store = createMemoryRecoveryStore()
    resetRecoveryStoreForTests({
      ...store,
      write: async () => {
        throw new Error('quota exceeded')
      }
    })
    await mockTauriIPC(() => null)
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined)
    const { actions } = createDesktopDocument(async () => undefined)

    actions.markDocumentChanged()
    expect(await actions.saveFigFile()).toBe(true)

    expect(warn).toHaveBeenCalledWith(
      '[Recovery] Keeping a copy before saving failed:',
      expect.any(Error)
    )
    expect(actions.hasUnsavedChanges()).toBe(false)
    warn.mockRestore()
  })
})
