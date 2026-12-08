import { afterEach, describe, expect, test } from 'bun:test'

import { createHomeTab, withSessionRestore, type Tab } from '@/app/tabs'
import { savedSession, sessionOfTabs } from '@/app/tabs/session'

import { asDouble } from '#tests/helpers/doubles'
import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

afterEach(clearTabGlobals)

function tab(id: string, path: string | null, pageId = 'page-1'): Tab {
  return asDouble<Tab>({
    id,
    kind: 'document',
    store: {
      getDocumentFilePath: () => path,
      state: { currentPageId: pageId }
    }
  })
}

describe('the session a tab list describes', () => {
  test('keeps each file path and the page it showed, in tab order', () => {
    const session = sessionOfTabs(
      [
        asDouble<Tab>({ id: 'home', kind: 'home', store: {} }),
        tab('one', '/Users/someone/Designs/landing.fig', 'page-landing'),
        tab('untitled', null),
        tab('two', '/Users/someone/Designs/dashboard.pen', 'page-dashboard')
      ],
      'two'
    )

    expect(session).toEqual({
      tabs: [
        { path: '/Users/someone/Designs/landing.fig', pageId: 'page-landing' },
        { path: '/Users/someone/Designs/dashboard.pen', pageId: 'page-dashboard' }
      ],
      activeIndex: 1
    })
  })

  test('falls back to the first file when the tab in front has no path', () => {
    const session = sessionOfTabs([tab('one', '/tmp/one.fig'), tab('untitled', null)], 'untitled')

    expect(session.activeIndex).toBe(0)
    expect(session.tabs).toHaveLength(1)
  })

  test('does not wipe the stored session while tabs are still restoring', async () => {
    setupTabGlobals()
    const tauriWindow = globalThis.window as Window & { __TAURI_INTERNALS__?: object }
    tauriWindow.__TAURI_INTERNALS__ = {}
    const previous = {
      tabs: [{ path: '/tmp/a.fig', pageId: '0:1' }],
      activeIndex: 0
    }
    savedSession.value = previous
    createHomeTab()

    await withSessionRestore(async () => {
      // Longer than SESSION_SAVE_DELAY_MS (300 ms): the Home tab must not overwrite the session.
      await new Promise((resolve) => {
        setTimeout(resolve, 350)
      })
      expect(savedSession.value).toEqual(previous)
    })
  })
})
