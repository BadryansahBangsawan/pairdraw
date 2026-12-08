import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import { getRecoveryStore, resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { closeTab, createHomeTab, createTab } from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

function writableHandle(name: string) {
  const file = new File([], name, { lastModified: 1_000 })
  const handle = asDouble<FileSystemFileHandle>({
    kind: 'file',
    name,
    isSameEntry: async (other: FileSystemHandle) => other === handle,
    getFile: async () => file,
    createWritable: async () =>
      asDouble<FileSystemWritableFileStream>({
        write: async () => undefined,
        close: async () => undefined
      })
  })
  return handle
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

describe('persistRecoveryNow with pending autosave edit (review fix #3)', () => {
  test('closing with discard + keepCopies within 3 s of an edit keeps a recovery copy', async () => {
    const tab = createTab()
    tab.store.setDocumentSource('landing.fig', 'fig', writableHandle('landing.fig'))
    tab.store.state.autosaveEnabled = true
    const recoveryId = tab.store.getRecoveryId()

    tab.store.createShape('RECTANGLE', 0, 0, 20, 20)
    // MCP close_file discard with keepCopies before autosave's 3 s debounce fires.
    await closeTab(tab.id, 'discard', { keepCopies: true })

    const copy = await getRecoveryStore().read(recoveryId)
    expect(copy).not.toBeNull()
  })
})
