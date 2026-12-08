import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import * as saveTargets from '@/app/document/io/save/targets'
import { resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { appPreferences, updateFilesAutosave } from '@/app/settings/preferences/store'
import {
  closeTab,
  createHomeTab,
  createTab,
  getTabsSnapshot,
  setAutosaveForOpenDocuments
} from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

function writableHandle(name: string) {
  const handle = asDouble<FileSystemFileHandle>({
    kind: 'file',
    name,
    isSameEntry: async (other: FileSystemHandle) => other === handle,
    getFile: async () => new File([], name),
    createWritable: async () =>
      asDouble<FileSystemWritableFileStream>({
        write: async () => undefined,
        close: async () => undefined
      })
  })
  return handle
}

beforeEach(async () => {
  setupTabGlobals()
  resetRecoveryStoreForTests(createMemoryRecoveryStore())
  vi.spyOn(layoutModule, 'computeAllLayouts').mockReturnValue(undefined)
  updateFilesAutosave(true)
  for (const tab of getTabsSnapshot()) {
    if (tab.kind === 'home') tab.store.markDocumentSaved()
    else await closeTab(tab.id, 'discard')
  }
  createHomeTab()
})

afterEach(async () => {
  updateFilesAutosave(true)
  for (const tab of getTabsSnapshot()) {
    if (tab.kind === 'home') tab.store.markDocumentSaved()
    else await closeTab(tab.id, 'discard')
  }
  vi.restoreAllMocks()
  resetRecoveryStoreForTests()
  clearTabGlobals()
})

describe('global autosave toggle and defaults (review fix #8 & #10)', () => {
  test('new stores seed autosaveEnabled from the preference, and updateFilesAutosave writes the opt-out', () => {
    expect(appPreferences.value.files.autosave).toBe(true)
    const first = createTab()
    expect(first.store.state.autosaveEnabled).toBe(true)

    updateFilesAutosave(false)
    expect(appPreferences.value.files.autosave).toBe(false)
    const second = createTab()
    expect(second.store.state.autosaveEnabled).toBe(false)
  })

  test('turning autosave off and back on applies to every open local document including untitled', () => {
    const a = createTab()
    a.store.setDocumentSource('a.fig', 'fig', writableHandle('a.fig'))
    const b = createTab()
    b.store.setDocumentSource('b.pen', 'pen', writableHandle('b.pen'))
    const untitled = createTab()

    setAutosaveForOpenDocuments(false)
    expect(a.store.state.autosaveEnabled).toBe(false)
    expect(b.store.state.autosaveEnabled).toBe(false)
    expect(untitled.store.state.autosaveEnabled).toBe(false)

    setAutosaveForOpenDocuments(true)
    expect(a.store.state.autosaveEnabled).toBe(true)
    expect(b.store.state.autosaveEnabled).toBe(true)
    expect(untitled.store.state.autosaveEnabled).toBe(true)
  })

  test('saving an imported .drawio via Save As to .fig restores the autosave preference', async () => {
    updateFilesAutosave(true)
    const tab = createTab()
    tab.store.setDocumentSource('diagram.drawio', 'drawio', writableHandle('diagram.drawio'))
    expect(tab.store.state.autosaveEnabled).toBe(false)

    vi.spyOn(saveTargets, 'chooseBrowserFigSaveHandle').mockResolvedValue(
      writableHandle('diagram.fig')
    )
    const saved = await tab.store.saveFigFileAs()

    expect(saved).toBe(true)
    expect(tab.store.hasWritableSource()).toBe(true)
    expect(tab.store.state.autosaveEnabled).toBe(true)
  })
})
