import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as figFormat from '@pairdraw/core/io/formats/fig'
import * as layoutModule from '@pairdraw/core/layout'

import { resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { createDeferred } from '@/app/runtime/deferred'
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

describe('autosave revision capture (review fix #4)', () => {
  test('an edit made during an in-flight autosave leaves the document dirty and is written next', async () => {
    const firstBuild = createDeferred<undefined>()
    const firstStarted = createDeferred<undefined>()
    let buildCalls = 0

    vi.spyOn(figFormat, 'exportFigFile').mockImplementation(async (graph) => {
      buildCalls++
      const layerCount = graph.nodes.size
      if (buildCalls === 1) {
        firstStarted.resolve(undefined)
        await firstBuild.promise
      }
      return new Uint8Array([buildCalls, layerCount])
    })

    const { handle, writes } = recordingHandle('inflight.fig')
    const tab = createTab()
    tab.store.setDocumentSource('inflight.fig', 'fig', handle)
    tab.store.state.autosaveEnabled = true

    // Edit 1 starts autosave #1.
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    const firstSave = tab.store.flushAutosave()
    await firstStarted.promise

    // Edit 2 arrives while autosave #1 is still building its bytes (which lack edit 2).
    tab.store.createShape('RECTANGLE', 20, 20, 10, 10)
    const expectedLayerCount = tab.store.graph.nodes.size

    firstBuild.resolve(undefined)
    await firstSave

    // The document must still be dirty because edit 2 was not in build #1's bytes.
    expect(tab.store.hasUnsavedChanges()).toBe(true)

    // The next autosave writes edit 2 and clears the dirty flag.
    await tab.store.flushAutosave()
    expect(writes).toHaveLength(2)
    expect(writes[1]?.[1]).toBe(expectedLayerCount)
    expect(tab.store.hasUnsavedChanges()).toBe(false)
  })
})
