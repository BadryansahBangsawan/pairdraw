import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import * as layoutModule from '@pairdraw/core/layout'

import { answerDiskChangePrompt, diskChangePrompt } from '@/app/document/io/watch/prompt'
import { resetRecoveryStoreForTests } from '@/app/document/recovery'
import { createMemoryRecoveryStore } from '@/app/document/recovery/memory'
import { closeTab, createHomeTab, createTab, getTabsSnapshot } from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'
import { mockTauriIPC } from '#tests/helpers/tauri/mocks'

async function waitFor(condition: () => boolean, timeoutMs = 1_000): Promise<void> {
  const deadline = Date.now() + timeoutMs
  while (!condition()) {
    if (Date.now() >= deadline) throw new Error('Timed out waiting for condition')
    await new Promise((resolve) => {
      setTimeout(resolve, 5)
    })
  }
}

function mutatingHandle(name: string, initialMtime: number, initialSize: number) {
  let lastModified = initialMtime
  let size = initialSize
  let failGetFile = false
  let getFileCalls = 0
  const writes: Uint8Array[] = []
  const handle = asDouble<FileSystemFileHandle>({
    kind: 'file',
    name,
    isSameEntry: async (other: FileSystemHandle) => other === handle,
    getFile: async () => {
      getFileCalls++
      if (failGetFile) throw new Error('Temporary stat failure')
      return asDouble<File>({
        name,
        lastModified,
        size
      })
    },
    createWritable: async () =>
      asDouble<FileSystemWritableFileStream>({
        write: async (data: Uint8Array) => {
          writes.push(new Uint8Array(data))
          size = data.byteLength
          lastModified += 100
        },
        close: async () => undefined
      })
  })
  return {
    handle,
    writes,
    get getFileCalls() {
      return getFileCalls
    },
    setFailGetFile(fail: boolean) {
      failGetFile = fail
    },
    simulateExternalChange(newMtime: number, newSize: number) {
      lastModified = newMtime
      size = newSize
    }
  }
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
  if (diskChangePrompt.value) answerDiskChangePrompt('ignore')
  for (const tab of getTabsSnapshot()) {
    if (tab.kind === 'home') tab.store.markDocumentSaved()
    else await closeTab(tab.id, 'discard')
  }
  vi.restoreAllMocks()
  resetRecoveryStoreForTests()
  clearTabGlobals()
})

describe('autosave disk-change blind-window guard (review fix #6 & #10)', () => {
  test('aborts autosave and raises the disk-change flow when mtime or size changed on disk', async () => {
    const file = mutatingHandle('shared.fig', 1_000, 500)
    const tab = createTab()
    tab.store.state.documentName = 'shared'
    tab.store.setDocumentSource('shared.fig', 'fig', file.handle)
    tab.store.state.autosaveEnabled = true
    await waitFor(() => file.getFileCalls >= 1)

    // Another app changes the file inside the watcher's blind window.
    file.simulateExternalChange(2_000, 650)

    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await tab.store.flushAutosave()

    expect(file.writes).toHaveLength(0)
    expect(tab.store.hasUnsavedChanges()).toBe(true)
    expect(diskChangePrompt.value?.documentName).toBe('shared')

    // While the disk-change prompt is pending, another autosave attempt stays paused.
    tab.store.createShape('RECTANGLE', 20, 20, 10, 10)
    await tab.store.flushAutosave()
    expect(file.writes).toHaveLength(0)
  })

  test('after choosing Keep mine, the next autosave writes once and does not re-prompt', async () => {
    const file = mutatingHandle('keep-mine.fig', 1_000, 500)
    const tab = createTab()
    tab.store.state.documentName = 'keep-mine'
    tab.store.setDocumentSource('keep-mine.fig', 'fig', file.handle)
    tab.store.state.autosaveEnabled = true
    await waitFor(() => file.getFileCalls >= 1)

    file.simulateExternalChange(2_000, 650)
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await tab.store.flushAutosave()
    expect(diskChangePrompt.value?.documentName).toBe('keep-mine')

    const callsBeforeKeep = file.getFileCalls
    // User chooses Keep mine ('ignore'): adopts the current disk fingerprint.
    answerDiskChangePrompt('ignore')
    await waitFor(() => diskChangePrompt.value === null && file.getFileCalls > callsBeforeKeep)

    // Next edit autosaves cleanly with no second disk-change prompt.
    tab.store.createShape('RECTANGLE', 20, 20, 10, 10)
    await tab.store.flushAutosave()
    expect(file.writes).toHaveLength(1)
    expect(diskChangePrompt.value).toBeNull()
    expect(tab.store.hasUnsavedChanges()).toBe(false)
  })

  test('skips autosave without prompting when reading the fingerprint fails after one was captured', async () => {
    const file = mutatingHandle('flaky.fig', 1_000, 500)
    const tab = createTab()
    tab.store.state.documentName = 'flaky'
    tab.store.setDocumentSource('flaky.fig', 'fig', file.handle)
    tab.store.state.autosaveEnabled = true
    await waitFor(() => file.getFileCalls >= 1)

    file.setFailGetFile(true)
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await tab.store.flushAutosave()

    expect(file.writes).toHaveLength(0)
    expect(diskChangePrompt.value).toBeNull()
    expect(tab.store.hasUnsavedChanges()).toBe(true)

    // Once stat/getFile succeeds again with the unchanged fingerprint, autosave writes.
    file.setFailGetFile(false)
    await tab.store.flushAutosave()
    expect(file.writes).toHaveLength(1)
    expect(tab.store.hasUnsavedChanges()).toBe(false)
  })

  test('detects an external mtime/size change on desktop via Tauri plugin:fs|stat', async () => {
    let mtimeMs = 1_000
    let size = 500
    let statCalls = 0
    let writeCalls = 0

    await mockTauriIPC((cmd) => {
      if (cmd === 'plugin:fs|stat') {
        statCalls++
        return { mtime: mtimeMs, size, isFile: true, isDirectory: false, isSymlink: false }
      }
      if (cmd === 'write_document_file') {
        writeCalls++
        return null
      }
      if (cmd === 'plugin:fs|watch' || cmd === 'plugin:fs|unwatch') return 1
      return null
    })

    const tab = createTab()
    tab.store.state.documentName = 'desktop-shared'
    tab.store.setDocumentSource('desktop-shared.fig', 'fig', undefined, '/tmp/desktop-shared.fig')
    tab.store.state.autosaveEnabled = true
    await waitFor(() => statCalls >= 1)

    // External tool modifies the file on disk.
    mtimeMs = 2_000
    size = 700
    tab.store.createShape('RECTANGLE', 0, 0, 10, 10)
    await tab.store.flushAutosave()

    expect(writeCalls).toBe(0)
    expect(tab.store.hasUnsavedChanges()).toBe(true)
    expect(diskChangePrompt.value?.documentName).toBe('desktop-shared')
  })
})
