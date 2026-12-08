import { afterEach, beforeEach, describe, expect, test } from 'bun:test'

import { recentDocuments, recentLocalFilePaths } from '@/app/recent-files'
import { closeTab, createHomeTab, createTab, getTabsSnapshot, openFileInNewTab } from '@/app/tabs'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

beforeEach(() => {
  setupTabGlobals()
  // The desktop app answers `isTauri()`; recent files are its list.
  const tauriWindow = globalThis.window as Window & { __TAURI_INTERNALS__?: object }
  tauriWindow.__TAURI_INTERNALS__ = {}
  recentDocuments.value = []
  createHomeTab()
})

afterEach(() => {
  clearTabGlobals()
})

describe('recent files', () => {
  test('remember a file already open in a tab, as reopening it does', async () => {
    const path = '/Users/someone/Designs/landing.pen'
    const tab = createTab()
    tab.store.setDocumentSource('landing.pen', 'pen', undefined, path)

    await openFileInNewTab(new File([], 'landing.pen'), undefined, path)

    expect(recentLocalFilePaths.value).toContain(path)
  })

  test('remember a file an agent opens at a path for an existing tab', async () => {
    const path = '/Users/someone/Designs/dashboard.pen'
    const tab = createTab()
    tab.store.setDocumentSource('dashboard.pen', 'pen', undefined, path)

    // The MCP server's `open_file` reaches the same seam with its own path.
    await openFileInNewTab(asDouble<File>({ name: 'dashboard.pen' }), undefined, path)

    expect(recentLocalFilePaths.value).toContain(path)
  })

  test('remember a file opened in a brand-new tab', async () => {
    const path = '/Users/someone/Designs/brand-new.pen'
    const emptyPen = JSON.stringify({ version: '2.6', children: [] })

    await openFileInNewTab(new File([emptyPen], 'brand-new.pen'), undefined, path)

    expect(recentLocalFilePaths.value).toContain(path)
    for (const tab of getTabsSnapshot()) {
      if (tab.kind !== 'home') await closeTab(tab.id, 'discard')
    }
  })
})
