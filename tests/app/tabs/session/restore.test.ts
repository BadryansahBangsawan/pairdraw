import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import { createDeferred } from '@/app/runtime/deferred'
import { toast } from '@/app/shell/ui'
import {
  activeTab,
  closeTab,
  createHomeTab,
  getTabsSnapshot,
  persistSessionNow,
  withSessionRestore
} from '@/app/tabs'
import { restoreSessionTabs } from '@/app/tabs/open/session'
import { savedSession } from '@/app/tabs/session'
import { installWindowIdentity } from '@/app/window/identity'

import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

beforeEach(async () => {
  setupTabGlobals()
  const tauriWindow = globalThis.window as Window & { __TAURI_INTERNALS__?: object }
  tauriWindow.__TAURI_INTERNALS__ = {}
  await installWindowIdentity(async () => 'main')
  for (const tab of getTabsSnapshot()) {
    if (tab.kind === 'home') tab.store.markDocumentSaved()
    else await closeTab(tab.id, 'discard')
  }
  createHomeTab()
})

afterEach(async () => {
  await installWindowIdentity(async () => 'main')
  vi.restoreAllMocks()
  clearTabGlobals()
})

describe('session restore window ownership (review fix #2)', () => {
  test('a second window restores nothing and does not overwrite main’s stored session', async () => {
    const mainSession = {
      tabs: [{ path: '/tmp/main-design.fig', pageId: '0:1' }],
      activeIndex: 0
    }
    savedSession.value = mainSession

    await installWindowIdentity(async () => 'editor-2')
    const opened: string[] = []
    await restoreSessionTabs(mainSession, {
      focusWindow: async () => false,
      readFile: async (path) => {
        opened.push(path)
        return new File([], 'main-design.fig')
      }
    })
    persistSessionNow()

    expect(opened).toEqual([])
    expect(savedSession.value).toEqual(mainSession)
  })

  test('Cmd+Q (persistSessionNow) during session restore does not truncate the stored session', async () => {
    const previous = {
      tabs: [
        { path: '/tmp/one.fig', pageId: '0:1' },
        { path: '/tmp/two.fig', pageId: '0:2' }
      ],
      activeIndex: 1
    }
    savedSession.value = previous
    const blocker = createDeferred<undefined>()
    const restoring = withSessionRestore(async () => {
      // Simulate Cmd+Q -> prepareForClose() -> persistSessionNow() mid-restore.
      persistSessionNow()
      expect(savedSession.value).toEqual(previous)
      await blocker.promise
    })
    blocker.resolve(undefined)
    await restoring
  })

  test('a file on an unmounted volume stays in the stored session and notifies only once across launches', async () => {
    const session = {
      tabs: [{ path: '/Volumes/OfflineSSD/brand.fig', pageId: '0:1' }],
      activeIndex: 0
    }
    savedSession.value = session
    const warnSpy = vi.spyOn(toast, 'warning').mockImplementation(() => '')

    await restoreSessionTabs(session, {
      focusWindow: async () => false,
      exists: async () => false,
      readFile: async () => {
        throw new Error('Volume not mounted')
      }
    })

    expect(savedSession.value?.tabs).toContainEqual({
      path: '/Volumes/OfflineSSD/brand.fig',
      pageId: '0:1',
      notified: true
    })
    expect(warnSpy).toHaveBeenCalledTimes(1)
    expect(String(warnSpy.mock.calls[0]?.[0] ?? '')).toContain('brand.fig')

    // Second launch while the volume is still unmounted keeps the entry without repeating the toast.
    await restoreSessionTabs(savedSession.value, {
      focusWindow: async () => false,
      exists: async () => false,
      readFile: async () => {
        throw new Error('Volume not mounted')
      }
    })
    expect(savedSession.value?.tabs).toHaveLength(1)
    expect(warnSpy).toHaveBeenCalledTimes(1)
  })

  test('a deleted file whose parent folder exists is dropped from the stored session', async () => {
    const session = {
      tabs: [{ path: '/Users/someone/Designs/deleted.fig', pageId: '0:1' }],
      activeIndex: 0
    }
    savedSession.value = session
    const warnSpy = vi.spyOn(toast, 'warning').mockImplementation(() => '')

    await restoreSessionTabs(session, {
      focusWindow: async () => false,
      exists: async (path) => path === '/Users/someone/Designs',
      readFile: async () => {
        throw new Error('No such file or directory')
      }
    })

    expect(savedSession.value?.tabs).toEqual([])
    expect(warnSpy).toHaveBeenCalledTimes(1)
    expect(String(warnSpy.mock.calls[0]?.[0] ?? '')).toContain('deleted.fig')
  })

  test('selects the saved active tab after reopening multiple files', async () => {
    const emptyPen = JSON.stringify({ version: '2.6', children: [] })
    const session = {
      tabs: [{ path: '/tmp/first.pen' }, { path: '/tmp/second.pen' }],
      activeIndex: 0
    }
    savedSession.value = session

    await restoreSessionTabs(session, {
      focusWindow: async () => false,
      readFile: async (path) => new File([emptyPen], path.split('/').pop() ?? 'doc.pen')
    })

    expect(activeTab.value?.store.getDocumentFilePath()).toBe('/tmp/first.pen')
    for (const tab of getTabsSnapshot()) {
      if (tab.kind !== 'home') await closeTab(tab.id, 'discard')
    }
  })
})
