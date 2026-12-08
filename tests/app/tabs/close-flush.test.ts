import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import { resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { createDeferred } from '@/app/runtime/deferred'
import { toast } from '@/app/shell/ui'
import {
  activeTab,
  closeTab,
  createHomeTab,
  createTab,
  getTabsSnapshot,
  switchTab
} from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

function recordingHandle(name: string) {
  const writes: Uint8Array[] = []
  const file = new File([], name, { lastModified: 1_000 })
  const handle = asDouble<FileSystemFileHandle>({
    kind: 'file',
    name,
    isSameEntry: async (other: FileSystemHandle) => other === handle,
    getFile: async () => file,
    createWritable: async () =>
      asDouble<FileSystemWritableFileStream>({
        write: async (data: Uint8Array) => {
          writes.push(new Uint8Array(data))
        },
        close: async () => undefined
      })
  })
  return { handle, writes }
}

beforeEach(async () => {
  setupTabGlobals()
  resetRecoveryStoreForTests(createMemoryRecoveryStore())
  vi.spyOn(layoutModule, 'computeAllLayouts').mockReturnValue(undefined)
  for (const tab of getTabsSnapshot()) {
    if (tab.kind === 'home') tab.store.markDocumentSaved()
    else await closeTab(tab.id, 'discard')
  }
  createHomeTab()
})

afterEach(async () => {
  for (const tab of getTabsSnapshot()) {
    if (tab.kind === 'home') tab.store.markDocumentSaved()
    else await closeTab(tab.id, 'discard')
  }
  vi.restoreAllMocks()
  resetRecoveryStoreForTests()
  clearTabGlobals()
})

describe('closeTab autosave flush and timeout (review fix #7 & #10)', () => {
  test('flushes pending autosave before prompting so a writable file closes cleanly', async () => {
    const { handle, writes } = recordingHandle('clean-close.fig')
    const tab = createTab()
    tab.store.setDocumentSource('clean-close.fig', 'fig', handle)
    tab.store.state.autosaveEnabled = true
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)

    await closeTab(tab.id)

    expect(writes).toHaveLength(1)
    expect(getTabsSnapshot().some((t) => t.id === tab.id)).toBe(false)
  })

  test('times out a hung flush on closeTab and shows a named recovery toast', async () => {
    const tab = createTab()
    tab.store.state.documentName = 'Hung Design'
    const never = createDeferred<undefined>()
    vi.spyOn(tab.store, 'flushAutosave').mockReturnValue(never.promise)
    const errorSpy = vi.spyOn(toast, 'error').mockImplementation(() => 0)

    await closeTab(tab.id, 'save', { flushTimeoutMs: 30 })

    expect(errorSpy).toHaveBeenCalledTimes(1)
    const message = String(errorSpy.mock.calls[0]?.[0] ?? '')
    expect(message).toContain('Hung Design')
    expect(message.toLowerCase()).toContain('recovery')
  })

  test('does not show the timeout toast on close when saveFailure was already set', async () => {
    const { handle } = recordingHandle('locked.fig')
    const tab = createTab()
    tab.store.setDocumentSource('locked.fig', 'fig', handle)
    tab.store.state.autosaveEnabled = true
    tab.store.state.saveFailure = { code: 'locked', error: 'Operation not permitted (os error 1)' }
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    const errorSpy = vi.spyOn(toast, 'error').mockImplementation(() => 0)

    await closeTab(tab.id, 'save')

    expect(errorSpy).not.toHaveBeenCalled()
  })

  test('a build/export failure during close keeps the tab open, focuses it, and shows saveFailure', async () => {
    const { handle } = recordingHandle('broken-export.fig')
    const failingTab = createTab()
    failingTab.store.setDocumentSource('broken-export.fig', 'fig', handle)
    failingTab.store.state.autosaveEnabled = false
    failingTab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    const otherTab = createTab()
    switchTab(otherTab.id)

    vi.spyOn(failingTab.store, 'saveFigFile').mockRejectedValue(new Error('Export exploded'))

    await expect(closeTab(failingTab.id, 'save')).rejects.toThrow('Export exploded')
    expect(getTabsSnapshot().some((t) => t.id === failingTab.id)).toBe(true)
    expect(activeTab.value?.id).toBe(failingTab.id)
    expect(failingTab.store.state.saveFailure?.error).toBe('Export exploded')
  })
})
