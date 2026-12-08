import { afterEach, beforeEach, describe, expect, test, vi } from 'bun:test'

import { createHomeTab, persistSessionNow } from '@/app/tabs'
import { restoreSessionTabs } from '@/app/tabs/open/session'
import { savedSession } from '@/app/tabs/session'
import { installWindowIdentity } from '@/app/window/identity'

import { clearTabGlobals, setupTabGlobals } from '#tests/helpers/tabs/globals'

beforeEach(async () => {
  setupTabGlobals()
  const tauriWindow = globalThis.window as Window & { __TAURI_INTERNALS__?: object }
  tauriWindow.__TAURI_INTERNALS__ = {}
  await installWindowIdentity(async () => 'main')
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
})
