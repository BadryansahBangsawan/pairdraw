import { afterEach, describe, expect, test, vi } from 'bun:test'

import { reactive } from 'vue'

import { createDefaultEditorState, createEditor } from '@pairdraw/core'

import * as browserIO from '@/app/document/io/browser'
import * as saveTargets from '@/app/document/io/save/targets'
import {
  createDocumentSourceActions,
  createDocumentSourceState
} from '@/app/document/io/source/actions'
import { getRecoveryStore, resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'

import { asDouble } from '#tests/helpers/doubles'

function createDownloadOnlyDocument() {
  const stopWatchingFile = vi.fn()
  const startWatchingFile = vi.fn(async () => undefined)
  const editor = createEditor()
  const state = reactive({
    ...createDefaultEditorState('page'),
    documentName: 'Untitled',
    autosaveEnabled: false,
    saveFailure: null
  })
  const source = createDocumentSourceState()
  let savedVersion = 0
  const actions = createDocumentSourceActions({
    editor,
    state,
    ...source,
    stopWatchingFile,
    startWatchingFile,
    getSavedVersion: () => savedVersion,
    setSavedVersion: (version) => {
      savedVersion = version
    },
    setLastWriteTime: vi.fn(),
    getRenderer: () => null
  })
  return { actions, source, stopWatchingFile, startWatchingFile }
}

afterEach(() => {
  vi.restoreAllMocks()
  resetRecoveryStoreForTests()
})

describe('saving by download', () => {
  test('keeps the recovery copy, since the page cannot tell the download was kept', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    // A browser without the File System Access API asks for a name and downloads the file.
    vi.spyOn(saveTargets, 'chooseBrowserFigSaveHandle').mockResolvedValue(null)
    const download = vi.spyOn(browserIO, 'downloadBlob').mockReturnValue(undefined)
    vi.spyOn(globalThis, 'prompt').mockReturnValue('Design.fig')
    const { actions, source } = createDownloadOnlyDocument()

    actions.markDocumentChanged()
    await actions.persistRecoveryNow()
    const recoveryId = actions.getRecoveryId()
    expect(await getRecoveryStore().read(recoveryId)).not.toBeNull()

    expect(await actions.saveFigFileAs()).toBe(true)
    expect(download).toHaveBeenCalledTimes(1)
    expect(source.getDownloadName()).toBe('Design.fig')
    // The person may have cancelled the browser's prompt: the work stays recoverable.
    expect(await getRecoveryStore().read(recoveryId)).not.toBeNull()

    expect(await actions.saveFigFile()).toBe(true)
    expect(download).toHaveBeenCalledTimes(2)
    expect(await getRecoveryStore().read(recoveryId)).not.toBeNull()
  })
})

describe('saving as Pencil.dev by download', () => {
  test('honours the .pen name and writes Pencil.dev bytes', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    vi.spyOn(saveTargets, 'chooseBrowserFigSaveHandle').mockResolvedValue(null)
    const download = vi.spyOn(browserIO, 'downloadBlob').mockReturnValue(undefined)
    vi.spyOn(globalThis, 'prompt').mockReturnValue('Notes.pen')
    const { actions } = createDownloadOnlyDocument()

    actions.markDocumentChanged()
    expect(await actions.saveFigFileAs()).toBe(true)
    const [data, name] = download.mock.calls[0] ?? []
    expect(name).toBe('Notes.pen')
    const bytes = data as Uint8Array
    expect(new TextDecoder().decode(bytes).trimStart().startsWith('{')).toBe(true)
  })
})

describe('watching a Pencil.dev document', () => {
  test('follows a .pen source, so another tool changing it is not silent', () => {
    const { actions, startWatchingFile } = createDownloadOnlyDocument()
    const handle = asDouble<FileSystemFileHandle>({
      kind: 'file',
      name: 'Notes.pen',
      isSameEntry: async () => false,
      getFile: async () => new File([], 'Notes.pen'),
      createWritable: async () => ({ write: async () => undefined, close: async () => undefined })
    })
    actions.setDocumentSource('Notes', 'pen', handle, undefined)
    expect(startWatchingFile).toHaveBeenCalled()
  })
})

describe('saving a Figma document as Pencil.dev', () => {
  test('stops watching the Figma file it no longer saves to', async () => {
    resetRecoveryStoreForTests(createMemoryRecoveryStore())
    const handle = asDouble<FileSystemFileHandle>({
      kind: 'file',
      name: 'Drawing.pen',
      isSameEntry: async () => false,
      getFile: async () => new File([], 'Drawing.pen'),
      createWritable: async () => ({ write: async () => undefined, close: async () => undefined })
    })
    vi.spyOn(saveTargets, 'chooseBrowserFigSaveHandle').mockResolvedValue(handle)
    const { actions, startWatchingFile } = createDownloadOnlyDocument()
    actions.setDocumentSource('Drawing', 'fig', handle, undefined)
    actions.markDocumentChanged()
    const startsWatchingBefore = startWatchingFile.mock.calls.length

    expect(await actions.saveFigFileAs()).toBe(true)
    // The .pen target is watched too now; starting replaces the old follow.
    expect(startWatchingFile.mock.calls.length).toBeGreaterThan(startsWatchingBefore)
  })
})
