import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import { getRecoveryStore, resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { createHomeTab, createTab } from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

/** A file handle whose write fails, as a file on a read-only or missing volume does. */
function unwritableHandle(name: string) {
  const file = new File([], name, { lastModified: 1_000 })
  const handle = asDouble<FileSystemFileHandle>({
    kind: 'file',
    name,
    isSameEntry: async (other: FileSystemHandle) => other === handle,
    getFile: async () => file,
    createWritable: async () => {
      throw new Error('The volume is read-only.')
    }
  })
  return handle
}

// The recovery write follows the real async export of the document, so this integration test
// waits on the store's own write rather than faking time.
async function until(check: () => Promise<boolean>, timeoutMs = 2_000): Promise<void> {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    if (await check()) return
    await new Promise((resolve) => {
      setTimeout(resolve, 10)
    })
  }
  throw new Error('Timed out waiting for the condition')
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

describe('a failed autosave', () => {
  test('leaves the document unsaved and keeps the edits in recovery', async () => {
    const tab = createTab()
    tab.store.setDocumentSource('landing.fig', 'fig', unwritableHandle('landing.fig'))
    tab.store.state.autosaveEnabled = true
    const recoveryId = tab.store.getRecoveryId()
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)

    await tab.store.flushAutosave()

    expect(tab.store.state.saveFailure).toEqual({ error: 'The volume is read-only.' })
    expect(tab.store.hasUnsavedChanges()).toBe(true)
    // Autosave covered the file while it was on; once its write failed, the copy takes over.
    await until(async () => (await getRecoveryStore().read(recoveryId)) !== null)
  })
})
