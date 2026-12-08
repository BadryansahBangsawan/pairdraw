import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import * as saveTargets from '@/app/document/io/save/targets'
import { resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { createHomeTab, createTab } from '@/app/tabs'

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

describe('autosave and save format safety (review fix #1)', () => {
  test('opening a .drawio file turns autosave off and never writes to the .drawio handle', async () => {
    const { handle, writes } = recordingHandle('architecture.drawio')
    const tab = createTab()
    tab.store.setDocumentSource('architecture.drawio', 'drawio', handle, '/tmp/architecture.drawio')

    expect(tab.store.state.autosaveEnabled).toBe(false)
    expect(tab.store.hasWritableSource()).toBe(false)

    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await tab.store.flushAutosave()

    expect(writes).toHaveLength(0)
    expect(tab.store.hasUnsavedChanges()).toBe(true)
  })

  test('manual Save on an opened .drawio asks for a new .fig/.pen name instead of overwriting it', async () => {
    const { handle, writes } = recordingHandle('architecture.drawio')
    const picker = vi.spyOn(saveTargets, 'chooseBrowserFigSaveHandle').mockResolvedValue(null)
    const promptSpy = vi.spyOn(globalThis, 'prompt').mockReturnValue(null)
    const tab = createTab()
    tab.store.setDocumentSource('architecture.drawio', 'drawio', handle)
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)

    const saved = await tab.store.saveFigFile()

    expect(saved).toBe(false)
    expect(picker.mock.calls.length + promptSpy.mock.calls.length).toBeGreaterThan(0)
    expect(writes).toHaveLength(0)
  })

  test('.fig and .pen files still autosave in place', async () => {
    const fig = recordingHandle('design.fig')
    const figTab = createTab()
    figTab.store.setDocumentSource('design.fig', 'fig', fig.handle)
    figTab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await figTab.store.flushAutosave()
    expect(fig.writes).toHaveLength(1)
    expect(figTab.store.hasUnsavedChanges()).toBe(false)

    const pen = recordingHandle('design.pen')
    const penTab = createTab()
    penTab.store.setDocumentSource('design.pen', 'pen', pen.handle)
    penTab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await penTab.store.flushAutosave()
    expect(pen.writes).toHaveLength(1)
    expect(penTab.store.hasUnsavedChanges()).toBe(false)
  })
})
