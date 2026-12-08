import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as figFormat from '@pairdraw/core/io/formats/fig'
import * as layoutModule from '@pairdraw/core/layout'

import { resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { createDeferred } from '@/app/runtime/deferred'
import { createHomeTab, createTab } from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

/** A writable file handle that records each written buffer in order. */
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

describe('per-document export gate', () => {
  test('a Save requested during an in-flight autosave waits for autosave and writes the newest version', async () => {
    const firstBuild = createDeferred<undefined>()
    const firstStarted = createDeferred<undefined>()
    let inFlight = 0
    let maxInFlight = 0
    let buildNumber = 0
    const events: string[] = []

    vi.spyOn(figFormat, 'exportFigFile').mockImplementation(async (graph) => {
      const index = ++buildNumber
      inFlight++
      maxInFlight = Math.max(maxInFlight, inFlight)
      events.push(`build:start:${index}`)
      const layerCount = graph.nodes.size
      if (index === 1) {
        firstStarted.resolve(undefined)
        await firstBuild.promise
      }
      events.push(`build:end:${index}`)
      inFlight--
      return new Uint8Array([index, layerCount])
    })

    const { handle, writes } = recordingHandle('large.fig')
    const tab = createTab()
    tab.store.setDocumentSource('large.fig', 'fig', handle)
    tab.store.state.autosaveEnabled = true

    // Edit 1 starts autosave build #1.
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    const autosaveDone = tab.store.flushAutosave()
    await firstStarted.promise

    // Edit 2 arrives while autosave build #1 is still running, followed by an explicit Save and recovery.
    tab.store.createShape('RECTANGLE', 20, 20, 10, 10)
    const expectedNewestLayerCount = tab.store.graph.nodes.size
    const saveDone = tab.store.saveFigFile()
    const recoveryDone = tab.store.persistRecoveryNow()

    // Give queued microtasks/timers a turn; neither Save nor recovery may overlap build #1.
    await new Promise((resolve) => {
      setTimeout(resolve, 20)
    })
    expect(maxInFlight).toBe(1)
    expect(events).toEqual(['build:start:1'])

    // Release build #1; Save must start its build only after build #1 finishes.
    firstBuild.resolve(undefined)
    await Promise.all([autosaveDone, saveDone, recoveryDone])

    expect(maxInFlight).toBe(1)
    // The Save keeps a recovery copy (build #2, which also answers the queued recovery request)
    // before it builds what it writes (build #3); every build waits for the one before it.
    expect(buildNumber).toBe(3)
    expect(events.indexOf('build:end:1')).toBeLessThan(events.indexOf('build:start:2'))
    expect(events.indexOf('build:end:2')).toBeLessThan(events.indexOf('build:start:3'))
    expect(writes.at(-1)?.[1]).toBe(expectedNewestLayerCount)
    expect(tab.store.hasUnsavedChanges()).toBe(false)
  })

  test('a failed export still lets the next Save run through the gate', async () => {
    let calls = 0
    vi.spyOn(figFormat, 'exportFigFile').mockImplementation(async () => {
      calls++
      if (calls === 1) throw new Error('export failed')
      return new Uint8Array([calls])
    })

    const { handle, writes } = recordingHandle('retry.fig')
    const tab = createTab()
    tab.store.setDocumentSource('retry.fig', 'fig', handle)
    tab.store.state.autosaveEnabled = true

    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await tab.store.flushAutosave()
    expect(tab.store.hasUnsavedChanges()).toBe(true)

    const saved = await tab.store.saveFigFile()
    expect(saved).toBe(true)
    // Build #2 is the recovery copy the Save keeps first; the file gets the Save's own build #3.
    expect(writes).toEqual([new Uint8Array([3])])
    expect(tab.store.hasUnsavedChanges()).toBe(false)
  })
})
