import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import { confirmAllDocuments } from '@/app/document/close/all'
import { closePrompt } from '@/app/document/close/prompt'
import { resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { closeTab, createHomeTab, createTab, getTabsSnapshot, prepareForClose } from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

function fakeDoc(name: string, dirty: boolean) {
  let unsaved = dirty
  const persisted: string[] = []
  const discarded: string[] = []
  return {
    state: { documentName: name },
    hasUnsavedChanges: () => unsaved,
    saveFigFile: async () => {
      unsaved = false
      return true
    },
    persistRecoveryNow: async () => {
      persisted.push(name)
    },
    discardRecovery: async () => {
      discarded.push(name)
    },
    persisted,
    discarded
  }
}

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

describe('confirmAllDocuments (B4 multi-document quit alert)', () => {
  test('one dirty document asks per-document without the multi-document alert', async () => {
    const clean = fakeDoc('clean', false)
    const dirty = fakeDoc('one', true)
    const confirmed: string[] = []
    const reviewed: number[] = []

    const agreed = await confirmAllDocuments(
      () => [clean, dirty],
      async (_doc, name) => {
        confirmed.push(name)
        return 'discard'
      },
      async (count) => {
        reviewed.push(count)
        return 'review'
      }
    )

    expect(agreed).toBe(true)
    expect(reviewed).toEqual([])
    expect(confirmed).toEqual(['one'])
    expect(dirty.discarded).toEqual(['one'])
    expect(clean.persisted).toEqual(['clean'])
  })

  test('two or more dirty documents show one alert: Discard Changes quits without per-document prompts', async () => {
    const a = fakeDoc('a', true)
    const b = fakeDoc('b', true)
    const confirmed: string[] = []
    const reviewed: number[] = []

    const agreed = await confirmAllDocuments(
      () => [a, b],
      async (_doc, name) => {
        confirmed.push(name)
        return 'saved'
      },
      async (count) => {
        reviewed.push(count)
        return 'discard'
      }
    )

    expect(agreed).toBe(true)
    expect(reviewed).toEqual([2])
    expect(confirmed).toEqual([])
    expect(a.discarded).toEqual(['a'])
    expect(b.discarded).toEqual(['b'])
  })

  test('two or more dirty documents: Cancel keeps everything without per-document prompts', async () => {
    const a = fakeDoc('a', true)
    const b = fakeDoc('b', true)
    const confirmed: string[] = []

    const agreed = await confirmAllDocuments(
      () => [a, b],
      async (_doc, name) => {
        confirmed.push(name)
        return 'discard'
      },
      async () => 'cancel'
    )

    expect(agreed).toBe(false)
    expect(confirmed).toEqual([])
    expect(a.discarded).toEqual([])
    expect(b.discarded).toEqual([])
  })

  test('two or more dirty documents: Review Changes runs per-document prompts in order', async () => {
    const a = fakeDoc('a', true)
    const b = fakeDoc('b', true)
    const confirmed: string[] = []

    const agreed = await confirmAllDocuments(
      () => [a, b],
      async (_doc, name) => {
        confirmed.push(name)
        return name === 'b' ? 'cancel' : 'discard'
      },
      async () => 'review'
    )

    expect(agreed).toBe(false)
    expect(confirmed).toEqual(['a', 'b'])
    expect(a.discarded).toEqual([])
  })
})

describe('prepareForClose with autosave-covered documents', () => {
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
    for (const tab of getTabsSnapshot()) await closeTab(tab.id, 'discard')
    vi.restoreAllMocks()
    resetRecoveryStoreForTests()
    clearTabGlobals()
  })

  test('flushes autosave-covered files so they do not count as dirty on quit', async () => {
    const tabA = createTab()
    tabA.store.setDocumentSource('a.fig', 'fig', writableHandle('a.fig'))
    tabA.store.state.autosaveEnabled = true
    tabA.store.createShape('RECTANGLE', 0, 0, 10, 10)

    const tabB = createTab()
    tabB.store.setDocumentSource('b.fig', 'fig', writableHandle('b.fig'))
    tabB.store.state.autosaveEnabled = true
    tabB.store.createShape('RECTANGLE', 20, 20, 10, 10)

    const agreed = await prepareForClose()

    expect(agreed).toBe(true)
    expect(closePrompt.value).toBeNull()
    expect(tabA.store.hasUnsavedChanges()).toBe(false)
    expect(tabB.store.hasUnsavedChanges()).toBe(false)
  })
})
